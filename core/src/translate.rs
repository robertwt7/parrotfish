//! Translates sentences with a language model, which runs in llama.cpp on this computer.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cues::Cue;
use crate::engines::{Card, Engines, Running};
use crate::text::{columns, divide, is_spaceless};
use crate::{Result, STOPPED, Stop};

/// How many sentences go together. On Tears of Steel ten gave better translations than one at a
/// time, in every language we tried, and 25 gave nothing more.
const TOGETHER: usize = 10;
/// How many of the sentences before are shown as background.
const BEFORE: usize = 4;
/// What one request may take: the question, the sentences and the answer.
const TOKENS: usize = 3072;

pub struct Translator {
    server: Mutex<Running>,
    agent: ureq::Agent,
    url: String,
    key: String,
    /// How many requests it works on at the same time.
    lanes: usize,
}

impl Translator {
    /// `whole` says that all of the model goes on the graphics card.
    pub fn start(engines: &Engines, file: &Path, card: Option<&Card>, whole: bool, stop: &Stop) -> Result<Translator> {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("There is no free port for the translator: {e}"))?
            .port();
        // Web pages can reach every port of this computer. Without the key they get nothing.
        let key = secret();
        let lanes = match card {
            Some(card) if whole && card.total > 9_000_000_000 => 4,
            Some(_) if whole => 2,
            _ => 1,
        };
        let mut command = engines.command("llama-server");
        command
            .arg("--model")
            .arg(file)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["--ctx-size", &(TOKENS * lanes).to_string(), "--parallel", &lanes.to_string()])
            .args(["--no-ui", "--offline", "--no-slots", "--cache-ram", "0"])
            .env("LLAMA_API_KEY", &key)
            .stdout(std::process::Stdio::null());
        // Without a number of layers it puts as much on the card as there is free memory for.
        command.args(["--device", card.map_or("none", |c| &c.key)]);
        #[cfg(unix)]
        let mut command = guarded(command);
        let server = Running::start(&mut command)?;
        let agent = ureq::Agent::config_builder().http_status_as_error(false).proxy(None).build().into();
        let url = format!("http://127.0.0.1:{port}");
        let translator = Translator { server: Mutex::new(server), agent, url, key, lanes };

        let begun = Instant::now();
        loop {
            stop.check()?;
            if translator.ended() || begun.elapsed() > Duration::from_secs(600) {
                return Err("The translation model could not be loaded. There may not be enough memory for it: close other programs, or choose a smaller model.".into());
            }
            let answer = translator.agent.get(format!("{}/health", translator.url)).call();
            if answer.is_ok_and(|a| a.status() == 200) {
                return Ok(translator);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn ended(&self) -> bool {
        self.server.lock().is_ok_and(|mut s| s.ended())
    }

    fn ask(&self, body: &Value) -> Result<String> {
        let gone = |_| {
            "The translator stopped. There may not be enough memory for this model: close other programs, or choose a smaller one.".to_string()
        };
        let mut answer = self
            .agent
            .post(format!("{}/v1/chat/completions", self.url))
            .header("Authorization", &format!("Bearer {}", self.key))
            .send_json(body)
            .map_err(gone)?;
        let answer: Value = answer.body_mut().read_json().map_err(gone)?;
        match answer["choices"][0]["message"]["content"].as_str() {
            Some(text) => Ok(text.to_string()),
            None => Err(format!("The translator said: {}", answer["error"]["message"].as_str().unwrap_or("nothing"))),
        }
    }

    /// Always gives one translation for each sentence, in the same order.
    fn batch(&self, sentences: &[&str], before: &[&str], language: &str) -> Result<Vec<String>> {
        if let [sentence] = sentences {
            return Ok(vec![self.one(sentence, before, language)?]);
        }
        let keys: Vec<String> = (1..=sentences.len()).map(|i| i.to_string()).collect();
        let data: serde_json::Map<String, Value> =
            keys.iter().zip(sentences).map(|(k, s)| (k.clone(), json!(s))).collect();
        let shape: serde_json::Map<String, Value> =
            keys.iter().map(|k| (k.clone(), json!({"type": "string"}))).collect();
        let prompt = format!(
            "{}### Task\nTranslate the user-facing text within the following JSON data into {language}. Each value is one line of a film's subtitles, in order.\n\n\
             ### Strict Rules\n1. Structure Preservation: keep the keys exactly as they are.\n\
             2. Translate every value, and only the values. Do not move words from one value to another.\n\n\
             ### Source Data\n{}",
            background(before),
            serde_json::to_string_pretty(&data).unwrap_or_default(),
        );
        let answer = self.ask(&json!({
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0,
            "repeat_penalty": 1.05,
            "max_tokens": room(sentences),
            // The model can only answer in this shape, so no line can go missing.
            "response_format": {"type": "json_schema", "json_schema": {"name": "subtitles", "strict": true, "schema": {
                "type": "object", "properties": shape, "required": keys, "additionalProperties": false}}},
        }))?;
        let answer: BTreeMap<String, String> = serde_json::from_str(&answer).unwrap_or_default();
        let found: Option<Vec<String>> = keys
            .iter()
            .zip(sentences)
            .map(|(k, s)| answer.get(k).map(|t| clean(t, s)).filter(|t| !t.is_empty()))
            .collect();
        if let Some(found) = found {
            return Ok(found);
        }
        // It got stuck on one of them, a long scream for example. Halving finds which.
        let (first, second) = sentences.split_at(sentences.len() / 2);
        let mut all = self.batch(first, before, language)?;
        all.extend(self.batch(second, &first[first.len().saturating_sub(BEFORE)..], language)?);
        Ok(all)
    }

    fn one(&self, sentence: &str, before: &[&str], language: &str) -> Result<String> {
        let prompt = if before.is_empty() {
            format!(
                "Translate the following text into {language}. Note that you should only output the translated result without any additional explanation:\n\n{sentence}"
            )
        } else {
            format!(
                "{}Please translate the following text into {language}, taking the provided background information into consideration. Note that you should only output the translated result without any additional explanation.\n\n[Source Text]\n{sentence}",
                background(before)
            )
        };
        let answer = self.ask(&json!({
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0,
            "repeat_penalty": 1.05,
            "max_tokens": room(&[sentence]),
        }))?;
        let text = clean(&answer, sentence);
        // Better the original than nothing, or a page of the same letter.
        Ok(if text.is_empty() || columns(&text) > columns(sentence) * 5 + 40 { sentence.to_string() } else { text })
    }

    /// Translates every sentence that isn't in `done` yet. Calls `each` whenever some are ready.
    pub fn sentences(
        &self,
        sentences: &[String],
        language: &str,
        done: &BTreeMap<usize, String>,
        stop: &Stop,
        each: &mut dyn FnMut(Vec<(usize, String)>),
    ) -> Result<()> {
        let batches: Vec<Vec<usize>> =
            batches(sentences).into_iter().filter(|b| b.iter().any(|i| !done.contains_key(i))).collect();
        let next = AtomicUsize::new(0);
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            for _ in 0..self.lanes {
                let (send, next, batches) = (send.clone(), &next, &batches);
                scope.spawn(move || {
                    while let Some(batch) = batches.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let first = batch[0];
                        let before: Vec<&str> =
                            sentences[first.saturating_sub(BEFORE)..first].iter().map(String::as_str).collect();
                        let texts: Vec<&str> = batch.iter().map(|&i| sentences[i].as_str()).collect();
                        let answer = self.batch(&texts, &before, language);
                        let failed = answer.is_err();
                        let _ = send.send(answer.map(|a| batch.iter().copied().zip(a).collect::<Vec<_>>()));
                        if failed {
                            return;
                        }
                    }
                });
            }
            drop(send);
            let end = |why: String| {
                // Ends the requests that are still waiting for an answer.
                next.store(usize::MAX / 2, Ordering::Relaxed);
                if let Ok(mut server) = self.server.lock() {
                    server.end();
                }
                Err(why)
            };
            loop {
                if stop.asked() {
                    return end(STOPPED.into());
                }
                match receive.recv_timeout(Duration::from_millis(100)) {
                    Ok(Ok(some)) => each(some),
                    Ok(Err(why)) => return end(if stop.asked() { STOPPED.into() } else { why }),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                }
            }
        })
    }
}

