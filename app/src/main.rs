//! The window. Everything it can ask for is a function here, and the work is in `core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use parrotfish_core::engines::{Card, Engines};
use parrotfish_core::languages::{LANGUAGES, Language};
use parrotfish_core::media::{self, Film};
use parrotfish_core::models::{self, Fit, Job, MODELS, Model};
use parrotfish_core::store::{Saved, Settings, Store, is_subtitles};
use parrotfish_core::work::{Order, Shop, Step, memory};
use parrotfish_core::{Result, STOPPED, Stop, languages};
use serde::Serialize;
use tauri::ipc::{Channel, Response};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

struct Desk {
    engines: Engines,
    store: Store,
    card: OnceLock<Option<Card>>,
    memory: u64,
    /// One film at a time. Two would share the graphics card, and each take twice as long.
    working: Mutex<()>,
    /// What can be stopped, by name.
    stops: Mutex<HashMap<String, Stop>>,
}

type Shared<'a> = State<'a, Arc<Desk>>;

impl Desk {
    fn card(&self) -> Option<&Card> {
        self.card.get_or_init(|| self.engines.card()).as_ref()
    }

    fn shop(&self) -> Shop<'_> {
        Shop { engines: &self.engines, store: &self.store, card: self.card(), memory: self.memory }
    }

    fn stoppable<T>(&self, name: &str, work: impl FnOnce(&Stop) -> Result<T>) -> Result<T> {
        let stop = Stop::default();
        let mut stops = self.stops.lock().unwrap_or_else(|e| e.into_inner());
        if stops.contains_key(name) {
            return Err("This is being done already.".into());
        }
        stops.insert(name.into(), stop.clone());
        drop(stops);
        let result = work(&stop);
        self.stops.lock().unwrap_or_else(|e| e.into_inner()).remove(name);
        result
    }
}

/// Runs what takes long away from the window.
async fn away<T: Send + 'static>(
    desk: Shared<'_>,
    work: impl FnOnce(&Desk) -> Result<T> + Send + 'static,
) -> Result<T> {
    let desk = desk.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&desk))
        .await
        .map_err(|_| "Something went wrong inside Parrotfish. Please try again.".to_string())?
}

#[derive(Serialize)]
struct ModelNow {
    #[serde(flatten)]
    model: &'static Model,
    fit: Fit,
    here: bool,
    chosen: bool,
    recommended: bool,
}

#[derive(Serialize)]
struct About {
    version: String,
    card: Option<Card>,
    memory: u64,
    languages: &'static [Language],
    models: Vec<ModelNow>,
    settings: Settings,
    /// Where the models are, and how much room is left there.
    folder: PathBuf,
    space: Option<u64>,
}

#[tauri::command]
async fn about(app: tauri::AppHandle, desk: Shared<'_>) -> Result<About> {
    let version = app.package_info().version.to_string();
    away(desk, move |desk| {
        let shop = desk.shop();
        let folder = desk.store.models();
        let chosen = [shop.model(Job::Speech).id, shop.model(Job::Translation).id];
        let (speech, translation) = models::recommended(desk.card(), desk.memory);
        let models = MODELS.iter().map(|model| ModelNow {
            model,
            fit: models::fit(model, desk.card(), desk.memory),
            here: model.is_here(&folder),
            chosen: chosen.contains(&model.id),
            recommended: [speech, translation].contains(&model.id),
        });
        Ok(About {
            version,
            card: desk.card().cloned(),
            memory: desk.memory,
            languages: LANGUAGES,
            models: models.collect(),
            settings: desk.store.settings(),
            space: models::space(&folder),
            folder,
        })
    })
    .await
}

#[derive(Serialize)]
struct Found {
    path: PathBuf,
    name: String,
    /// It's only subtitles, without a film.
    subtitles_only: bool,
    film: Option<Film>,
    error: Option<String>,
    saved: Option<Saved>,
}

