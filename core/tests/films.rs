//! With the real ffmpeg and speech finder, which `engines/build.sh` makes. Skipped when they aren't
//! built, unless ENGINES=required.

use std::path::{Path, PathBuf};

use parrotfish_core::engines::Engines;
use parrotfish_core::store::{Source, Store};
use parrotfish_core::work::{Order, Shop, Step};
use parrotfish_core::{Stop, languages, listen, media};

fn engines() -> Option<Engines> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engines/out").join(std::env::consts::OS);
    let engines = Engines { folder: std::path::absolute(folder).unwrap() };
    if engines.path("ffmpeg").exists() {
        return Some(engines);
    }
    assert!(std::env::var("ENGINES").as_deref() != Ok("required"), "the engines aren't built");
    eprintln!("skipped, because the engines aren't built");
    None
}

fn folder(name: &str) -> PathBuf {
    // People's films have names like these.
    let folder = std::env::temp_dir().join(format!("parrotfish-{}-{name} 映画 – Été", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Three seconds of a tone, in stereo.
fn tone(path: &Path) {
    let samples = 44_100 * 3;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + samples * 4_u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 2, 0]);
    wav.extend(44_100_u32.to_le_bytes());
    wav.extend(176_400_u32.to_le_bytes());
    wav.extend([4, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend((samples * 4).to_le_bytes());
    for i in 0..samples {
        let sample = ((i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin() * 8_000.0) as i16;
        wav.extend(sample.to_le_bytes());
        wav.extend(sample.to_le_bytes());
    }
    std::fs::write(path, wav).unwrap();
}

const SRT: &str =
    "1\n00:00:00,500 --> 00:00:01,500\nWhere are you going?\n\n2\n00:00:01,700 --> 00:00:02,800\nTo the sea.\n";

#[test]
fn takes_the_sound_and_finds_no_voice_in_a_tone() {
    let Some(engines) = engines() else { return };
    let folder = folder("sound");
    let (film, pcm) = (folder.join("Tön.wav"), folder.join("sound.pcm"));
    tone(&film);
    let found = media::look(&engines, &film).unwrap();
    assert_eq!((found.length, found.sounds.len(), found.picture), (3_000, 1, false));
    media::take_sound(&engines, &film, &found.sounds[0], found.length, &pcm, &Stop::default(), &|_| {}).unwrap();
    let bytes = std::fs::metadata(&pcm).unwrap().len() as i64;
    assert!((bytes - 3 * 32_000).abs() < 200, "{bytes}");
    let voice = listen::find_voice(&engines, &pcm, &Stop::default()).unwrap();
    assert!((voice.length() - 3_000).abs() < 64);
    assert!(voice.chances.iter().all(|&c| c < 50));
    assert!(voice.loud[20] > 70, "{:?}", voice.loud);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn puts_subtitles_inside_a_copy_and_reads_them_again() {
    let Some(engines) = engines() else { return };
    let folder = folder("pack");
    let (film, srt, copy) = (folder.join("film.wav"), folder.join("film.id.srt"), folder.join("copy.mkv"));
    tone(&film);
    std::fs::write(&srt, SRT).unwrap();
    let files = [(languages::find("id").unwrap(), srt)];
    media::pack(&engines, &film, &files, &copy, &Stop::default(), &|_| {}).unwrap();
    let found = media::look(&engines, &copy).unwrap();
    assert_eq!((found.sounds.len(), found.subtitles.len()), (1, 1));
    assert_eq!(found.subtitles[0].language.as_deref(), Some("id"));
    let cues = media::read_subtitles(&engines, &copy, found.subtitles[0].track).unwrap();
    assert_eq!(cues.len(), 2);
    assert_eq!((cues[1].start, cues[1].text.as_str()), (1_700, "To the sea."));
    // It never replaces a file.
    assert!(media::pack(&engines, &film, &files, &copy, &Stop::default(), &|_| {}).is_err());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn subtitles_that_are_there_need_no_model() {
    let Some(engines) = engines() else { return };
    let folder = folder("read");
    let film = folder.join("Film.srt");
    std::fs::write(&film, SRT).unwrap();
    let store = Store { folder: folder.join("data") };
    let shop = Shop { engines: &engines, store: &store, card: None, memory: 16_000_000_000 };
    let mut order = Order {
        film: film.clone(),
        source: Source::Subtitles { track: 0 },
        spoken: None,
        original: false,
        languages: vec![],
        again: false,
    };
    let told = std::cell::Cell::new(0);
    let tell = |s| told.set(told.get() + matches!(s, Step::Lines { .. }) as u32);
    let saved = shop.make(&order, &Stop::default(), &tell).unwrap();
    assert_eq!((saved.cues.len(), saved.language.as_str(), told.get()), (2, "en", 1));
    assert_eq!(std::fs::read_to_string(&film).unwrap(), SRT);

    // A translation does, and says so.
    order.languages = vec!["id".into()];
    assert!(shop.make(&order, &Stop::default(), &|_| {}).unwrap_err().contains("downloaded"));
    std::fs::remove_dir_all(folder).unwrap();
}
