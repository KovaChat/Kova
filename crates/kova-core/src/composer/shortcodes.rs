use std::ops::Range;

use crate::unicode_shortcode;

const MIN_QUERY: usize = 2;
const LINE_ENDINGS: [char; 2] = [' ', '\n'];

pub fn shortcode_query(text: &str, cursor: usize) -> Option<(Range<usize>, &str)> {
    let before = text.get(..cursor)?;
    let start = before.rfind(':')?;
    let query = &before[start + 1..];
    let valid = query.len() >= MIN_QUERY && query.bytes().all(is_shortcode_byte);
    (valid && opens_at(before, start)).then_some((start..cursor, query))
}

pub fn finished_shortcode(
    text: &str,
    cursor: usize,
    tone: u8,
) -> Option<(Range<usize>, &'static str)> {
    let before = text.get(..cursor)?;
    let closed = before.strip_suffix(LINE_ENDINGS)?;
    let body = closed.strip_suffix(':')?;
    let start = body.rfind(':')?;
    let code = &body[start + 1..];
    if code.is_empty() || !code.bytes().all(is_shortcode_byte) || !opens_at(body, start) {
        return None;
    }
    unicode_shortcode(code, tone).map(|emoji| (start..closed.len(), emoji))
}

fn opens_at(text: &str, colon: usize) -> bool {
    text[..colon]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace)
}

fn is_shortcode_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'+' | b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_start_after_whitespace_and_need_two_characters() {
        assert_eq!(shortcode_query("hi :so", 6), Some((3..6, "so")));
        assert_eq!(shortcode_query(":+1", 3), Some((0..3, "+1")));
        assert_eq!(shortcode_query("hi :s", 5), None);
        assert_eq!(shortcode_query("10:30", 5), None);
        assert_eq!(shortcode_query("hi :so b", 8), None);
        assert_eq!(shortcode_query("hi :sob", 4), None);
    }

    #[test]
    fn finished_shortcodes_convert_after_a_space() {
        assert_eq!(
            finished_shortcode("so sad :sob: ", 13, 0),
            Some((7..12, "\u{1f62d}"))
        );
        assert_eq!(
            finished_shortcode(":+1:\n", 5, 1),
            Some((0..4, "\u{1f44d}\u{1f3fb}"))
        );
        assert_eq!(finished_shortcode("so sad :sob:", 12, 0), None);
        assert_eq!(finished_shortcode("a:sob: ", 7, 0), None);
        assert_eq!(finished_shortcode(":nope_nope: ", 12, 0), None);
    }
}
