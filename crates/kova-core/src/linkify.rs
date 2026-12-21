use std::ops::Range;

use crate::{BlockKind, RichText, Span};

const SCHEMES: [&str; 2] = ["https://", "http://"];
const TRAILING: [char; 9] = ['.', ',', ':', ';', '!', '?', '\'', '"', '>'];
const BRACKETS: [(char, char); 2] = [('(', ')'), ('[', ']')];

pub(crate) fn linkify(rich: &mut RichText) {
    for block in &mut rich.blocks {
        if block.kind == BlockKind::Code {
            continue;
        }
        drop_marks(&mut block.spans);
        if !block.spans.iter().any(has_bare_link) {
            continue;
        }
        block.spans = std::mem::take(&mut block.spans)
            .into_iter()
            .flat_map(split)
            .collect();
    }
}

fn drop_marks(spans: &mut [Span]) {
    for index in 1..spans.len().saturating_sub(1) {
        let [before, link, after] = &mut spans[index - 1..=index + 1] else {
            continue;
        };
        if link.link.as_deref() != Some(&*link.text) || link.style.code {
            continue;
        }
        if let Some(start) = before.text.strip_suffix('<')
            && let Some(end) = after.text.strip_prefix('>')
        {
            let (start, end) = (start.into(), end.into());
            before.text = start;
            after.text = end;
        }
    }
}

pub(crate) fn bare_links(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mut from = 0;
    std::iter::from_fn(move || {
        let link = find(text, from)?;
        from = link.end;
        Some(link)
    })
}

fn has_bare_link(span: &Span) -> bool {
    span.link.is_none() && !span.style.code && find(&span.text, 0).is_some()
}

fn split(span: Span) -> Vec<Span> {
    if !has_bare_link(&span) {
        return vec![span];
    }
    let part = |range: Range<usize>, link: bool| Span {
        text: span.text[range.clone()].into(),
        link: link.then(|| span.text[range].into()),
        ..span.clone()
    };
    let mut parts = Vec::new();
    let mut end = 0;
    while let Some(link) = find(&span.text, end) {
        let wrapped =
            span.text[end..link.start].ends_with('<') && span.text[link.end..].starts_with('>');
        let before = end..link.start - usize::from(wrapped);
        if !before.is_empty() {
            parts.push(part(before, false));
        }
        end = link.end + usize::from(wrapped);
        parts.push(part(link, true));
    }
    if end < span.text.len() {
        parts.push(part(end..span.text.len(), false));
    }
    parts
}

fn find(text: &str, from: usize) -> Option<Range<usize>> {
    let mut from = from;
    loop {
        let start = from
            + SCHEMES
                .iter()
                .filter_map(|scheme| text[from..].find(scheme))
                .min()?;
        let rest = &text[start..];
        let end = rest
            .find(|letter: char| letter.is_whitespace() || letter == '<')
            .unwrap_or(rest.len());
        let url = trim(&rest[..end]);
        let begins_a_word = !text[..start]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        if begins_a_word && !SCHEMES.contains(&url) && url.contains("://") {
            return Some(start..start + url.len());
        }
        from = start + end;
    }
}

fn trim(url: &str) -> &str {
    let mut url = url;
    loop {
        let shorter = BRACKETS
            .iter()
            .find(|(open, close)| {
                url.ends_with(*close) && url.matches(*close).count() > url.matches(*open).count()
            })
            .map_or_else(
                || url.strip_suffix(TRAILING),
                |(_, close)| url.strip_suffix(*close),
            );
        match shorter {
            Some(shorter) => url = shorter,
            None => return url,
        }
    }
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::events::room::message::FormattedBody;

    use super::*;

    fn links(text: &str) -> Vec<String> {
        let mut rich = crate::rich_text::plain(text);
        linkify(&mut rich);
        assert_eq!(
            rich.blocks[0]
                .spans
                .iter()
                .map(|span| &*span.text)
                .collect::<String>(),
            text
        );
        rich.blocks[0]
            .spans
            .iter()
            .filter_map(|span| span.link.as_ref().map(ToString::to_string))
            .collect()
    }

    #[test]
    fn marks_around_an_address_without_preview_are_not_shown() {
        let mut rich = crate::rich_text::plain("a <https://a.example> b");
        linkify(&mut rich);
        let texts: Vec<_> = rich.blocks[0]
            .spans
            .iter()
            .map(|span| &*span.text)
            .collect();
        assert_eq!(texts, ["a ", "https://a.example", " b"]);
        let html = "a &lt;<a href=\"https://a.example\">https://a.example</a>&gt; b";
        let rich = crate::rich_text::formatted("", Some(&FormattedBody::html(html)));
        let text: String = rich.blocks[0]
            .spans
            .iter()
            .map(|span| &*span.text)
            .collect();
        assert_eq!(text, "a https://a.example b");
    }

    #[test]
    fn bare_addresses_become_links_without_the_punctuation_around_them() {
        assert_eq!(
            links("see https://kova.example/a, (http://b.example/x_(y)) or https://c.example!"),
            [
                "https://kova.example/a",
                "http://b.example/x_(y)",
                "https://c.example"
            ]
        );
        assert!(links("https:// and xhttps://a.example").is_empty());
        assert!(links("nothing here").is_empty());
    }
}