fn background(before: &[&str]) -> String {
    if before.is_empty() {
        return String::new();
    }
    format!(
        "[Background Information]\nThese are the subtitles of a film. The lines just before were:\n{}\n\n",
        before.join("\n")
    )
}

/// More than any translation needs, and an end for a model that is stuck.
fn room(sentences: &[&str]) -> usize {
    (80 + sentences.iter().map(|s| s.len() * 2 + 12).sum::<usize>()).min(TOKENS / 2)
}

fn clean(text: &str, original: &str) -> String {
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // Sometimes a quote is closed that was never opened.
    for (open, close) in [('「', '」'), ('『', '』'), ('“', '”'), ('«', '»')] {
        if text.ends_with(close) && !text.contains(open) && !original.ends_with(close) {
            text.pop();
        }
    }
    // Or there are quotes around all of it.
    if text.len() > 2 && text.starts_with('"') && text.ends_with('"') && !original.starts_with('"') {
        text = text[1..text.len() - 1].to_string();
    }
    // French puts a space before these, and nobody wants a line that is only "!".
    for mark in ["!", "?", ";", ":", "»", "%"] {
        text = text.replace(&format!(" {mark}"), &format!("\u{a0}{mark}"));
    }
    text.replace("« ", "«\u{a0}")
}

