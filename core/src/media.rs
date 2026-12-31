//! Looks into films, with ffmpeg. A film is only ever read.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::engines::{Engines, Running};
use crate::{Result, Stop, languages};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Film {
    /// In ms.
    pub length: i64,
    pub picture: bool,
    pub sounds: Vec<Sound>,
    pub subtitles: Vec<Subtitles>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sound {
    /// Its number in the file, among all kinds of tracks.
    pub track: u32,
    pub language: Option<String>,
    pub title: Option<String>,
    pub channels: u32,
    /// There's a loudspeaker in the middle, which is where films put the voices.
    pub center: bool,
    pub main: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subtitles {
    pub track: u32,
    pub language: Option<String>,
    pub title: Option<String>,
    /// Those of a DVD or Blu-ray are pictures, and nobody can translate a picture.
    pub text: bool,
    /// Only signs, and what is said in another language.
    pub forced: bool,
}

pub fn look(engines: &Engines, film: &Path) -> Result<Film> {
    let out = engines
        .command("ffprobe")
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(film)
        .output()
        .map_err(|e| format!("ffprobe could not start: {e}"))?;
    let found = parse(&out.stdout)?;
    if found.sounds.is_empty() && found.subtitles.is_empty() {
        return Err("There is no sound and there are no subtitles in this file.".into());
    }
    Ok(found)
}

fn parse(json: &[u8]) -> Result<Film> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        streams: Vec<Stream>,
        format: Option<Format>,
    }
    #[derive(Deserialize)]
    struct Format {
        duration: Option<String>,
    }
    #[derive(Deserialize)]
    struct Stream {
        index: u32,
        codec_type: Option<String>,
        codec_name: Option<String>,
        channels: Option<u32>,
        channel_layout: Option<String>,
        #[serde(default)]
        disposition: std::collections::HashMap<String, i32>,
        #[serde(default)]
        tags: std::collections::HashMap<String, String>,
    }
    let answer: Answer =
        serde_json::from_slice(json).map_err(|_| "This file could not be read as a film.".to_string())?;
    let mut film = Film::default();
    if let Some(seconds) = answer.format.and_then(|f| f.duration).and_then(|d| d.parse::<f64>().ok()) {
        film.length = (seconds * 1000.0) as i64;
    }
    for s in answer.streams {
        let tag = |name: &str| s.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone());
        let is = |name: &str| s.disposition.get(name).copied().unwrap_or(0) == 1;
        let language = tag("language").and_then(|t| languages::from_tag(&t)).map(|l| l.code.to_string());
        match s.codec_type.as_deref() {
            Some("video") if !is("attached_pic") => film.picture = true,
            Some("audio") => {
                let layout = s.channel_layout.unwrap_or_default();
                let channels = s.channels.unwrap_or(0);
                film.sounds.push(Sound {
                    track: s.index,
                    language,
                    title: tag("title"),
                    channels,
                    center: channels >= 3 && ["3.", "5.", "6.", "7."].iter().any(|l| layout.starts_with(l)),
                    main: is("default"),
                });
            }
            Some("subtitle") => film.subtitles.push(Subtitles {
                track: s.index,
                language,
                text: !matches!(
                    s.codec_name.as_deref(),
                    Some("hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub" | "dvb_teletext") | None
                ),
                forced: is("forced") || tag("title").is_some_and(|t| t.to_lowercase().contains("forced")),
                title: tag("title"),
            }),
            _ => {}
        }
    }
    Ok(film)
}

/// Writes the sound as `listen` wants it: 16-bit, mono, 16 kHz, and nothing else in the file.
pub fn take_sound(
    engines: &Engines,
    film: &Path,
    sound: &Sound,
    length: i64,
    to: &Path,
    stop: &Stop,
    progress: &dyn Fn(f64),
) -> Result<()> {
    // The voices are in the middle, and most of the music isn't. But some films have nothing there.
    if sound.center && loudness(engines, film, sound, length).is_none_or(|db| db > -50.0) {
        return extract(engines, film, sound, "pan=mono|c0=FC,", length, to, stop, progress);
    }
    extract(engines, film, sound, "", length, to, stop, progress)
}

