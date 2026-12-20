use std::{borrow::Cow, ops::RangeInclusive, sync::Arc};

use matrix_sdk::{Room, room::RoomMember};

const LONGEST_LINE: usize = 1024;
const ELLIPSIS: char = '\u{2026}';
const BIDI_OVERRIDES: [char; 9] = [
    '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}',
    '\u{2069}',
];

const MOST_MARKS: usize = 3;
const STACKING_MARKS: [RangeInclusive<char>; 8] = [
    '\u{300}'..='\u{36f}',
    '\u{483}'..='\u{489}',
    '\u{e31}'..='\u{e3a}',
    '\u{e47}'..='\u{e4e}',
    '\u{1ab0}'..='\u{1aff}',
    '\u{1dc0}'..='\u{1dff}',
    '\u{20d0}'..='\u{20ff}',
    '\u{fe20}'..='\u{fe2f}',
];
const BLANK_LETTERS: [char; 9] = [
    '\u{ad}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{2800}', '\u{3164}', '\u{feff}',
    '\u{fe0f}',
];
pub(crate) const UNNAMED_ROOM: &str = "Unnamed room";
pub(crate) const UNNAMED_SPACE: &str = "Unnamed space";

pub(crate) fn without_towers(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return text.into();
    }
    let mut marks = 0;
    let fits = |letter: &char| {
        marks = if STACKING_MARKS.iter().any(|range| range.contains(letter)) {
            marks + 1
        } else {
            0
        };
        marks <= MOST_MARKS
    };
    let kept: String = text.chars().filter(fits).collect();
    if kept.len() == text.len() {
        text.into()
    } else {
        kept.into()
    }
}

pub fn one_line(text: &str) -> String {
    let text = without_towers(text);
    let mut line = String::with_capacity(text.len().min(LONGEST_LINE));
    for word in text.split(|letter: char| letter.is_whitespace() || letter.is_control()) {
        let mut letters = word
            .chars()
            .filter(|letter| !BIDI_OVERRIDES.contains(letter))
            .peekable();
        if letters.peek().is_some() && !line.is_empty() {
            line.push(' ');
        }
        line.extend(letters);
        if line.len() > LONGEST_LINE {
            shorten(&mut line);
            break;
        }
    }
    line
}

fn shorten(line: &mut String) {
    let end = (0..=LONGEST_LINE)
        .rev()
        .find(|end| line.is_char_boundary(*end))
        .unwrap_or_default();
    line.truncate(end);
    line.push(ELLIPSIS);
}

pub(crate) fn line(text: &str) -> Option<Arc<str>> {
    Some(one_line(text))
        .filter(|line| line.chars().any(|letter| !BLANK_LETTERS.contains(&letter)))
        .map(Arc::from)
}

pub(crate) fn name_or(name: &str, fallback: &str) -> Arc<str> {
    line(name).unwrap_or_else(|| one_line(fallback).into())
}

pub(crate) fn member_name(member: &RoomMember) -> Arc<str> {
    name_or(member.name(), member.user_id().as_str())
}

pub(crate) fn room_name(room: &Room) -> Arc<str> {
    let name = room.cached_display_name().map(|name| name.to_string());
    name_or(&name.unwrap_or_default(), UNNAMED_ROOM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_controls_and_direction_overrides_become_one_plain_line() {
        assert_eq!(
            one_line("  About Pumpkin\r\n\r\nChannel ID: 12\u{2028}Guild\tID: 34\u{7}\n"),
            "About Pumpkin Channel ID: 12 Guild ID: 34"
        );
        assert_eq!(one_line("photo\u{202e}gpj.exe"), "photogpj.exe");
        assert_eq!(one_line("a \u{202e} b"), "a b");
        assert_eq!(
            one_line("👩\u{200d}⚕\u{fe0f} on call"),
            "👩\u{200d}⚕\u{fe0f} on call"
        );
        assert_eq!(one_line("\n \u{202e}\n"), "");
    }

    #[test]
    fn endless_text_is_cut_between_letters() {
        let line = one_line(&"\u{e9}".repeat(LONGEST_LINE));
        assert_eq!(line.chars().count(), LONGEST_LINE / 2 + 1);
        assert!(line.ends_with(ELLIPSIS));
    }

    #[test]
    fn blank_names_fall_back() {
        assert_eq!(&*name_or(" \n\t", "@bob:x.org"), "@bob:x.org");
        assert_eq!(&*name_or("Bob\nB", "@bob:x.org"), "Bob B");
        assert_eq!(&*name_or("\u{200b}\u{3164}", "@bob:x.org"), "@bob:x.org");
    }

    #[test]
    fn towers_of_marks_are_cut_and_real_accents_stay() {
        let tower = format!("Z{}algo", "\u{300}".repeat(40));
        assert_eq!(
            without_towers(&tower),
            format!("Z{}algo", "\u{300}".repeat(3))
        );
        for real in ["e\u{301}\u{323}", "\u{0e17}\u{0e35}\u{0e48}", "plain"] {
            assert!(matches!(without_towers(real), Cow::Borrowed(_)));
        }
    }
}
