//! Where a line of any language may be broken, and how wide it is.

use icu_segmenter::options::{LineBreakOptions, WordBreakInvariantOptions};
use icu_segmenter::{LineSegmenter, WordSegmenter};
use unicode_width::UnicodeWidthStr;

/// How wide a text is, where a Latin letter is 1 and a Chinese one 2.
pub fn columns(text: &str) -> usize {
    text.width()
}

/// Chinese, Japanese, Thai and a few more put no spaces between words.
pub fn is_spaceless(c: char) -> bool {
    matches!(c as u32,
        0x0E00..=0x0EFF | 0x0F00..=0x109F | 0x1780..=0x17FF | 0x3000..=0x30FF | 0x31F0..=0x31FF
        | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF9F | 0x20000..=0x3FFFF)
}

/// The width of one line. What's read letter by letter gets fewer of them.
pub fn limit(text: &str) -> usize {
    let wide = text.chars().filter(|&c| UnicodeWidthStr::width(c.to_string().as_str()) == 2).count();
    if wide * 3 > text.chars().count() { 32 } else { 42 }
}

/// Whether a sentence ends here. Quotes and brackets may follow the full stop.
pub fn ends_sentence(text: &str) -> bool {
    let text = text.trim_end().trim_end_matches(['"', '\'', '”', '’', '»', ')', ']', '」', '』', '）']);
    text.ends_with(['.', '?', '!', '…', '。', '！', '？', '؟', '۔', '।', '։', '။', '።'])
}

/// Whether there's a small pause here.
pub fn ends_clause(text: &str) -> bool {
    text.trim_end().ends_with([',', ';', ':', '—', '–', '、', '，', '；', '：', '،', '؛'])
}

/// The places where a text may be broken, in bytes from its beginning. Not its two ends.
fn breaks(text: &str) -> Vec<usize> {
    let lines = LineSegmenter::new_auto(LineBreakOptions::default());
    let mut places: Vec<usize> = lines.segment_str(text).filter(|&i| i > 0 && i < text.len()).collect();
    if text.chars().any(is_spaceless) {
        // Chinese and Japanese may be broken between any two characters, which is hard to read.
        let words = WordSegmenter::new_auto(WordBreakInvariantOptions::default());
        let words: Vec<usize> = words.segment_str(text).collect();
        places.retain(|i| words.binary_search(i).is_ok());
    }
    places
}

/// How good a place is to break after, in columns that it may be off for it.
fn worth(before: &str) -> f64 {
    if ends_sentence(before) {
        22.0
    } else if ends_clause(before) {
        16.0
    } else {
        0.0
    }
}

/// Divides a translation over subtitles that are on screen one after the other, by how much the
/// original says in each. Gives as many texts as there are `shares`, and the last ones are empty
/// when the text is too short for all.
pub fn divide(text: &str, shares: &[usize]) -> Vec<String> {
    let text = text.trim();
    let whole = columns(text) as f64;
    let sum = shares.iter().sum::<usize>().max(1) as f64;
    let places = breaks(text);
    let mut parts = Vec::with_capacity(shares.len());
    let (mut from, mut next, mut told) = (0, 0, 0);
    for (i, share) in shares.iter().enumerate() {
        let left = shares.len() - i - 1;
        told += share;
        if left == 0 || next >= places.len() {
            parts.push(text[from..].trim().to_string());
            from = text.len();
            next = places.len();
            continue;
        }
        let wanted = whole * told as f64 / sum;
        // Every later subtitle needs a place too, as long as there are enough.
        let last = places.len().saturating_sub(left).max(next);
        let best = (next..=last.min(places.len() - 1))
            .min_by(|&a, &b| {
                let off =
                    |i: usize| (columns(&text[..places[i]]) as f64 - wanted).abs() - worth(&text[from..places[i]]);
                off(a).total_cmp(&off(b))
            })
            .unwrap_or(next);
        parts.push(text[from..places[best]].trim().to_string());
        from = places[best];
        next = best + 1;
    }
    parts
}

