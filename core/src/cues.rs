//! Words with their times become subtitles.

use serde::{Deserialize, Serialize};

use crate::text::{columns, ends_clause, ends_sentence, is_spaceless, limit};
use crate::voice::Voice;

/// A piece of a word, as a model gives it. A new word begins with a space, in languages with spaces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub start: i64,
    pub end: i64,
    pub p: f32,
}

/// One subtitle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    pub start: i64,
    pub end: i64,
    pub text: String,
    /// Subtitles with the same number are one sentence, and are translated together.
    pub sentence: usize,
}

/// Between two subtitles, so that you see the change.
const GAP: i64 = 80;
const LONGEST: i64 = 6_500;
const SHORTEST: i64 = 850;

/// Whisper's favourite answers to silence. Believed only where there is a voice.
const DOUBTFUL: &[&str] =
    &["thank you", "thanks", "you", "bye", "bye-bye", "谢谢", "ありがとうございました", "gracias", "merci"];

/// What Whisper learned from subtitles on the internet, and says when it hears nothing.
const NOT_SAID: &[&str] = &[
    "amara.org",
    "subtitles by",
    "subtitled by",
    "thanks for watching",
    "thank you for watching",
    "sous-titr",
    "untertitel",
    "ご視聴ありがとう",
    "字幕",
    "请不吝点赞",
    "시청해",
    "субтитры",
    "legendas pel",
    "subtítulos",
];

pub fn from_words(words: &[Word], voice: &Voice) -> Vec<Cue> {
    let mut words = tidy(words, voice);
    drop_loops(&mut words);
    let sentences = merge(sentences(&words).into_iter().filter(|s| was_said(s, voice)).collect());
    let mut cues = Vec::new();
    for (sentence, words) in sentences.iter().enumerate() {
        for part in cut(words) {
            cues.push(Cue { start: part[0].start, end: part[part.len() - 1].end, text: say(part), sentence });
        }
    }
    settle(&mut cues);
    cues
}

fn say(words: &[Word]) -> String {
    words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string()
}

fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// Whole words, each beginning when it is heard.
pub fn tidy(pieces: &[Word], voice: &Voice) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    for piece in pieces.iter().filter(|p| !p.text.trim().is_empty()) {
        if let Some(last) = words.last_mut() {
            if !has_letters(&piece.text) {
                // Models give a comma a time of its own, which is really the silence after the word.
                last.text += piece.text.trim_start();
                continue;
            }
            let first = piece.text.chars().next().unwrap_or(' ');
            let attached = last.text.chars().next_back().is_some_and(|c| !is_spaceless(c));
            if !first.is_whitespace() && !is_spaceless(first) && attached {
                last.text += &piece.text;
                last.end = last.end.max(piece.end);
                last.p = last.p.min(piece.p);
                continue;
            }
        }
        words.push(piece.clone());
    }
    let mut before = 0;
    for word in &mut words {
        let longest = (300 + 60 * word.text.trim().chars().count() as i64).min(1_200);
        word.end = word.end.max(before);
        word.start = voice.began(word.start.max(before), word.end, longest);
        before = word.end;
    }
    words
}

/// A model that is lost says the same thing over and over. Twice or three times can be real.
fn drop_loops(words: &mut Vec<Word>) {
    let same = |a: &Word, b: &Word| a.text.trim().to_lowercase() == b.text.trim().to_lowercase();
    for size in 1..=12 {
        let enough = if size < 3 { 8 } else { 4 };
        let mut at = 0;
        while at + size * enough <= words.len() {
            let mut end = at + size;
            while end + size <= words.len() && (0..size).all(|i| same(&words[at + i], &words[end + i])) {
                end += size;
            }
            if end - at >= size * enough {
                words.drain(at + size..end);
            }
            at += 1;
        }
    }
}

fn sentences(words: &[Word]) -> Vec<Vec<Word>> {
    let mut all: Vec<Vec<Word>> = Vec::new();
    let mut now: Vec<Word> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        now.push(word.clone());
        let next = words.get(i + 1);
        let pause = next.map_or(i64::MAX, |n| n.start - word.end);
        let small = next.is_some_and(|n| n.text.trim().chars().next().is_some_and(char::is_lowercase));
        let title = matches!(word.text.trim(), "Mr." | "Mrs." | "Ms." | "Dr." | "St." | "Prof." | "vs.");
        if pause > 1_500 || (ends_sentence(&word.text) && !title && !(small && pause < 700)) {
            all.push(std::mem::take(&mut now));
        }
    }
    all
}

