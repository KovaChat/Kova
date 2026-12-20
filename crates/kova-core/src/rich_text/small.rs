use std::{borrow::Cow, ops::Range};

use matrix_sdk::ruma::serde::Raw;
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde::Deserialize;

const SMALL_MARK: &str = "-# ";
const SANITIZED_OPEN: &str = "<sub>";
const SMALL_OPEN: &str = "<sub data-md=\"-#\">";
const SMALL_CLOSE: &str = "</sub>";
pub(super) const SMALL_ATTRIBUTE: (&str, &str) = ("data-md", "-#");

#[derive(Deserialize)]
struct Sent {
    content: SentContent,
}

#[derive(Deserialize)]
struct SentContent {
    #[serde(rename = "m.new_content")]
    new_content: Option<SentBody>,
    #[serde(flatten)]
    body: SentBody,
}

#[derive(Deserialize)]
struct SentBody {
    body: String,
    formatted_body: Option<String>,
}

/// The Matrix SDK removes the attribute that tells small text from a subscript, the event as it was
/// sent still has it. A message on its way has no such event yet, but its plain body has the mark.
pub(crate) fn unsanitized<T>(html: &str, plain: &str, sent: Option<&Raw<T>>) -> Option<String> {
    if !html.contains(SANITIZED_OPEN) {
        return None;
    }
    let sent = sent
        .and_then(|sent| sent.deserialize_as_unchecked::<Sent>().ok())
        .map(|sent| sent.content.new_content.unwrap_or(sent.content.body))
        .filter(|sent| sent.body.ends_with(plain));
    match sent {
        Some(sent) => sent.formatted_body,
        None => matches!(without_small_marks(plain), Cow::Owned(_))
            .then(|| html.replace(SANITIZED_OPEN, SMALL_OPEN)),
    }
}

pub(super) fn code_ranges(text: &str) -> Vec<Range<usize>> {
    ranges(text, |event| {
        matches!(event, Event::Code(_) | Event::Start(Tag::CodeBlock(_)))
    })
}

fn ranges(text: &str, wanted: impl Fn(&Event) -> bool) -> Vec<Range<usize>> {
    Parser::new_ext(text, Options::ENABLE_TABLES)
        .into_offset_iter()
        .filter_map(|(event, range)| wanted(&event).then_some(range))
        .collect()
}

pub(super) fn covers(ranges: &[Range<usize>], place: usize) -> bool {
    ranges.iter().any(|range| range.contains(&place))
}

pub(super) fn mark_small(text: &str) -> Option<String> {
    if !text.lines().any(|line| small_line(line).is_some()) {
        return None;
    }
    let code = code_ranges(text);
    let containers = ranges(text, |event| {
        matches!(
            event,
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Table(_))
        )
    });
    let mut marked = String::with_capacity(text.len() + SMALL_OPEN.len() + SMALL_CLOSE.len());
    let mut start = 0;
    let mut after_small = false;
    for line in text.split_inclusive('\n') {
        let small = small_line(line).filter(|_| !covers(&code, start));
        let leaves_block = small.is_some() && covers(&containers, start);
        if leaves_block || after_small && underlines(line) {
            marked.push('\n');
        }
        match small {
            Some(content) => {
                marked.extend([SMALL_OPEN, content, SMALL_CLOSE]);
                marked.push_str(if line.ends_with('\n') { "\n" } else { "" });
            }
            None => marked.push_str(line),
        }
        after_small = small.is_some();
        start += line.len();
    }
    Some(marked)
}

pub fn without_small_marks(text: &str) -> Cow<'_, str> {
    if !text.lines().any(|line| small_line(line).is_some()) {
        return text.into();
    }
    let lines: Vec<&str> = text
        .split('\n')
        .map(|line| small_line(line).unwrap_or(line))
        .collect();
    lines.join("\n").into()
}

fn small_line(line: &str) -> Option<&str> {
    Some(line.strip_prefix(SMALL_MARK)?.trim()).filter(|content| !content.is_empty())
}

fn underlines(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty()
        && ['-', '=']
            .iter()
            .any(|mark| line.chars().all(|letter| letter == *mark))
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::events::room::message::FormattedBody;

    use crate::BlockKind::{
        Code, Heading, ListItem, Paragraph, Quote, Small, TableHeader, TableRow,
    };

    use super::*;
    use crate::rich_text::{from_html, mark};

    fn shown(text: &str) -> Vec<(crate::BlockKind, String)> {
        let html = FormattedBody::markdown(mark(text).unwrap()).unwrap().body;
        from_html(&html)
            .blocks
            .iter()
            .map(|block| {
                let text = block.spans.iter().map(|span| &*span.text).collect();
                (block.kind, text)
            })
            .collect()
    }

    #[test]
    fn small_lines_work_next_to_every_other_block() {
        let part = |kind, text: &str| (kind, text.to_owned());
        assert_eq!(
            mark("hi\n-# *by* the way").as_deref(),
            Some("hi\n<sub data-md=\"-#\">*by* the way</sub>")
        );
        assert_eq!(
            shown("# T\n-# a\ntext\n- item\n-# b\n> quote\n-# c\n---"),
            vec![
                part(Heading, "T"),
                part(Small, "a"),
                part(Paragraph, "text"),
                part(ListItem, "item"),
                part(Small, "b"),
                part(Quote, "quote"),
                part(Small, "c"),
                part(crate::BlockKind::Rule, ""),
            ]
        );
        assert_eq!(
            shown("|a|b|\n|-|-|\n|1|2|\n-# c\n```\n-# d\n```"),
            vec![
                part(TableHeader, "a\tb"),
                part(TableRow, "1\t2"),
                part(Small, "c"),
                part(Code, "-# d"),
            ]
        );
    }

    #[test]
    fn the_sent_event_tells_small_text_from_subscripts() {
        let sent = |content: &str| {
            Raw::<()>::from_json_string(format!("{{\"content\":{content}}}")).unwrap()
        };
        let small = "<sub data-md=\"-#\">a</sub>";
        let plain = sent(r#"{"body":"-# a","formatted_body":"<sub data-md=\"-#\">a</sub>"}"#);
        let edit =
            sent(r#"{"body":"* a","m.new_content":{"body":"a","formatted_body":"<sub>a</sub>"}}"#);
        let html = |plain, event| unsanitized("<sub>a</sub>", plain, event);
        assert_eq!(html("-# a", Some(&plain)).as_deref(), Some(small));
        assert_eq!(html("a", Some(&edit)).as_deref(), Some("<sub>a</sub>"));
        assert_eq!(html("a", None), None);
        assert!(html("-# a\nnew", Some(&plain)).is_some_and(|html| html.contains("data-md")));
        assert_eq!(unsanitized("<b>a</b>", "-# a", Some(&plain)), None);
    }

    #[test]
    fn small_text_needs_the_start_of_a_line_a_space_and_words() {
        for text in ["a -# b", "-#b", "-# ", " -# b", "\\-# b", "`-# b`"] {
            assert_eq!(mark(text), None, "{text}");
        }
        assert_eq!(mark("`a\n-# b`").as_deref(), Some("`a\n-# b`"));
        assert_eq!(without_small_marks("-# a\nb -# c"), "a\nb -# c");
    }
}