/// The mean loudness of the middle, in a few minutes from the middle of the film.
fn loudness(engines: &Engines, film: &Path, sound: &Sound, length: i64) -> Option<f64> {
    let out = engines
        .command("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-ss", &(length / 3000).to_string(), "-t", "240", "-i"])
        .arg(film)
        .args(["-map", &format!("0:{}", sound.track), "-af", "pan=mono|c0=FC,volumedetect", "-f", "null", "-"])
        .stderr(std::process::Stdio::piped())
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    said.split("mean_volume:").nth(1)?.split_whitespace().next()?.parse().ok()
}

#[allow(clippy::too_many_arguments)]
fn extract(
    engines: &Engines,
    film: &Path,
    sound: &Sound,
    middle: &str,
    length: i64,
    to: &Path,
    stop: &Stop,
    progress: &dyn Fn(f64),
) -> Result<()> {
    let mut command = engines.command("ffmpeg");
    command
        .args(["-hide_banner", "-nostdin", "-y", "-v", "error", "-progress", "pipe:1", "-i"])
        .arg(film)
        .args(["-map", &format!("0:{}", sound.track)])
        // Sound can begin later than the picture, or have holes. Filled with silence, a moment in the
        // sound is the same moment in the film.
        .args(["-af", &format!("{middle}aresample=16000:async=1:first_pts=0")])
        .args(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-f", "s16le"])
        .arg(to)
        .stderr(std::process::Stdio::piped());
    let (ok, said) = watch(&mut command, length, stop, progress)?;
    let written = std::fs::metadata(to).map_or(0, |m| m.len());
    // A film that is damaged at its end is still worth hearing.
    if !ok && written < 32_000 {
        return Err(format!("The sound could not be taken from the film. {}", last_line(&said)));
    }
    Ok(())
}

/// Runs ffmpeg to its end, and says whether it went well and what it complained about.
fn watch(command: &mut Command, length: i64, stop: &Stop, progress: &dyn Fn(f64)) -> Result<(bool, String)> {
    let mut run = Running::start(command)?;
    // Reading what it complains about, or it would wait for us once that is a lot.
    let errors = run.0.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut said = String::new();
            let _ = pipe.read_to_string(&mut said);
            said
        })
    });
    if let Some(out) = run.0.stdout.take() {
        for line in BufReader::new(out).lines().map_while(std::result::Result::ok) {
            stop.check()?;
            if let Some(us) = line.strip_prefix("out_time_us=").and_then(|t| t.parse::<f64>().ok()) {
                progress((us / 1000.0 / length.max(1) as f64).clamp(0.0, 1.0));
            }
        }
    }
    let ok = run.0.wait().is_ok_and(|s| s.success());
    let said = errors.and_then(|e| e.join().ok()).unwrap_or_default();
    Ok((ok, said))
}

fn last_line(text: &str) -> &str {
    text.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("")
}

/// Reads subtitles that are in the film, or are the file itself.
pub fn read_subtitles(engines: &Engines, film: &Path, track: u32) -> Result<Vec<crate::cues::Cue>> {
    let out = engines
        .command("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-v", "error", "-i"])
        .arg(film)
        .args(["-map", &format!("0:{track}"), "-c:s", "subrip", "-f", "srt", "pipe:1"])
        .output()
        .map_err(|e| format!("ffmpeg could not start: {e}"))?;
    let mut cues = crate::srt::read(&String::from_utf8_lossy(&out.stdout));
    if cues.is_empty() && film.extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) {
        cues = crate::srt::read(&String::from_utf8_lossy(&std::fs::read(film).unwrap_or_default()));
    }
    if cues.is_empty() {
        return Err("These subtitles could not be read.".into());
    }
    crate::cues::find_sentences(&mut cues);
    Ok(cues)
}