/// Ten at a time, or fewer when they are long.
fn batches(sentences: &[String]) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = Vec::new();
    let mut size = 0;
    for (i, sentence) in sentences.iter().enumerate() {
        let full = all.last().is_none_or(|b| b.len() >= TOGETHER) || size + sentence.len() > 1_000;
        if full {
            all.push(Vec::new());
            size = 0;
        }
        size += sentence.len();
        if let Some(last) = all.last_mut() {
            last.push(i);
        }
    }
    all
}

/// The sentences of a film, whole.
pub fn whole(cues: &[Cue]) -> Vec<String> {
    let mut sentences: Vec<String> = Vec::new();
    for (i, cue) in cues.iter().enumerate() {
        match sentences.last_mut() {
            Some(last) if cues[i - 1].sentence == cue.sentence => {
                if !last.ends_with(is_spaceless) {
                    last.push(' ');
                }
                last.push_str(&cue.text);
            }
            _ => sentences.push(cue.text.clone()),
        }
    }
    sentences
}

/// Puts translated sentences back on the subtitles they came from.
pub fn spread(cues: &[Cue], sentences: &BTreeMap<usize, String>) -> Vec<String> {
    let mut texts = Vec::with_capacity(cues.len());
    for (number, group) in cues.chunk_by(|a, b| a.sentence == b.sentence).enumerate() {
        let shares: Vec<usize> = group.iter().map(|c| columns(&c.text).max(1)).collect();
        texts.extend(divide(sentences.get(&number).map_or("", String::as_str), &shares));
    }
    texts
}

fn secret() -> String {
    use std::hash::{BuildHasher, Hasher};
    // The standard library takes the seeds of its hash maps from the system's randomness.
    (0..2).map(|_| format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish())).collect()
}

/// On a Mac nothing ends a program when the one that started it crashes. So a shell waits for us to
/// be gone, and then ends it.
#[cfg(unix)]
fn guarded(command: std::process::Command) -> std::process::Command {
    let mut shell = std::process::Command::new("/bin/sh");
    shell
        .args([
            "-c",
            "exec 3<&0; \"$@\" </dev/null 3<&- & pid=$!; (cat <&3 >/dev/null; kill -9 $pid 2>/dev/null) & wait $pid",
            "sh",
        ])
        .arg(command.get_program())
        .args(command.get_args());
    for (name, value) in command.get_envs() {
        if let Some(value) = value {
            shell.env(name, value);
        }
    }
    shell.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    shell
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(text: &str, sentence: usize) -> Cue {
        Cue { start: 0, end: 1, text: text.into(), sentence }
    }

    #[test]
    fn sentences_are_whole_for_the_translator_and_divided_after() {
        let cues = [
            cue("I have nightmares that I'm being chased", 0),
            cue("by these giant robotic claws.", 0),
            cue("Whatever.", 1),
        ];
        assert_eq!(
            whole(&cues),
            ["I have nightmares that I'm being chased by these giant robotic claws.", "Whatever."]
        );
        let german = BTreeMap::from([
            (0, "Ich habe Albträume, in denen ich von riesigen Roboterklauen gejagt werde.".to_string()),
            (1, "Egal.".to_string()),
        ]);
        let texts = spread(&cues, &german);
        assert_eq!(texts.len(), 3);
        assert_eq!(format!("{} {}", texts[0], texts[1]), german[&0]);
        assert_eq!(texts[2], "Egal.");
    }

    #[test]
    fn batches_hold_every_sentence_once() {
        let sentences: Vec<String> = (0..37).map(|i| "word ".repeat(1 + i * 5)).collect();
        let batches = batches(&sentences);
        assert_eq!(batches.concat(), (0..37).collect::<Vec<_>>());
        assert!(batches.iter().all(|b| b.len() <= TOGETHER));
    }

    #[test]
    fn quotes_that_a_model_adds_are_taken_off() {
        assert_eq!(
            clean("君は下にいるべきじゃないのか？」", "Shouldn't you be down there?"),
            "君は下にいるべきじゃないのか？"
        );
        assert_eq!(clean("\"Egal.\"", "Whatever."), "Egal.");
        assert_eq!(
            clean("\"Vierzig Jahre später\" Egal.", "\"Forty years later\" Whatever."),
            "\"Vierzig Jahre später\" Egal."
        );
    }

    #[test]
    fn french_marks_stay_with_their_word() {
        let text = clean("Vous avez vu ça, monsieur le capitaine de ce vaisseau ? Allez !", "Did you see that?");
        assert!(text.ends_with("vaisseau\u{a0}? Allez\u{a0}!"));
        let cues = [cue("Did you see that, captain", 0), cue("of this ship? Go!", 0)];
        let texts = spread(&cues, &BTreeMap::from([(0, text)]));
        assert!(texts.iter().all(|t| !t.starts_with(['?', '!'])), "{texts:?}");
        assert!(texts.concat().contains("Allez\u{a0}!"), "{texts:?}");
    }

    #[test]
    fn secrets_differ() {
        assert_ne!(secret(), secret());
        assert_eq!(secret().len(), 32);
    }
}