/// Nobody spoke, and the model isn't sure or says what it always says then.
fn was_said(sentence: &[Word], voice: &Voice) -> bool {
    let (start, end) = (sentence[0].start, sentence[sentence.len() - 1].end);
    if !sentence.iter().any(|w| has_letters(&w.text)) {
        return false;
    }
    // Going in circles, a model puts whole sentences in a fifth of a second. The fastest speakers say
    // about 25 letters in one.
    let width = columns(&say(sentence)) as i64;
    if width >= 20 && end - start < width * 12 {
        return false;
    }
    if voice.highest(start, end) >= 30 {
        return true;
    }
    let sure = sentence.iter().map(|w| w.p).sum::<f32>() / sentence.len() as f32;
    let text = say(sentence).to_lowercase();
    let bare = text.trim_matches(|c: char| !c.is_alphanumeric());
    sure >= 0.9 && !DOUBTFUL.contains(&bare) && !NOT_SAID.iter().any(|n| text.contains(n))
}

/// "Go! Go! Go!" in quick succession is one subtitle.
fn merge(sentences: Vec<Vec<Word>>) -> Vec<Vec<Word>> {
    let long = |s: &[Word]| s[s.len() - 1].end - s[0].start;
    let mut merged: Vec<Vec<Word>> = Vec::new();
    for sentence in sentences {
        if let Some(last) = merged.last_mut() {
            let together = say(last) + " " + &say(&sentence);
            let quick = long(last) < 1_300 && long(&sentence) < 1_300;
            if quick && sentence[0].start - last[last.len() - 1].end < 350 && columns(&together) <= limit(&together) {
                last.extend(sentence);
                continue;
            }
        }
        merged.push(sentence);
    }
    merged
}

/// Cuts a sentence where that costs least.
fn cut(words: &[Word]) -> Vec<&[Word]> {
    let limit = limit(&say(words));
    let cost = |from: usize, to: usize| -> f64 {
        let part = &words[from..to];
        let width = columns(&say(part));
        let long = part[part.len() - 1].end - part[0].start;
        if to - from > 1 && (width > limit * 2 || long > LONGEST) {
            return f64::INFINITY;
        }
        let mut cost = 10.0;
        cost += part.windows(2).filter(|w| w[1].start - w[0].end > 800).count() as f64 * 15.0;
        if from > 0 || to < words.len() {
            // A few words by themselves flash by.
            cost += (limit as f64 * 0.6 - width as f64).max(0.0) * 0.6;
        }
        if let Some(next) = words.get(to) {
            let last = &words[to - 1];
            cost -= if ends_clause(&last.text) || ends_sentence(&last.text) { 7.0 } else { 0.0 };
            cost -= ((next.start - last.end) as f64 / 100.0).clamp(0.0, 6.0);
        }
        cost
    };
    // The best way to reach each word, from the front.
    let mut best = vec![(0.0, 0)];
    for to in 1..=words.len() {
        let way = (0..to)
            .rev()
            .take(80)
            .map(|from| (best[from].0 + cost(from, to), from))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::INFINITY, to - 1));
        best.push(way);
    }
    let mut parts = Vec::new();
    let mut to = words.len();
    while to > 0 {
        let from = best[to].1;
        parts.push(&words[from..to]);
        to = from;
    }
    parts.reverse();
    parts
}

/// Leaves every subtitle on screen long enough to read, and none on top of the next.
fn settle(cues: &mut [Cue]) {
    for i in 0..cues.len() {
        let next = cues.get(i + 1).map_or(i64::MAX, |c| c.start);
        let before = if i > 0 { cues[i - 1].end + GAP } else { 0 };
        let cue = &mut cues[i];
        cue.start = (cue.start - 60).max(before).min(cue.end);
        // Most people read about 20 letters a second, or 9 Chinese characters.
        let reading = columns(&cue.text) as i64 * 1000 / if limit(&cue.text) < 42 { 18 } else { 20 };
        let wanted =
            (cue.end + 250).max(cue.start + SHORTEST).max(cue.start + reading.min(cue.end - cue.start + 1_500));
        cue.end = wanted.min(next - 60 - GAP).max(cue.start + 200);
    }
}