/// Makes a copy of the film with subtitles inside it. Picture and sound are copied as they are.
pub fn pack(
    engines: &Engines,
    film: &Path,
    files: &[(&'static languages::Language, std::path::PathBuf)],
    to: &Path,
    stop: &Stop,
    progress: &dyn Fn(f64),
) -> Result<()> {
    if to.exists() {
        return Err(format!("{} is there already.", to.display()));
    }
    let found = look(engines, film)?;
    let mut command = engines.command("ffmpeg");
    command.args(["-hide_banner", "-nostdin", "-y", "-v", "error", "-progress", "pipe:1", "-i"]).arg(film);
    for (_, file) in files {
        command.arg("-i").arg(file);
    }
    // Ours come first, because players begin with the first.
    command.args(["-map", "0:V?", "-map", "0:a?"]);
    for i in 1..=files.len() {
        command.args(["-map", &format!("{i}:0")]);
    }
    command.args(["-map", "0:s?", "-map", "0:t?", "-c", "copy"]);
    // An .mp4 keeps its subtitles in a way of its own, which an .mkv doesn't know.
    for (i, own) in found.subtitles.iter().enumerate() {
        if own.text && film.extension().is_some_and(|e| ["mp4", "m4v", "mov"].iter().any(|x| e.eq_ignore_ascii_case(x)))
        {
            command.args([&format!("-c:s:{}", files.len() + i), "subrip"]);
        }
    }
    for (i, (language, _)) in files.iter().enumerate() {
        command.args([
            &format!("-metadata:s:s:{i}"),
            &format!("language={}", language.code.split('-').next().unwrap_or("und")),
        ]);
        command.args([&format!("-metadata:s:s:{i}"), &format!("title={} (Parrotfish)", language.name)]);
    }
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    command.args(["-f", "matroska"]).arg(&part).stderr(std::process::Stdio::piped());
    let result = watch(&mut command, found.length, stop, progress).and_then(|(ok, said)| {
        if !ok {
            return Err(format!("The copy could not be made. {}", last_line(&said)));
        }
        std::fs::rename(&part, to).map_err(|e| format!("The copy could not be saved: {e}"))
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// One picture of the film, as a JPEG.
pub fn picture(engines: &Engines, film: &Path, ms: i64, width: u32) -> Option<Vec<u8>> {
    let out = engines
        .command("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-v", "error", "-ss", &format!("{:.3}", ms.max(0) as f64 / 1000.0), "-i"])
        .arg(film)
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf", &format!("scale={width}:-2"), "-q:v", "4"])
        .args(["-f", "image2pipe", "-c:v", "mjpeg", "pipe:1"])
        .output()
        .ok()?;
    (out.stdout.len() > 100).then_some(out.stdout)
}

/// A few seconds of the sound, as a WAV file.
pub fn clip(engines: &Engines, film: &Path, track: u32, from: i64, to: i64) -> Option<Vec<u8>> {
    const RATE: u32 = 32_000;
    let seconds = |ms: i64| format!("{:.3}", ms.max(0) as f64 / 1000.0);
    let out = engines
        .command("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-v", "error", "-ss", &seconds(from), "-t", &seconds(to - from), "-i"])
        .arg(film)
        .args(["-map", &format!("0:{track}"), "-ac", "1", "-ar", &RATE.to_string(), "-f", "s16le", "pipe:1"])
        .output()
        .ok()?;
    let size = out.stdout.len() as u32;
    let mut wav = Vec::with_capacity(out.stdout.len() + 44);
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(out.stdout);
    (size > 0).then_some(wav)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_what_ffprobe_says() {
        let film = parse(
            br#"{"streams":[
              {"index":0,"codec_type":"video","codec_name":"hevc","disposition":{"default":1}},
              {"index":1,"codec_type":"audio","codec_name":"eac3","channels":6,"channel_layout":"5.1(side)","disposition":{"default":1},"tags":{"language":"jpn"}},
              {"index":2,"codec_type":"audio","codec_name":"aac","channels":2,"channel_layout":"stereo","tags":{"LANGUAGE":"eng","title":"Commentary"}},
              {"index":3,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng"}},
              {"index":4,"codec_type":"subtitle","codec_name":"hdmv_pgs_subtitle","tags":{"language":"und"}},
              {"index":5,"codec_type":"subtitle","codec_name":"ass","disposition":{"forced":1}},
              {"index":6,"codec_type":"video","codec_name":"mjpeg","disposition":{"attached_pic":1}}],
              "format":{"duration":"7384.500000"}}"#,
        )
        .unwrap();
        assert_eq!(film.length, 7_384_500);
        assert!(film.picture);
        assert_eq!(film.sounds.len(), 2);
        assert_eq!(film.sounds[0].language.as_deref(), Some("ja"));
        assert!(film.sounds[0].center && !film.sounds[1].center);
        assert_eq!(film.sounds[1].title.as_deref(), Some("Commentary"));
        assert_eq!(film.subtitles.iter().map(|s| s.text).collect::<Vec<_>>(), [true, false, true]);
        assert!(film.subtitles[2].forced && !film.subtitles[0].forced);
        assert_eq!(film.subtitles[1].language, None);
    }

    #[test]
    fn says_when_it_is_not_a_film() {
        assert!(parse(b"").is_err());
    }
}