fn name(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

fn found(saved: Saved) -> Found {
    let path = saved.film.clone();
    Found {
        name: name(&path),
        subtitles_only: is_subtitles(&path),
        film: Some(saved.found.clone()),
        error: None,
        path,
        saved: Some(saved),
    }
}

/// The films that have subtitles from before.
#[tauri::command]
async fn films(desk: Shared<'_>) -> Result<Vec<Found>> {
    away(desk, |desk| Ok(desk.store.films().into_iter().map(found).collect())).await
}

/// Looks into files, and into folders for films.
#[tauri::command]
async fn look(desk: Shared<'_>, paths: Vec<PathBuf>) -> Result<Vec<Found>> {
    away(desk, |desk| {
        let mut files = Vec::new();
        for path in paths {
            if path.is_dir() { search(&path, 3, &mut files) } else { files.push(path) }
        }
        files.truncate(500);
        Ok(files
            .into_iter()
            .map(|path| {
                if let Some(saved) = desk.store.film(&path) {
                    return found(saved);
                }
                let film = media::look(&desk.engines, &path);
                Found {
                    name: name(&path),
                    subtitles_only: is_subtitles(&path),
                    error: film.as_ref().err().cloned(),
                    film: film.ok(),
                    path,
                    saved: None,
                }
            })
            .collect())
    })
    .await
}

fn search(folder: &Path, depth: u32, files: &mut Vec<PathBuf>) {
    const FILMS: [&str; 16] = [
        "mkv", "mp4", "m4v", "mov", "avi", "webm", "wmv", "ts", "m2ts", "mts", "mpg", "mpeg", "flv", "ogv", "3gp",
        "vob",
    ];
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if depth > 0 {
                search(&path, depth - 1, files);
            }
        } else if path.extension().is_some_and(|e| FILMS.iter().any(|f| e.eq_ignore_ascii_case(f))) {
            files.push(path);
        }
    }
}

#[tauri::command]
async fn make(desk: Shared<'_>, order: Order, tell: Channel<Step>) -> Result<Saved> {
    away(desk, move |desk| {
        desk.stoppable("film", |stop| {
            let _one = desk.working.lock().unwrap_or_else(|e| e.into_inner());
            let result = desk.shop().make(&order, stop, &|step| drop(tell.send(step)));
            // Whatever it was that broke, it broke because of this.
            if stop.asked() && result.is_err() { Err(STOPPED.into()) } else { result }
        })
    })
    .await
}

/// `what` is "film", or the id of a model that is being downloaded.
#[tauri::command]
fn stop(desk: Shared<'_>, what: String) {
    if let Some(stop) = desk.stops.lock().unwrap_or_else(|e| e.into_inner()).get(&what) {
        stop.now();
    }
}

#[tauri::command]
async fn edit(desk: Shared<'_>, film: PathBuf, language: String, line: usize, text: String) -> Result<Saved> {
    away(desk, move |desk| desk.shop().edit(&film, &language, line, &text)).await
}

/// Forgets a film. Its files stay.
#[tauri::command]
fn forget(desk: Shared<'_>, film: PathBuf) {
    desk.store.forget(&film);
}

/// Makes a copy of the film with the subtitles inside, and says where it is.
#[tauri::command]
async fn pack(desk: Shared<'_>, film: PathBuf, tell: Channel<f64>) -> Result<PathBuf> {
    away(desk, move |desk| {
        let saved = desk.store.film(&film).ok_or("This film has no subtitles yet.")?;
        let files: Vec<_> = saved
            .files
            .iter()
            .filter(|(_, w)| w.path.exists())
            .filter_map(|(code, w)| Some((languages::find(code)?, w.path.clone())))
            .collect();
        if files.is_empty() {
            return Err("There are no subtitle files for this film any more. Make them again first.".into());
        }
        let to = saved.copy(desk.store.settings().subtitles.as_deref());
        desk.stoppable("pack", |stop| {
            media::pack(&desk.engines, &film, &files, &to, stop, &|done| drop(tell.send(done)))
        })?;
        Ok(to)
    })
    .await
}

