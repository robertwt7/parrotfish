//! What Parrotfish remembers: the settings, and the subtitles it made.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

use crate::Result;
use crate::cues::{Cue, Word};
use crate::media::Film;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Where models are kept, if not in the folder of Parrotfish itself.
    pub models: Option<PathBuf>,
    /// Where subtitles go, if not next to the film.
    pub subtitles: Option<PathBuf>,
    /// Which models to use. The recommended ones until somebody chooses.
    pub speech: Option<String>,
    pub translation: Option<String>,
    /// What was chosen for the last film.
    pub languages: Vec<String>,
    pub original: Option<bool>,
}

/// Where the lines come from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Source {
    Sound { track: u32 },
    Subtitles { track: u32 },
}

/// Everything that was made for one film.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Saved {
    pub film: PathBuf,
    /// Another file with the same name is another film.
    size: u64,
    /// What is in the file.
    pub found: Film,
    pub source: Source,
    /// Which model listened.
    pub speech: Option<String>,
    pub language: String,
    pub cues: Vec<Cue>,
    /// For each language a text for every subtitle.
    #[serde(default)]
    pub translations: BTreeMap<String, Vec<String>>,
    /// Translations that aren't finished, by sentence.
    #[serde(default)]
    pub drafts: BTreeMap<String, BTreeMap<usize, String>>,
    /// The files that were written, and what was in them.
    #[serde(default)]
    pub files: BTreeMap<String, Written>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Written {
    pub path: PathBuf,
    sum: String,
}

/// What was heard so far, so that hours of listening aren't lost when the computer goes off.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Heard {
    pub speech: String,
    pub language: String,
    pub source: Option<Source>,
    pub size: u64,
    pub pieces: Vec<((i64, i64), Vec<Word>)>,
}

#[derive(Debug, Clone)]
pub struct Store {
    pub folder: PathBuf,
}

fn size(film: &Path) -> u64 {
    std::fs::metadata(film).map_or(0, |m| m.len())
}

fn sum(text: &[u8]) -> String {
    Sha256::digest(text).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// The name of a film without what it ends in. Of `Film.en.srt`, that is `Film`.
fn stem(film: &Path) -> String {
    let stem = film.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if !is_subtitles(film) {
        return stem;
    }
    match stem.rsplit_once('.') {
        Some((name, tag)) if !name.is_empty() && crate::languages::from_tag(tag).is_some() => name.into(),
        _ => stem,
    }
}

/// Whether a file is only subtitles.
pub fn is_subtitles(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["srt", "vtt", "ass", "ssa"].iter().any(|s| e.eq_ignore_ascii_case(s)))
}

/// All or nothing, so that a full disk or a crash never leaves half a file.
fn write(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut part = path.as_os_str().to_owned();
    part.push(".new");
    std::fs::write(&part, content)?;
    std::fs::rename(&part, path)
}

impl Store {
    pub fn settings(&self) -> Settings {
        read(&self.folder.join("settings.json")).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.put("settings.json", settings)
    }

    pub fn models(&self) -> PathBuf {
        self.settings().models.unwrap_or_else(|| self.folder.join("models"))
    }

    fn put(&self, name: &str, value: &impl Serialize) -> Result<()> {
        let path = self.folder.join(name);
        let failed = |e: std::io::Error| format!("Parrotfish could not save its work: {e}");
        std::fs::create_dir_all(path.parent().unwrap_or(&self.folder)).map_err(failed)?;
        write(&path, &serde_json::to_vec(value).map_err(|e| e.to_string())?).map_err(failed)
    }

    fn name(film: &Path, kind: &str) -> String {
        format!("films/{}.{kind}", sum(film.to_string_lossy().as_bytes()))
    }

    pub fn film(&self, film: &Path) -> Option<Saved> {
        let saved: Saved = read(&self.folder.join(Self::name(film, "json")))?;
        (saved.size == size(film)).then_some(saved)
    }

    pub fn save_film(&self, saved: &Saved) -> Result<()> {
        self.put(&Self::name(&saved.film, "json"), saved)
    }

    pub fn heard(&self, film: &Path) -> Option<Heard> {
        let heard: Heard = read(&self.folder.join(Self::name(film, "heard")))?;
        (heard.size == size(film)).then_some(heard)
    }

    pub fn save_heard(&self, film: &Path, heard: &mut Heard) -> Result<()> {
        heard.size = size(film);
        self.put(&Self::name(film, "heard"), heard)
    }

    pub fn forget_heard(&self, film: &Path) {
        let _ = std::fs::remove_file(self.folder.join(Self::name(film, "heard")));
    }

    /// Every film that has subtitles and is still where it was, the latest first.
    pub fn films(&self) -> Vec<Saved> {
        let files = std::fs::read_dir(self.folder.join("films")).into_iter().flatten().flatten();
        let mut films: Vec<_> = files
            .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
            .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, read::<Saved>(&f.path())?)))
            .filter(|(_, saved)| size(&saved.film) == saved.size)
            .collect();
        films.sort_by_key(|(when, _)| std::cmp::Reverse(*when));
        films.into_iter().map(|(_, saved)| saved).collect()
    }

    /// Forgets a film. The subtitles next to it stay.
    pub fn forget(&self, film: &Path) {
        let _ = std::fs::remove_file(self.folder.join(Self::name(film, "json")));
        self.forget_heard(film);
    }
}

