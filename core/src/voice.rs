//! How likely it is, at every moment of a film, that somebody speaks.
//!
//! In a film there is music and noise under half of the lines, and the speech finder misses those.
//! So this never decides what is listened to. It says where to cut, when a word really began, and
//! whether a line that was heard can be true.

/// One value for every 32 ms.
pub const STEP: f64 = 32.0;

/// Above this, somebody speaks.
const SPEAKS: u8 = 30;

#[derive(Debug, Default, Clone)]
pub struct Voice {
    /// In percent.
    pub chances: Vec<u8>,
    /// In decibels, where 100 is as loud as it gets.
    pub loud: Vec<u8>,
}

impl Voice {
    fn index(&self, ms: i64) -> usize {
        ((ms.max(0) as f64 / STEP) as usize).min(self.chances.len())
    }

    pub fn length(&self) -> i64 {
        (self.chances.len() as f64 * STEP) as i64
    }

    /// The highest chance between two moments, with a little around it.
    pub fn highest(&self, start: i64, end: i64) -> u8 {
        let (from, to) = (self.index(start - 100), self.index(end + 100));
        self.chances[from.min(to)..to].iter().copied().max().unwrap_or(0)
    }

    /// How much somebody speaks between two moments, in ms.
    pub fn spoken(&self, start: i64, end: i64) -> i64 {
        let (from, to) = (self.index(start), self.index(end));
        let steps = self.chances[from.min(to)..to].iter().filter(|&&c| c >= SPEAKS).count();
        (steps as f64 * STEP) as i64
    }

    /// Pieces of 15 to 28 seconds, cut where it is quietest. A model hears 30 seconds at once.
    pub fn pieces(&self) -> Vec<(i64, i64)> {
        const SHORTEST: i64 = 15_000;
        const LONGEST: i64 = 28_000;
        const QUIET: usize = 12; // 0.4 seconds
        // Where the speech finder is deaf, a voice is still louder than the pause before it. So 25
        // decibels count as much as being sure that somebody speaks.
        let noise = |i: usize| {
            let part = i..i + QUIET;
            let voice = self.chances[part.clone()].iter().copied().max().unwrap_or(0) as i32;
            let loud = self.loud.get(part).map_or(0, |l| l.iter().map(|&l| l as i32).sum::<i32>() / QUIET as i32);
            voice + loud * 4
        };
        let mut pieces = Vec::new();
        let mut start = 0;
        while self.length() - start > LONGEST {
            let (from, to) = (self.index(start + SHORTEST), self.index(start + LONGEST));
            // The last of the quietest places, so that pieces are long.
            let middle =
                (from..to - QUIET).min_by_key(|&i| (noise(i), std::cmp::Reverse(i))).map_or(to, |i| i + QUIET / 2);
            let cut = (middle as f64 * STEP) as i64;
            pieces.push((start, cut));
            start = cut;
        }
        if self.length() - start > 300 {
            pieces.push((start, self.length()));
        }
        pieces
    }

    /// Where somebody certainly speaks between two moments, and none of these words were said.
    pub fn unheard(&self, piece: (i64, i64), words: &[(i64, i64)]) -> Vec<(i64, i64)> {
        const CERTAIN: u8 = 60;
        let mut runs: Vec<(i64, i64)> = Vec::new();
        let first = self.index(piece.0);
        for (i, &chance) in self.chances[first..self.index(piece.1)].iter().enumerate() {
            let start = ((first + i) as f64 * STEP) as i64;
            let end = start + STEP as i64;
            let told = words.iter().any(|&(a, b)| a - 300 < end && start < b + 300);
            if chance < CERTAIN || told {
                continue;
            }
            match runs.last_mut() {
                Some(last) if start - last.1 < 500 => last.1 = end,
                _ => runs.push((start, end)),
            }
        }
        runs.retain(|&(a, b)| self.spoken(a, b) >= 350);
        // What is said shortly after each other is heard better together.
        let mut together: Vec<(i64, i64)> = Vec::new();
        for run in runs {
            match together.last_mut() {
                Some(last) if run.0 - last.1 < 2_000 && run.1 - last.0 < 12_000 => last.1 = run.1,
                _ => together.push(run),
            }
        }
        together
    }

