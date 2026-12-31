//! From a film to its subtitles.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::awake::Awake;
use crate::cues::{Cue, Word, from_words};
use crate::engines::{Card, Engines};
use crate::languages::{self, Language};
use crate::listen::{Listener, find_voice};
use crate::media::Film;
use crate::models::{self, Family, Fit, Job, Model};
use crate::store::{Saved, Source, Store};
use crate::translate::{Translator, spread, whole};
use crate::{Result, Stop, media};

/// What somebody wants for a film.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub film: PathBuf,
    pub source: Source,
    /// Which language is spoken, if somebody said so.
    pub spoken: Option<String>,
    /// Whether to write down what is said, too.
    pub original: bool,
    /// The languages to translate into.
    pub languages: Vec<String>,
    /// Begin again, although there is something already.
    #[serde(default)]
    pub again: bool,
}

/// What is happening, for whoever is watching.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind")]
pub enum Step {
    /// `done` goes from 0 to 1.
    Doing {
        stage: Stage,
        language: Option<String>,
        done: f64,
    },
    /// These lines were just heard.
    Heard {
        cues: Vec<Cue>,
    },
    /// All lines are there, in this language.
    Lines {
        language: String,
        cues: Vec<Cue>,
    },
    /// These were just translated: which subtitle, and what it says.
    Translated {
        language: String,
        texts: Vec<(usize, String)>,
    },
    Written {
        language: String,
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Takes the sound from the film.
    Sound,
    /// Finds where somebody speaks.
    Voice,
    /// Loads a model.
    Loading,
    Listening,
    Translating,
}

pub struct Shop<'a> {
    pub engines: &'a Engines,
    pub store: &'a Store,
    pub card: Option<&'a Card>,
    /// Of the computer, in bytes.
    pub memory: u64,
}

pub fn memory() -> u64 {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    system.total_memory()
}