#[tauri::command]
async fn picture(desk: Shared<'_>, film: PathBuf, at: i64, width: u32) -> Result<Response> {
    away(desk, move |desk| {
        let picture = media::picture(&desk.engines, &film, at, width.clamp(80, 1920));
        picture.map(Response::new).ok_or("There is no picture.".into())
    })
    .await
}

#[tauri::command]
async fn clip(desk: Shared<'_>, film: PathBuf, track: u32, from: i64, to: i64) -> Result<Response> {
    away(desk, move |desk| {
        let sound = media::clip(&desk.engines, &film, track, from, to.min(from + 30_000));
        sound.map(Response::new).ok_or("There is no sound.".into())
    })
    .await
}

#[tauri::command]
async fn download(desk: Shared<'_>, model: String, tell: Channel<u64>) -> Result<()> {
    away(desk, move |desk| {
        let model = models::find(&model).ok_or("There is no such model.")?;
        let folder = desk.store.models();
        desk.stoppable(model.id, |stop| model.download(&folder, stop, &|done| drop(tell.send(done))))
    })
    .await
}

#[tauri::command]
async fn remove(desk: Shared<'_>, model: String) -> Result<()> {
    away(desk, move |desk| {
        let model = models::find(&model).ok_or("There is no such model.")?;
        model.remove(&desk.store.models())
    })
    .await
}

/// When the folder for models changes, those that are there move along.
#[tauri::command]
async fn save_settings(desk: Shared<'_>, settings: Settings) -> Result<()> {
    away(desk, move |desk| {
        let _one = desk.working.lock().unwrap_or_else(|e| e.into_inner());
        let from = desk.store.models();
        let to = settings.models.clone().unwrap_or_else(|| desk.store.folder.join("models"));
        if from != to {
            models::relocate(&from, &to)?;
        }
        desk.store.save_settings(&settings)
    })
    .await
}

/// Shows a file in its folder.
#[tauri::command]
fn show(app: tauri::AppHandle, path: PathBuf) -> Result<()> {
    if !path.exists() {
        return Err("This file isn't there any more.".into());
    }
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

/// Opens the page of a model in the browser. The window can't open any other address.
#[tauri::command]
fn page(app: tauri::AppHandle, model: String) -> Result<()> {
    let model = models::find(&model).ok_or("There is no such model.")?;
    app.opener().open_url(model.page, None::<&str>).map_err(|e| e.to_string())
}

/// Where the files are that came with the app. On a Mac, Tauri gives up when the way to the app goes
/// through a link, such as an Applications folder that was moved to another disk.
#[cfg(target_os = "macos")]
fn resources(_: &tauri::AppHandle) -> std::io::Result<PathBuf> {
    let program = std::env::current_exe()?.canonicalize()?;
    program.parent().unwrap_or(&program).join("../Resources").canonicalize()
}

#[cfg(not(target_os = "macos"))]
fn resources(app: &tauri::AppHandle) -> tauri::Result<PathBuf> {
    app.path().resource_dir()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let folder = match std::env::var_os("PARROTFISH_DATA") {
                Some(folder) => folder.into(),
                None => app.path().app_local_data_dir()?,
            };
            // Left by a crash, and as large as the sound of a film.
            let _ = std::fs::remove_dir_all(folder.join("temporary"));
            app.manage(Arc::new(Desk {
                engines: Engines { folder: resources(app.handle())?.join("engines") },
                store: Store { folder },
                card: OnceLock::new(),
                memory: memory(),
                working: Mutex::new(()),
                stops: Mutex::default(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            about,
            films,
            look,
            make,
            stop,
            edit,
            forget,
            pack,
            picture,
            clip,
            download,
            remove,
            save_settings,
            show,
            page
        ])
        .run(tauri::generate_context!())
        .expect("Parrotfish could not open its window");
}