    /// When a word that ended at `end` began. A model says "somewhere since the last word", which
    /// after a silence can be ten seconds too early.
    pub fn began(&self, start: i64, end: i64, longest: i64) -> i64 {
        if end - start <= longest {
            return start;
        }
        let first = self.index(start);
        let mut at = self.index(end);
        // The end is not exact either.
        let near = at.saturating_sub(8).max(first);
        while at > near && self.chances.get(at).is_none_or(|&c| c < SPEAKS) {
            at -= 1;
        }
        if self.chances.get(at).is_none_or(|&c| c < SPEAKS) {
            return end - longest;
        }
        let mut quiet = 0;
        let mut begin = at;
        while at > first && quiet < 5 {
            at -= 1;
            if self.chances[at] >= SPEAKS {
                begin = at;
                quiet = 0;
            } else {
                quiet += 1;
            }
        }
        ((begin as f64 * STEP) as i64).clamp(start, end).max(end - longest * 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of each: `.` is quiet and `#` is speech.
    fn voice(seconds: &str) -> Voice {
        let chances = (0..(seconds.len() as f64 * 1000.0 / STEP) as usize)
            .map(|i| if seconds.as_bytes()[((i as f64 * STEP) / 1000.0) as usize] == b'#' { 95 } else { 1 });
        Voice { chances: chances.collect(), loud: Vec::new() }
    }

    #[test]
    fn cuts_in_the_quiet_and_leaves_nothing_out() {
        let voice = voice(&format!("{}..{}...{}", "#".repeat(20), "#".repeat(22), "#".repeat(30)));
        let pieces = voice.pieces();
        assert_eq!(pieces[0].0, 0);
        assert_eq!(pieces.last().unwrap().1, voice.length());
        for pair in pieces.windows(2) {
            assert_eq!(pair[0].1, pair[1].0);
        }
        assert!((20_000..22_000).contains(&pieces[0].1), "{pieces:?}");
        assert!((44_000..47_000).contains(&pieces[1].1), "{pieces:?}");
        assert!(pieces.iter().all(|(a, b)| b - a <= 28_000));
    }

    #[test]
    fn cuts_in_a_pause_where_the_speech_finder_is_deaf() {
        let mut voice = voice(&".".repeat(40));
        voice.loud = vec![70; voice.chances.len()];
        voice.loud[600..620].fill(45); // from 19.2 to 19.8 seconds
        assert!((19_300..19_800).contains(&voice.pieces()[0].1), "{:?}", voice.pieces());
    }

    #[test]
    fn knows_where_words_are_missing() {
        let voice = voice("..##....##....#.");
        assert!(voice.unheard((0, 16_000), &[(2_000, 4_000), (8_100, 9_900), (14_000, 15_000)]).is_empty());
        let missing = voice.unheard((0, 16_000), &[(2_000, 4_000)]);
        assert_eq!(missing.len(), 2, "{missing:?}");
        assert!((7_900..8_100).contains(&missing[0].0) && (9_900..10_100).contains(&missing[0].1), "{missing:?}");
        // Close together, they are listened to together.
        assert_eq!(voice.unheard((0, 16_000), &[(8_000, 10_000), (14_000, 15_000)]).len(), 1);
    }

    #[test]
    fn a_short_film_is_one_piece_and_an_empty_one_is_none() {
        assert_eq!(voice("..##..").pieces().len(), 1);
        assert!(Voice::default().pieces().is_empty());
    }

    #[test]
    fn a_word_after_a_silence_begins_when_the_voice_does() {
        let voice = voice("#.....##");
        let began = voice.began(1_000, 6_500, 800);
        assert!((5_900..=6_100).contains(&began), "{began}");
        assert_eq!(voice.began(6_100, 6_500, 800), 6_100);
    }

    #[test]
    fn without_a_voice_a_word_is_as_long_as_a_word() {
        assert_eq!(voice("........").began(0, 6_000, 800), 5_200);
    }
}
