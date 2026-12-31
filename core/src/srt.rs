//! Subtitle files.

use crate::cues::Cue;
use crate::text::{columns, wrap};

fn time(ms: i64) -> String {
    let ms = ms.max(0);
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1_000 % 60, ms % 1_000)
}

/// A file as every player reads it.
pub fn write(cues: &[Cue]) -> String {
    let mut out = String::new();
    let mut number = 0;
    let mut add = |start: i64, end: i64, lines: &[String]| {
        number += 1;
        out += &format!("{number}\r\n{} --> {}\r\n{}\r\n\r\n", time(start), time(end), lines.join("\r\n"));
    };
    for (i, cue) in cues.iter().enumerate() {
        if cue.text.trim().is_empty() {
            continue;
        }
        // A translation can need fewer subtitles than the original. Then this one stays longer.
        let mut end = cue.end;
        for next in cues[i + 1..].iter().take_while(|n| n.sentence == cue.sentence && n.text.trim().is_empty()) {
            end = next.end;
        }
        let lines = wrap(&cue.text);
        // Three lines or more are shown two at a time, each for its part of the time.
        let whole: usize = lines.iter().map(|l| columns(l)).sum::<usize>().max(1);
        let (mut told, mut start) = (0, cue.start);
        for pair in lines.chunks(2) {
            told += pair.iter().map(|l| columns(l)).sum::<usize>();
            let until = cue.start + (end - cue.start) * told as i64 / whole as i64;
            add(start, until, pair);
            start = until;
        }
    }
    out
}

/// Reads what ffmpeg makes of any subtitles, and forgives what people do to files.
pub fn read(text: &str) -> Vec<Cue> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let mut cues: Vec<Cue> = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((start, end)) = line.split_once("-->") else { continue };
        let (Some(start), Some(end)) = (moment(start), moment(end)) else { continue };
        let mut said = Vec::new();
        while let Some(line) = lines.next_if(|l| !l.trim().is_empty() && !l.contains("-->")) {
            said.push(line);
        }
        // Without an empty line between them, the number of the next one is at the end.
        if lines.peek().is_some_and(|l| l.contains("-->"))
            && said.last().is_some_and(|l| l.trim().parse::<u32>().is_ok())
        {
            said.pop();
        }
        let text = plain(&said.join(" "));
        if !text.is_empty() && end > start {
            cues.push(Cue { start, end, text, sentence: 0 });
        }
    }
    cues.sort_by_key(|c| c.start);
    cues
}

fn moment(text: &str) -> Option<i64> {
    let text = text.split_whitespace().next()?.trim_end_matches(['.', ',']).replace(',', ".");
    let mut seconds = 0.0;
    for part in text.split(':') {
        seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
    }
    Some((seconds * 1000.0).round() as i64)
}

/// Without `<i>` and `{\an8}`, which a translator would trip over.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(['<', '{']) {
        let close = if rest[i..].starts_with('<') { '>' } else { '}' };
        out += &rest[..i];
        let tag = rest[i..].find(close).filter(|&end| {
            let inside = &rest[i + 1..i + end];
            close == '}' && inside.starts_with('\\')
                || close == '>' && inside.trim_start_matches('/').starts_with(['i', 'b', 'u', 's', 'f', 'c', 'v'])
        });
        match tag {
            Some(end) => rest = &rest[i + end + 1..],
            None => {
                out += &rest[i..i + 1];
                rest = &rest[i + 1..];
            }
        }
    }
    out += rest;
    out.replace("\\N", " ").replace("\\n", " ").replace("\\h", " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: i64, end: i64, text: &str) -> Cue {
        Cue { start, end, text: text.into(), sentence: 0 }
    }

    #[test]
    fn writes_what_it_can_read() {
        let cues = [
            cue(1_000, 2_500, "Go!"),
            cue(3_723_004, 3_725_000, "Why don't you just admit that you're freaked out by my hand?"),
        ];
        let file = write(&cues);
        assert!(file.starts_with("1\r\n00:00:01,000 --> 00:00:02,500\r\nGo!\r\n\r\n2\r\n01:02:03,004 --> "), "{file}");
        assert_eq!(read(&file), cues);
    }

    #[test]
    fn a_text_for_four_lines_is_shown_in_turns() {
        let cues = [cue(0, 6_000, &"these are words ".repeat(9))];
        let back = read(&write(&cues));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].end, back[1].start);
        assert_eq!(back[1].end, 6_000);
        assert_eq!(format!("{} {}", back[0].text, back[1].text), cues[0].text.trim());
    }

    #[test]
    fn an_empty_part_gives_its_time_to_the_one_before() {
        let back = read(&write(&[cue(0, 1_000, "Nein!"), cue(1_100, 3_000, "")]));
        assert_eq!(back, [cue(0, 3_000, "Nein!")]);
    }

    #[test]
    fn forgives_what_people_do_to_files() {
        // The first is from the Indonesian subtitles of Tears of Steel.
        let file = "\u{feff}1\n00:00:45,000. --> 00:00:46.5\n{\\an8}<i>Dasar</i> <font color=\"red\">brengsek</font>\n2\n00:00:47,000 --> 00:00:48,000\nI <3 you\n\n\n3\nnonsense --> 5\nx\n";
        assert_eq!(read(file), [cue(45_000, 46_500, "Dasar brengsek"), cue(47_000, 48_000, "I <3 you")]);
    }
}
