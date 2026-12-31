//! Hears what is said in a film.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Stdio};

use serde::Deserialize;

use crate::cues::{Word, tidy};
use crate::engines::{Card, Engines, Running};
use crate::models::{Family, Model};
use crate::voice::Voice;
use crate::{Result, Stop};

#[derive(Deserialize)]
struct Line {
    error: Option<String>,
    ready: Option<bool>,
    speech: Option<Vec<u8>>,
    loud: Option<Vec<u8>>,
    language: Option<String>,
    #[serde(default)]
    p: f64,
    words: Option<Vec<Word>>,
}

struct Talk {
    run: Running,
    ask: Option<ChildStdin>,
    lines: std::io::Lines<BufReader<ChildStdout>>,
}

impl Talk {
    fn start(command: &mut std::process::Command) -> Result<Talk> {
        let mut run = Running::start(command.stdin(Stdio::piped()))?;
        let ask = run.0.stdin.take();
        let out = run.0.stdout.take().ok_or("The listener has no voice.")?;
        Ok(Talk { run, ask, lines: BufReader::new(out).lines() })
    }

    fn hear(&mut self) -> Result<Option<Line>> {
        let Some(line) = self.lines.next() else { return Ok(None) };
        let line = line.map_err(|e| format!("The listener stopped: {e}"))?;
        let line: Line = serde_json::from_str(&line).map_err(|_| "The listener said something odd.".to_string())?;
        match line.error {
            Some(why) => Err(why),
            None => Ok(Some(line)),
        }
    }

    fn ask(&mut self, question: &str) -> Result<Line> {
        let gone = || {
            "The listener stopped. The graphics card may have run out of memory: close games and other programs that use it, or choose a smaller model.".to_string()
        };
        let pipe = self.ask.as_mut().ok_or_else(gone)?;
        writeln!(pipe, "{question}").and_then(|()| pipe.flush()).map_err(|_| gone())?;
        self.hear()?.ok_or_else(gone)
    }
}

/// Finds where somebody speaks.
pub fn find_voice(engines: &Engines, sound: &Path, stop: &Stop) -> Result<Voice> {
    let mut command = engines.command("listen");
    command.args(["speech", "--model"]).arg(engines.speech_model()).arg("--audio").arg(sound);
    let mut talk = Talk::start(&mut command)?;
    let mut voice = Voice::default();
    while let Some(line) = talk.hear()? {
        stop.check()?;
        voice.chances.extend(line.speech.unwrap_or_default());
        voice.loud.extend(line.loud.unwrap_or_default());
    }
    if !talk.run.0.wait().is_ok_and(|s| s.success()) {
        return Err("The speech finder stopped.".into());
    }
    Ok(voice)
}

/// A model that is ready to listen to one film.
pub struct Listener {
    talk: Talk,
    family: Family,
}