impl Saved {
    pub fn new(
        film: &Path,
        found: Film,
        source: Source,
        speech: Option<String>,
        language: &str,
        cues: Vec<Cue>,
    ) -> Saved {
        Saved {
            film: film.to_owned(),
            size: size(film),
            found,
            source,
            speech,
            language: language.into(),
            cues,
            translations: BTreeMap::new(),
            drafts: BTreeMap::new(),
            files: BTreeMap::new(),
        }
    }

    /// The subtitles in one language.
    pub fn cues_in(&self, language: &str) -> Option<Vec<Cue>> {
        if language == self.language {
            return Some(self.cues.clone());
        }
        let texts = self.translations.get(language)?;
        Some(self.cues.iter().zip(texts).map(|(c, t)| Cue { text: t.clone(), ..c.clone() }).collect())
    }

    /// Where a copy of the film with its subtitles inside would go.
    pub fn copy(&self, folder: Option<&Path>) -> PathBuf {
        let folder = folder.or(self.film.parent()).unwrap_or(Path::new("."));
        let stem = stem(&self.film);
        let more = (2..).map(|i| format!("{stem} (subtitles {i}).mkv"));
        let mut names = std::iter::once(format!("{stem} (subtitles).mkv")).chain(more).map(|n| folder.join(n));
        names.find(|p| !p.exists()).unwrap_or_default()
    }

    /// Writes `Film.en.srt`, where players look for it. Never over a file that isn't ours.
    pub fn write_file(&mut self, language: &str, folder: Option<&Path>) -> Result<PathBuf> {
        let cues = self.cues_in(language).ok_or("There are no subtitles in this language.")?;
        let content = crate::srt::write(&cues);
        let stem = stem(&self.film);
        let folder = folder.or(self.film.parent()).unwrap_or(Path::new("."));
        let ours = |path: &Path| {
            !path.exists()
                || std::fs::read(path).is_ok_and(|c| c == content.as_bytes())
                || self
                    .files
                    .get(language)
                    .is_some_and(|w| w.path == path && std::fs::read(path).is_ok_and(|c| sum(&c) == w.sum))
        };
        let names = [format!("{stem}.{language}.srt"), format!("{stem}.Parrotfish.{language}.srt")];
        let more = (2..100).map(|i| format!("{stem}.Parrotfish {i}.{language}.srt"));
        let path = names
            .into_iter()
            .chain(more)
            .map(|n| folder.join(n))
            .find(|p| ours(p))
            .ok_or("There are too many subtitles for this film.")?;
        write(&path, content.as_bytes()).map_err(|e| {
            format!(
                "The subtitles could not be written to {}: {e}. You can choose another folder in Settings.",
                folder.display()
            )
        })?;
        self.files.insert(language.into(), Written { path: path.clone(), sum: sum(content.as_bytes()) });
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("parrotfish-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn saved(film: &Path) -> Saved {
        let cues = vec![Cue { start: 0, end: 1_000, text: "Go!".into(), sentence: 0 }];
        Saved::new(film, Film::default(), Source::Sound { track: 1 }, None, "en", cues)
    }

    #[test]
    fn never_writes_over_somebody_elses_subtitles() {
        let folder = folder("write");
        let film = folder.join("The Film (2012).mkv");
        std::fs::write(folder.join("The Film (2012).en.srt"), "by a person").unwrap();
        let mut saved = saved(&film);
        let path = saved.write_file("en", None).unwrap();
        assert_eq!(path.file_name().unwrap(), "The Film (2012).Parrotfish.en.srt");
        assert_eq!(std::fs::read_to_string(folder.join("The Film (2012).en.srt")).unwrap(), "by a person");

        // Its own it replaces, until somebody changes it.
        saved.cues[0].text = "Run!".into();
        assert_eq!(saved.write_file("en", None).unwrap(), path);
        std::fs::write(&path, "improved by hand").unwrap();
        assert_ne!(saved.write_file("en", None).unwrap(), path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "improved by hand");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn remembers_a_film_until_the_file_changes() {
        let folder = folder("store");
        let film = folder.join("film.mkv");
        std::fs::write(&film, "one").unwrap();
        let store = Store { folder: folder.join("data") };
        assert!(store.film(&film).is_none());
        store.save_film(&saved(&film)).unwrap();
        assert_eq!(store.film(&film).unwrap().cues[0].text, "Go!");
        std::fs::write(&film, "another film").unwrap();
        assert!(store.film(&film).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_subtitle_file_gives_its_films_name() {
        assert_eq!(stem(Path::new("/f/The.Film.2012.en.srt")), "The.Film.2012");
        assert_eq!(stem(Path::new("/f/The.Film.eng.srt")), "The.Film");
        assert_eq!(stem(Path::new("/f/The.Film.srt")), "The.Film");
        assert_eq!(stem(Path::new("/f/The.Film.it.mkv")), "The.Film.it");
    }

    #[test]
    fn broken_settings_are_like_none() {
        let folder = folder("settings");
        let store = Store { folder: folder.clone() };
        std::fs::write(folder.join("settings.json"), "{oops").unwrap();
        assert_eq!(store.settings(), Settings::default());
        store.save_settings(&Settings { languages: vec!["id".into()], ..Settings::default() }).unwrap();
        assert_eq!(store.settings().languages, ["id"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