impl Shop<'_> {
    /// The model that was chosen, or the one that suits this computer.
    pub fn model(&self, job: Job) -> &'static Model {
        let settings = self.store.settings();
        let (speech, translation) = models::recommended(self.card, self.memory);
        let (chosen, best) = match job {
            Job::Speech => (settings.speech, speech),
            Job::Translation => (settings.translation, translation),
        };
        let chosen = chosen.and_then(|id| models::find(&id)).filter(|m| m.job == job);
        chosen.or_else(|| models::find(best)).unwrap_or(&models::MODELS[0])
    }

    fn file(&self, model: &Model) -> Result<PathBuf> {
        let folder = self.store.models();
        if !model.is_here(&folder) {
            return Err(format!("{} isn't downloaded yet.", model.name));
        }
        if models::fit(model, self.card, self.memory) == Fit::No {
            return Err(format!(
                "{} needs more memory than this computer has. Please choose a smaller model.",
                model.name
            ));
        }
        Ok(model.file(&folder))
    }

    /// Makes every subtitle of an order. What was made before for this film isn't made again.
    pub fn make(&self, order: &Order, stop: &Stop, tell: &dyn Fn(Step)) -> Result<Saved> {
        let _awake = Awake::new();
        let mut saved = match self.before(order) {
            Some(saved) => saved,
            None => {
                let found = media::look(self.engines, &order.film)?;
                let (language, cues, speech) = match order.source {
                    Source::Subtitles { track } => self.read(order, &found, track)?,
                    Source::Sound { track } => self.listen(order, &found, track, stop, tell)?,
                };
                if cues.is_empty() {
                    return Err("Nobody says anything in this film, as far as this model can hear.".into());
                }
                let mut saved = Saved::new(&order.film, found, order.source.clone(), speech, &language, cues);
                // Otherwise it would forget that these files are its own.
                if let Some(old) = self.store.film(&order.film) {
                    saved.files = old.files;
                }
                self.store.save_film(&saved)?;
                self.store.forget_heard(&order.film);
                saved
            }
        };
        tell(Step::Lines { language: saved.language.clone(), cues: saved.cues.clone() });
        if order.original {
            self.write(&mut saved, None, tell)?;
        }

        let wanted: Vec<&Language> = order
            .languages
            .iter()
            .filter(|code| **code != saved.language)
            .filter_map(|code| languages::find(code))
            .collect();
        if wanted.iter().any(|l| !saved.translations.contains_key(l.code)) {
            let model = self.model(Job::Translation);
            let file = self.file(model)?;
            tell(Step::Doing { stage: Stage::Loading, language: None, done: 0.0 });
            let whole_model = self.card.is_some_and(|c| models::fits_on(model, c));
            let translator = Translator::start(self.engines, &file, self.card, whole_model, stop)?;
            for language in &wanted {
                if !saved.translations.contains_key(language.code) {
                    self.translate(&mut saved, &translator, language, stop, tell)?;
                    self.write(&mut saved, Some(language.code), tell)?;
                }
            }
        }
        // Those that were there already, in case somebody removed the files.
        for language in &wanted {
            self.write(&mut saved, Some(language.code), tell)?;
        }
        Ok(saved)
    }

    /// What was made earlier, if it came from the same track. Adding a language never listens again,
    /// even when another model is chosen now, because somebody may have corrected lines by hand.
    fn before(&self, order: &Order) -> Option<Saved> {
        let saved = self.store.film(&order.film).filter(|_| !order.again)?;
        let same_language = order.spoken.as_ref().is_none_or(|s| *s == saved.language);
        (saved.source == order.source && same_language).then_some(saved)
    }

    fn write(&self, saved: &mut Saved, language: Option<&str>, tell: &dyn Fn(Step)) -> Result<()> {
        let language = language.unwrap_or(&saved.language).to_string();
        let path = saved.write_file(&language, self.store.settings().subtitles.as_deref())?;
        self.store.save_film(saved)?;
        tell(Step::Written { language, path });
        Ok(())
    }

    fn read(&self, order: &Order, film: &Film, track: u32) -> Result<(String, Vec<Cue>, Option<String>)> {
        let cues = media::read_subtitles(self.engines, &order.film, track)?;
        let said = || film.subtitles.iter().find(|s| s.track == track)?.language.clone();
        let guessed = || {
            let text: String = cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
            languages::guess(&text).map(|l| l.code.to_string())
        };
        let language = order.spoken.clone().or_else(said).or_else(guessed);
        Ok((language.unwrap_or_else(|| "und".into()), cues, None))
    }

    fn listen(
        &self,
        order: &Order,
        film: &Film,
        track: u32,
        stop: &Stop,
        tell: &dyn Fn(Step),
    ) -> Result<(String, Vec<Cue>, Option<String>)> {
        let model = self.model(Job::Speech);
        let file = self.file(model)?;
        let sound = film.sounds.iter().find(|s| s.track == track).ok_or("This film has no such sound track.")?;

        let spoken = order.spoken.as_deref().and_then(languages::find);
        let marked = sound.language.as_deref().and_then(languages::find);
        if model.family == Family::Parakeet
            && let Some(language) = spoken.or(marked)
            && language.parakeet.is_none()
        {
            return Err(format!(
                "{} can't hear {}. Please choose a Whisper model for this film.",
                model.name, language.name
            ));
        }
        if let Some(language) = spoken
            && language.whisper.is_none()
        {
            return Err(format!("No model here can hear {}.", language.name));
        }

        let doing = |stage, done| tell(Step::Doing { stage, language: None, done });
        doing(Stage::Sound, 0.0);
        let temporary = Temporary::new(&self.store.folder)?;
        media::take_sound(self.engines, &order.film, sound, film.length, &temporary.0, stop, &|done| {
            doing(Stage::Sound, done)
        })?;
        doing(Stage::Voice, 0.0);
        let voice = find_voice(self.engines, &temporary.0, stop)?;
        let pieces = voice.pieces();

        doing(Stage::Loading, 0.0);
        let card = self.card.filter(|c| models::fits_on(model, c));
        let mut listener = Listener::start(self.engines, model, &file, &temporary.0, card)?;
        // What a language is called differs between Whisper and the names of files.
        if order.again {
            self.store.forget_heard(&order.film);
        }
        let mut heard = self
            .store
            .heard(&order.film)
            .filter(|h| h.speech == model.id && h.source.as_ref() == Some(&order.source))
            .filter(|h| spoken.is_none_or(|s| s.whisper == Some(h.language.as_str())))
            .unwrap_or_default();
        if heard.speech.is_empty() {
            heard.speech = model.id.into();
            heard.source = Some(order.source.clone());
            heard.language = match spoken.and_then(|l| l.whisper) {
                // Only the large ones learned Cantonese. To the small one it's Chinese.
                Some("yue") if model.heads == Some("small") => "zh".into(),
                Some(name) => name.into(),
                None => listener.language(&voice, &pieces, stop)?.unwrap_or_else(|| "auto".into()),
            };
        }

        let mut words: Vec<Word> = Vec::new();
        let mut saved = Instant::now();
        for (i, piece) in pieces.iter().enumerate() {
            if stop.asked() {
                self.store.save_heard(&order.film, &mut heard)?;
                return Err(crate::STOPPED.into());
            }
            doing(Stage::Listening, i as f64 / pieces.len() as f64);
            let new = match heard.pieces.iter().find(|(p, _)| p == piece) {
                Some((_, words)) => words.clone(),
                None => {
                    let new = listener.words(*piece, &heard.language, &voice)?;
                    heard.pieces.push((*piece, new.clone()));
                    if saved.elapsed() > Duration::from_secs(20) {
                        self.store.save_heard(&order.film, &mut heard)?;
                        saved = Instant::now();
                    }
                    new
                }
            };
            let cues = from_words(&new, &voice);
            if !cues.is_empty() {
                tell(Step::Heard { cues });
            }
            words.extend(new);
        }
        doing(Stage::Listening, 1.0);
        let cues = from_words(&words, &voice);
        let language = languages::LANGUAGES
            .iter()
            .find(|l| l.whisper == Some(heard.language.as_str()))
            .or(spoken)
            .or_else(|| languages::guess(&cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ")))
            .or(marked);
        Ok((language.map_or("und", |l| l.code).into(), cues, Some(model.id.into())))
    }

    fn translate(
        &self,
        saved: &mut Saved,
        translator: &Translator,
        language: &Language,
        stop: &Stop,
        tell: &dyn Fn(Step),
    ) -> Result<()> {
        let name = language.translate.ok_or_else(|| format!("The translator doesn't know {}.", language.name))?;
        let sentences = whole(&saved.cues);
        // Where each sentence begins, among the subtitles.
        let mut starts = vec![0];
        for group in saved.cues.chunk_by(|a, b| a.sentence == b.sentence) {
            starts.push(starts[starts.len() - 1] + group.len());
        }
        let mut done = saved.drafts.remove(language.code).unwrap_or_default();
        let doing = |done: usize| {
            let done = done as f64 / sentences.len().max(1) as f64;
            tell(Step::Doing { stage: Stage::Translating, language: Some(language.code.into()), done });
        };
        doing(done.len());
        let before = done.clone();
        let mut last = Instant::now();
        let cues = saved.cues.clone();
        let mut keep = |done: &std::collections::BTreeMap<usize, String>| {
            saved.drafts.insert(language.code.into(), done.clone());
            self.store.save_film(saved)
        };
        let result = translator.sentences(&sentences, name, &before, stop, &mut |some| {
            let mut texts = Vec::new();
            for (number, text) in &some {
                let group = &cues[starts[*number]..starts[number + 1]];
                let shares: Vec<usize> = group.iter().map(|c| crate::text::columns(&c.text).max(1)).collect();
                texts
                    .extend(crate::text::divide(text, &shares).into_iter().zip(starts[*number]..).map(|(t, i)| (i, t)));
            }
            tell(Step::Translated { language: language.code.into(), texts });
            done.extend(some);
            doing(done.len());
            if last.elapsed() > Duration::from_secs(20) {
                let _ = keep(&done);
                last = Instant::now();
            }
        });
        if let Err(why) = result {
            let _ = keep(&done);
            return Err(why);
        }
        saved.drafts.remove(language.code);
        saved.translations.insert(language.code.into(), spread(&saved.cues, &done));
        self.store.save_film(saved)
    }

    /// Changes one line, and the file with it.
    pub fn edit(&self, film: &Path, language: &str, line: usize, text: &str) -> Result<Saved> {
        let mut saved = self.store.film(film).ok_or("This film has no subtitles yet.")?;
        let text = crate::text::one_line(text);
        if language == saved.language {
            saved.cues.get_mut(line).ok_or("There is no such line.")?.text = text;
        } else {
            let texts = saved.translations.get_mut(language).ok_or("There are no subtitles in this language.")?;
            *texts.get_mut(line).ok_or("There is no such line.")? = text;
        }
        if saved.files.contains_key(language) {
            saved.write_file(language, self.store.settings().subtitles.as_deref())?;
        }
        self.store.save_film(&saved)?;
        Ok(saved)
    }
}

/// A file that is gone when this is.
struct Temporary(PathBuf);

impl Temporary {
    fn new(folder: &Path) -> Result<Temporary> {
        let folder = folder.join("temporary");
        std::fs::create_dir_all(&folder).map_err(|e| format!("Parrotfish could not make a folder: {e}"))?;
        Ok(Temporary(folder.join(format!("{}.pcm", std::process::id()))))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