/// Breaks a subtitle into lines. Two of about the same length look best. More than two only come
/// back when it doesn't fit.
pub fn wrap(text: &str) -> Vec<String> {
    let text = one_line(text);
    let limit = limit(&text);
    if columns(&text) <= limit {
        return vec![text];
    }
    let places = breaks(&text);
    let two = places.iter().map(|&i| (text[..i].trim_end(), text[i..].trim_start())).filter(|(a, b)| {
        // A little too long is better than a third line.
        columns(a) <= limit + 3 && columns(b) <= limit + 3
    });
    let best = two.min_by(|a, b| {
        let cost = |(a, b): &(&str, &str)| {
            let (first, second) = (columns(a) as f64, columns(b) as f64);
            // Slightly rather a long second line, which covers less of the picture.
            (first - second).abs() + if first > second { 2.0 } else { 0.0 } - worth(a)
        };
        cost(a).total_cmp(&cost(b))
    });
    if let Some((a, b)) = best {
        return vec![a.to_string(), b.to_string()];
    }
    let mut lines = Vec::new();
    let mut from = 0;
    let mut fits = None;
    for &i in places.iter().chain([&text.len()]) {
        if columns(text[from..i].trim()) > limit {
            let end = fits.unwrap_or(i);
            lines.push(text[from..end].trim().to_string());
            from = end;
        }
        fits = (i > from).then_some(i);
    }
    if from < text.len() {
        lines.push(text[from..].trim().to_string());
    }
    lines.retain(|l| !l.is_empty());
    lines
}

/// Without line breaks and doubled spaces. A space that holds two words together stays what it is.
pub fn one_line(text: &str) -> String {
    text.split([' ', '\t', '\r', '\n']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_never_alone_on_a_line() {
        for width in 0..12 {
            let text = format!("{} se passe dans la mémoire en cours\u{a0}!", "e".repeat(width));
            assert!(wrap(&text).iter().all(|l| l.trim() != "!"), "{:?}", wrap(&text));
        }
    }

    #[test]
    fn short_lines_stay_whole() {
        assert_eq!(wrap("You're a jerk,  Thom."), ["You're a jerk, Thom."]);
    }

    #[test]
    fn long_lines_become_two_of_about_the_same_length() {
        let lines = wrap("Why don't you just admit that you're freaked out by my robot hand?");
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| columns(l) <= 45));
        assert!(columns(&lines[0]).abs_diff(columns(&lines[1])) < 14, "{lines:?}");
    }

    #[test]
    fn breaks_after_a_comma_when_it_can() {
        assert_eq!(
            wrap("You have your robotics, and I just want to be awesome in space.")[0],
            "You have your robotics,"
        );
    }

    #[test]
    fn a_text_for_three_lines_loses_nothing() {
        let text = "one two three four five six seven eight nine ten ".repeat(4);
        let lines = wrap(&text);
        assert!(lines.len() > 2);
        assert_eq!(lines.join(" "), text.trim());
        assert!(lines.iter().all(|l| columns(l) <= 42), "{lines:?}");
    }

    #[test]
    fn japanese_is_broken_between_words() {
        let text = "俺のロボットの手にビビってるって、素直に認めたらどうだ？";
        let lines = wrap(text);
        assert_eq!(lines.concat(), text);
        assert_eq!(lines[0], "俺のロボットの手にビビってるって、");
    }

    #[test]
    fn thai_and_arabic_can_be_broken_too() {
        for text in [
            "ทำไมคุณไม่ยอมรับไปเลยว่าคุณกลัวมือหุ่นยนต์ของฉันจนตัวสั่นอยู่ตอนนี้และไม่กล้ามองมัน",
            "لماذا لا تعترف فقط بأنك خائف من يدي الآلية وأنك لا تستطيع النوم بسبب الكوابيس",
        ] {
            assert_eq!(wrap(text).len(), 2, "{:?}", wrap(text));
        }
    }

    #[test]
    fn a_translation_is_divided_like_the_original() {
        let parts = divide("Ich habe Albträume, in denen ich von riesigen Roboterklauen verfolgt werde.", &[20, 50]);
        assert_eq!(parts, ["Ich habe Albträume,", "in denen ich von riesigen Roboterklauen verfolgt werde."]);
    }

    #[test]
    fn dividing_never_loses_or_repeats_a_word() {
        let text = "a bb ccc dddd eeeee ffffff ggggggg hhhhhhhh";
        for shares in [vec![1], vec![1, 1], vec![9, 1, 1], vec![1, 1, 30], vec![5; 8], vec![5; 12]] {
            let parts = divide(text, &shares);
            assert_eq!(parts.len(), shares.len());
            assert_eq!(
                parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" "),
                text,
                "{shares:?}"
            );
        }
    }

    #[test]
    fn knows_the_end_of_a_sentence_in_other_scripts() {
        for text in ["Go!", "He said \"go.\"", "行け！", "「行け。」", "هل أنت مستعد؟", "क्या तुम तैयार हो।"]
        {
            assert!(ends_sentence(text), "{text}");
        }
        assert!(!ends_sentence("because,"));
    }
}