impl Listener {
    pub fn start(engines: &Engines, model: &Model, file: &Path, sound: &Path, card: Option<&Card>) -> Result<Listener> {
        let mut command = engines.command("listen");
        command.args(["words", "--family", if model.family == Family::Parakeet { "parakeet" } else { "whisper" }]);
        command.arg("--model").arg(file).arg("--audio").arg(sound);
        let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 12));
        command.args(["--threads", &threads.to_string()]);
        match card {
            Some(card) => command.args(["--device", &card.id.to_string()]),
            None => command.arg("--cpu"),
        };
        if let Some(heads) = model.heads {
            command.args(["--heads", heads]);
        }
        let mut talk = Talk::start(&mut command)?;
        match talk.hear()? {
            Some(line) if line.ready == Some(true) => Ok(Listener { talk, family: model.family }),
            _ => Err("The model could not be loaded. There may not be enough memory for it.".into()),
        }
    }

    /// Which language is spoken, from the parts of the film where most is said. Whisper's name for it.
    pub fn language(&mut self, voice: &Voice, pieces: &[(i64, i64)], stop: &Stop) -> Result<Option<String>> {
        if self.family == Family::Parakeet {
            return Ok(None);
        }
        let mut most: Vec<_> = pieces.iter().map(|&(a, b)| (voice.spoken(a, b), a, b)).collect();
        most.sort_by(|a, b| b.cmp(a));
        let mut votes = std::collections::HashMap::<String, f64>::new();
        for (_, start, end) in most.into_iter().take(6) {
            stop.check()?;
            let line = self.talk.ask(&format!("{start} {end} ?"))?;
            if let Some(language) = line.language {
                *votes.entry(language).or_default() += line.p;
            }
        }
        Ok(votes.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(l, _)| l))
    }

    fn once(&mut self, piece: (i64, i64), language: &str) -> Result<Vec<Word>> {
        let line = self.talk.ask(&format!("{} {} {language}", piece.0, piece.1))?;
        Ok(line.words.unwrap_or_default())
    }

    /// What is said in a piece of the film.
    pub fn words(&mut self, piece: (i64, i64), language: &str, voice: &Voice) -> Result<Vec<Word>> {
        let mut words = self.once(piece, language)?;
        // Music or silence before the first word can bring Whisper out of step: it goes in circles, or
        // forgets full stops and capitals. Then it hears only the parts with a voice.
        if lost(&words, language) {
            for part in voice.unheard(piece, &[]) {
                let again = self.around(part, piece, language)?;
                if !again.is_empty() && !lost(&again, language) {
                    words.retain(|w| w.end <= part.0 - 300 || w.start >= part.1 + 300);
                    words.extend(again);
                    words.sort_by_key(|w| w.start);
                }
            }
        }
        // And it can miss a line between long silences.
        let times: Vec<(i64, i64)> = tidy(&words, voice).iter().map(|w| (w.start, w.end)).collect();
        for part in voice.unheard(piece, &times) {
            words.extend(self.around(part, piece, language)?);
            words.sort_by_key(|w| w.start);
        }
        Ok(words)
    }

    /// Hears only this part, with a little of what is around it.
    fn around(&mut self, part: (i64, i64), piece: (i64, i64), language: &str) -> Result<Vec<Word>> {
        let more = self.once(((part.0 - 700).max(piece.0), (part.1 + 700).min(piece.1)), language)?;
        Ok(more.into_iter().filter(|w| w.end > part.0 - 300 && w.start < part.1 + 300).collect())
    }
}

/// Whether a model lost its way: no full stop or comma in all that text, or the same words over and over.
fn lost(words: &[Word], language: &str) -> bool {
    const WITHOUT_STOPS: [&str; 5] = ["th", "lo", "my", "km", "bo"];
    let text: String = words.iter().map(|w| w.text.as_str()).collect();
    let flat = !WITHOUT_STOPS.contains(&language)
        && crate::text::columns(&text) > 50
        && !text.contains(['.', ',', '?', '!', '…', '。', '、', '，', '？', '！', '؟', '،', '।', '։', '።']);
    let threes: std::collections::HashSet<_> = words.windows(3).map(|w| [&w[0].text, &w[1].text, &w[2].text]).collect();
    flat || (words.len() > 24 && threes.len() * 2 < words.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<Word> {
        text.split_inclusive(' ').map(|w| Word { text: format!(" {}", w.trim()), start: 0, end: 1, p: 1.0 }).collect()
    }

    #[test]
    fn notices_when_a_model_is_lost() {
        assert!(lost(
            &said("you're a jerk Tom look Celia we have to follow our passions you have your robotics"),
            "en"
        ));
        assert!(!lost(
            &said("You're a jerk, Tom. Look, Celia, we have to follow our passions. You have your robotics."),
            "en"
        ));
        assert!(lost(&said(&"You don't have to trust me. ".repeat(8)), "en"));
        assert!(!lost(&said("No! No! No!"), "en"));
        assert!(!lost(&said("ผมไม่ได้กลัว แต่ว่ามันเป็นเพราะฝันร้ายที่ผมถูกไล่ล่าโดยหุ่นยนต์ตัวใหญ่ยักษ์"), "th"));
    }
}
