use std::{borrow::Cow, ops::Range};

use unicode_segmentation::UnicodeSegmentation;

pub(super) const MASK: &str = "\u{2022}";

pub(super) fn previous_grapheme(text: &str, offset: usize) -> usize {
    text[..offset]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(index, _)| index)
}

pub(super) fn next_grapheme(text: &str, offset: usize) -> usize {
    text[offset..]
        .graphemes(true)
        .next()
        .map_or(offset, |grapheme| offset + grapheme.len())
}

pub(super) fn previous_word_start(text: &str, offset: usize) -> usize {
    text[..offset]
        .split_word_bound_indices()
        .rev()
        .find(|(_, segment)| is_word(segment))
        .map_or(0, |(index, _)| index)
}

pub(super) fn next_word_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .split_word_bound_indices()
        .find(|(_, segment)| is_word(segment))
        .map_or(text.len(), |(index, segment)| {
            offset + index + segment.len()
        })
}

pub fn word_at(text: &str, offset: usize) -> Range<usize> {
    text.split_word_bound_indices()
        .map(|(start, segment)| start..start + segment.len())
        .find(|word| offset < word.end)
        .unwrap_or(text.len()..text.len())
}

fn is_word(segment: &str) -> bool {
    !segment.trim().is_empty()
}

pub(super) fn normalize_newlines(text: &str, multi_line: bool) -> Cow<'_, str> {
    if !text.contains(['\r', '\n']) {
        return Cow::Borrowed(text);
    }
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    Cow::Owned(if multi_line {
        unified
    } else {
        unified.replace('\n', " ")
    })
}

pub(super) fn masked_offset(content: &str, offset: usize) -> usize {
    content[..offset].chars().count() * MASK.len()
}

pub(super) fn unmasked_offset(content: &str, display_offset: usize) -> usize {
    content
        .char_indices()
        .nth(display_offset / MASK.len())
        .map_or(content.len(), |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grapheme_steps_keep_clusters_together() {
        let text = "ae\u{301}b";
        assert_eq!(next_grapheme(text, 1), 4);
        assert_eq!(previous_grapheme(text, 4), 1);
        assert_eq!(previous_grapheme(text, 0), 0);
        assert_eq!(next_grapheme(text, text.len()), text.len());
    }

    #[test]
    fn word_steps_skip_whitespace_and_newlines() {
        let text = "hello  big\n world";
        assert_eq!(previous_word_start(text, text.len()), 12);
        assert_eq!(previous_word_start(text, 12), 7);
        assert_eq!(previous_word_start(text, 9), 7);
        assert_eq!(previous_word_start(text, 7), 0);
        assert_eq!(next_word_end(text, 0), 5);
        assert_eq!(next_word_end(text, 5), 10);
        assert_eq!(next_word_end(text, 10), text.len());
        assert_eq!(next_word_end("end  ", 3), 5);
    }

    #[test]
    fn newlines_are_kept_only_in_multi_line_mode() {
        assert_eq!(normalize_newlines("a\r\nb\rc", true), "a\nb\nc");
        assert_eq!(normalize_newlines("a\r\nb\nc", false), "a b c");
        assert!(matches!(
            normalize_newlines("plain", false),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn masked_offsets_map_between_content_and_bullets() {
        let content = "a\u{e9}!";
        assert_eq!(masked_offset(content, 3), 2 * MASK.len());
        assert_eq!(unmasked_offset(content, 2 * MASK.len()), 3);
        assert_eq!(unmasked_offset(content, 3 * MASK.len()), content.len());
    }
}