/// Marks what belongs together in subtitles that were there already.
pub fn find_sentences(cues: &mut [Cue]) {
    let mut sentence = 0;
    for i in 0..cues.len() {
        if i > 0 {
            let (before, now) = (&cues[i - 1], &cues[i]);
            let on = now.text.trim_start_matches(['.', '…', ' ', '-']).chars().next().is_some_and(char::is_lowercase);
            let joined =
                now.start - before.end < 1_000 && !ends_sentence(&before.text) || (before.text.ends_with("...") && on);
            // "...you have your robotics" is how some mark a new speaker or a new start.
            let anew =
                now.text.starts_with("..") && before.text.ends_with([';', ':', ',']) || now.text.starts_with('-');
            // Three are enough. Some files have no full stops at all.
            let many = i >= 3 && cues[i - 3].sentence == sentence;
            if !joined || anew || many {
                sentence += 1;
            }
        }
        cues[i].sentence = sentence;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everywhere(ms: i64) -> Voice {
        Voice { chances: vec![90; (ms as f64 / crate::voice::STEP) as usize], loud: Vec::new() }
    }

    /// Words that follow each other, `each` ms long.
    fn said(text: &str, start: i64, each: i64) -> Vec<Word> {
        text.split_inclusive(' ')
            .enumerate()
            .map(|(i, w)| Word {
                text: format!(" {}", w.trim()),
                start: start + i as i64 * each,
                end: start + (i as i64 + 1) * each,
                p: 0.95,
            })
            .collect()
    }

    #[test]
    fn a_sentence_is_a_subtitle() {
        let mut words = said("You're a jerk, Thom.", 1_000, 300);
        words.extend(said("Look, Celia, we have to follow our passions.", 3_500, 300));
        let cues = from_words(&words, &everywhere(20_000));
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].text, "You're a jerk, Thom.");
        assert!((900..=1_000).contains(&cues[0].start));
        assert!(cues[0].end >= 2_200 && cues[0].end < cues[1].start);
    }

    #[test]
    fn pieces_of_words_and_commas_are_joined() {
        let w = |text: &str, start, end| Word { text: text.into(), start, end, p: 0.9 };
        let words =
            [w(" Cel", 0, 200), w("ia", 200, 300), w(",", 300, 2_000), w(" run", 2_000, 2_300), w("!", 2_300, 5_000)];
        let cues = from_words(&words, &everywhere(6_000));
        assert_eq!(cues.last().unwrap().text.split(' ').next_back(), Some("run!"));
        assert!(cues.last().unwrap().end < 3_200, "the silence after a word isn't part of it");
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_comma() {
        let words = said(
            "I was going to tell you about the thing that happened yesterday, but then somebody came in and I had to stop talking about it.",
            0,
            260,
        );
        let cues = from_words(&words, &everywhere(20_000));
        assert!(cues.len() >= 2);
        assert!(cues.iter().any(|c| c.text.ends_with("yesterday,")), "{cues:#?}");
        assert!(cues.iter().all(|c| c.sentence == 0 && columns(&c.text) <= 84 && c.end - c.start <= LONGEST + 1_500));
        assert_eq!(cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" "), say(&words));
    }

    #[test]
    fn subtitles_never_overlap() {
        let words = said(&"This is said without any pause at all. ".repeat(12), 0, 120);
        let cues = from_words(&words, &everywhere(60_000));
        for pair in cues.windows(2) {
            assert!(pair[0].end <= pair[1].start, "{pair:?}");
            assert!(pair[0].start < pair[0].end);
        }
    }

    #[test]
    fn what_nobody_said_is_left_out() {
        let quiet = Voice { chances: vec![0; 1_000], loud: Vec::new() };
        let mut thanks = said("Thank you.", 5_000, 300);
        thanks.iter_mut().for_each(|w| w.p = 0.95);
        assert!(from_words(&thanks, &quiet).is_empty());
        assert_eq!(from_words(&thanks, &everywhere(20_000)).len(), 1);
        assert!(from_words(&said("Subtitles by the Amara.org community", 5_000, 300), &quiet).is_empty());
        // Music can hide a voice from the speech finder. A model that is sure is believed.
        assert_eq!(from_words(&said("You love her.", 5_000, 300), &quiet).len(), 1);
    }

    #[test]
    fn a_model_that_is_stuck_is_heard_once() {
        let words = said(&"I don't know what to do ".repeat(20), 0, 200);
        let text: Vec<_> = from_words(&words, &everywhere(60_000)).into_iter().map(|c| c.text).collect();
        assert_eq!(text.join(" "), "I don't know what to do");
        let words = said("Go! Go! Go!", 0, 300);
        assert_eq!(from_words(&words, &everywhere(3_000))[0].text, "Go! Go! Go!");
    }

    #[test]
    fn japanese_has_no_spaces() {
        let w = |text: &str, i: i64| Word { text: text.into(), start: i * 200, end: i * 200 + 200, p: 0.9 };
        let words: Vec<_> =
            ["俺", "は", "ビビ", "って", "ない", "。", "行け", "！"].iter().zip(0..).map(|(t, i)| w(t, i)).collect();
        let cues = from_words(&words, &everywhere(4_000));
        assert_eq!(
            cues.iter().map(|c| c.text.as_str()).collect::<String>().replace(' ', ""),
            "俺はビビってない。行け！"
        );
    }

    #[test]
    fn nobody_speaks_that_fast() {
        let words = said("I don't know if I'm going to walk this far.", 5_000, 20);
        assert!(from_words(&words, &everywhere(10_000)).is_empty());
        let words = said("I don't know if I'm going to walk this far.", 5_000, 150);
        assert_eq!(from_words(&words, &everywhere(10_000)).len(), 1);
    }

    #[test]
    fn finds_sentences_in_finished_subtitles() {
        let cue = |start: i64, text: &str| Cue { start, end: start + 1_500, text: text.into(), sentence: 0 };
        let mut cues = [
            cue(0, "Look Celia, we have to"),
            cue(1_600, "follow our passions."),
            cue(3_200, "I'm being chased..."),
            cue(4_800, "...by these claws."),
            cue(6_400, "Whatever."),
        ];
        find_sentences(&mut cues);
        assert_eq!(cues.map(|c| c.sentence), [0, 0, 1, 1, 2]);
    }
}
