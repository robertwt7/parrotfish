//! Makes subtitles without the window, to try things and to test them.
//!
//!   cargo run -p parrotfish-core --example subtitles -- <data folder> <engines folder> <film> [id,fr] [--from en] [--cpu] [--subs] [--pack] [--download]

use parrotfish_core::engines::Engines;
use parrotfish_core::store::{Source, Store};
use parrotfish_core::work::{Order, Shop, Step, memory};
use parrotfish_core::{Stop, languages, media};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| args.iter().position(|a| a == name).map(|i| args.remove(i)).is_some();
    let (cpu, subs, pack, download) = (flag("--cpu"), flag("--subs"), flag("--pack"), flag("--download"));
    let spoken = args.iter().position(|a| a == "--from").map(|i| {
        args.remove(i);
        args.remove(i)
    });
    let path = |i: usize| std::path::absolute(&args[i]).expect("a path");
    let engines = Engines { folder: path(1) };
    let store = Store { folder: path(0) };
    let film = path(2);
    let card = if cpu { None } else { engines.card() };
    let found = media::look(&engines, &film).expect("a film");
    println!("{card:?}\n{found:#?}");
    let source = match found.sounds.first() {
        Some(sound) if !subs => Source::Sound { track: sound.track },
        _ => Source::Subtitles { track: found.subtitles[0].track },
    };
    let languages = args.get(3).map(|l| l.split(',').map(String::from).collect()).unwrap_or_default();
    let order = Order { film: film.clone(), source, spoken, original: true, languages, again: false };
    if download {
        let chosen = store.settings();
        for id in [chosen.speech, chosen.translation].into_iter().flatten() {
            let model = parrotfish_core::models::find(&id).expect("a model");
            println!("downloading {}", model.name);
            model.download(&store.models(), &Stop::default(), &|_| {}).expect("a download");
        }
    }
    let begun = std::time::Instant::now();
    let shop = Shop { engines: &engines, store: &store, card: card.as_ref(), memory: memory() };
    let stage = std::cell::RefCell::new(String::new());
    let made = shop.make(&order, &Stop::default(), &|step| match step {
        Step::Doing { stage: s, language, .. } => {
            let now = format!("{s:?} {}", language.unwrap_or_default());
            if *stage.borrow() != now {
                println!("{:6.1}s {now}", begun.elapsed().as_secs_f64());
                *stage.borrow_mut() = now;
            }
        }
        Step::Written { path, .. } => println!("{:6.1}s wrote {}", begun.elapsed().as_secs_f64(), path.display()),
        _ => {}
    });
    match made {
        Ok(saved) => {
            println!("{} lines of {} in {:.1}s", saved.cues.len(), saved.language, begun.elapsed().as_secs_f64());
            if pack {
                let files: Vec<_> =
                    saved.files.iter().filter_map(|(l, w)| Some((languages::find(l)?, w.path.clone()))).collect();
                let to = film.with_extension("with subtitles.mkv");
                println!("{:?} {}", media::pack(&engines, &film, &files, &to, &Stop::default(), &|_| {}), to.display());
            }
        }
        Err(why) => {
            println!("failed: {why}");
            std::process::exit(1);
        }
    }
}
