use std::{collections::hash_map::Entry, sync::Arc};

use matrix_sdk::{reqwest::Url, ruma::serde::Raw};
use rustc_hash::FxHashMap;
use serde::{Deserialize, de::IgnoredAny};

use crate::{BlockKind, PreviewLink, RichText, linkify::bare_links, parse_link};

const MAX_LINKS: usize = 5;
const MAX_CANDIDATES: usize = 50;
const MAX_URL_BYTES: usize = 2048;

pub(crate) fn shown_links(plain: &str, rich: &RichText) -> Vec<Arc<str>> {
    let mut candidates = rich
        .blocks
        .iter()
        .filter(|block| block.kind != BlockKind::Code)
        .flat_map(|block| &block.spans)
        .filter(|span| !span.style.code && !span.style.spoiler)
        .filter_map(|span| span.link.as_ref())
        .take(MAX_CANDIDATES)
        .peekable();
    if candidates.peek().is_none() {
        return Vec::new();
    }
    let hidden = hidden_links(plain);
    let mut known = Vec::new();
    let mut shown = Vec::new();
    for link in candidates {
        let Some(url) = web_url(link).filter(|url| !known.contains(url)) else {
            continue;
        };
        if hidden.get(&url) != Some(&true) && parse_link(link).is_none() {
            shown.push(link.clone());
        }
        known.push(url);
        if shown.len() == MAX_LINKS {
            break;
        }
    }
    shown
}

fn web_url(link: &str) -> Option<Url> {
    (link.len() <= MAX_URL_BYTES)
        .then(|| Url::parse(link).ok())
        .flatten()
        .filter(|url| matches!(url.scheme(), "https" | "http"))
}

fn hidden_links(plain: &str) -> FxHashMap<Url, bool> {
    let mut links = FxHashMap::default();
    if !plain.contains('<') {
        return links;
    }
    for range in bare_links(plain) {
        let wrapped = plain[..range.start].ends_with('<') && plain[range.end..].starts_with('>');
        let Some(url) = web_url(&plain[range]) else {
            continue;
        };
        match links.entry(url) {
            Entry::Occupied(mut entry) => *entry.get_mut() &= wrapped,
            Entry::Vacant(entry) => {
                entry.insert(wrapped);
            }
        }
    }
    links
}

#[derive(Deserialize)]
struct Sent {
    content: SentContent,
}

#[derive(Deserialize)]
struct SentContent {
    #[serde(rename = "m.new_content")]
    new_content: Option<Bundled>,
    #[serde(flatten)]
    content: Bundled,
}

#[derive(Deserialize)]
struct Bundled {
    #[serde(rename = "m.url_previews")]
    stable: Option<Vec<IgnoredAny>>,
    #[serde(rename = "com.beeper.linkpreviews")]
    unstable: Option<Vec<IgnoredAny>>,
}

pub(crate) fn preview_links<T>(links: &[Arc<str>], sent: Option<&Raw<T>>) -> Vec<PreviewLink> {
    if links.is_empty() || sent.is_some_and(declines_previews) {
        return Vec::new();
    }
    links
        .iter()
        .map(|url| PreviewLink {
            url: url.clone(),
            pictures: true,
        })
        .collect()
}

fn declines_previews<T>(sent: &Raw<T>) -> bool {
    let Ok(Sent { content }) = sent.deserialize_as_unchecked::<Sent>() else {
        return false;
    };
    let bundled = content.new_content.unwrap_or(content.content);
    bundled
        .stable
        .or(bundled.unstable)
        .is_some_and(|previews| previews.is_empty())
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::events::room::message::FormattedBody;
    use serde_json::{Value, json};

    use super::*;
    use crate::rich_text;

    fn plain(text: &str) -> Vec<String> {
        shown(&rich_text::formatted(text, None))
    }

    fn sent(text: &str) -> Vec<String> {
        shown(&rich_text::formatted(
            text,
            FormattedBody::markdown(text).as_ref(),
        ))
    }

    fn shown(rich: &RichText) -> Vec<String> {
        rich.previews.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn marks_around_a_link_hide_only_its_own_preview() {
        for links in [plain, sent] {
            assert!(links("see <https://a.example/x?b=1&c=2>, ok").is_empty());
            assert_eq!(
                links("<https://a.example> and https://b.example/ü"),
                ["https://b.example/ü"]
            );
            assert_eq!(
                links("<https://a.example> https://a.example/b"),
                ["https://a.example/b"]
            );
            assert_eq!(
                links("<https://a.example> https://a.example"),
                ["https://a.example"]
            );
        }
        assert!(sent("[a](<https://a.example>)").is_empty());
        assert_eq!(sent("[a](https://a.example)"), ["https://a.example"]);
    }

    #[test]
    fn five_different_web_links_are_previewed_at_most() {
        let many: String = (0..9).map(|n| format!("https://a.example/{n} ")).collect();
        assert_eq!(plain(&many).len(), 5);
        assert_eq!(
            plain("https://a.example https://a.example/ https://b.example"),
            ["https://a.example", "https://b.example"]
        );
        assert!(plain("https://matrix.to/#/#a:x.org").is_empty());
        assert!(sent("`https://a.example`").is_empty());
        assert!(plain(&format!("https://a.example/{}", "a".repeat(5000))).is_empty());
    }

    #[test]
    fn links_in_spoilers_are_not_given_away() {
        let html = FormattedBody::html(
            "<span data-mx-spoiler><a href=\"https://a.example\">https://a.example</a></span>",
        );
        let rich = rich_text::formatted("https://a.example", Some(&html));
        assert!(rich.previews.is_empty());
    }

    #[test]
    fn an_empty_list_of_the_sender_turns_previews_off() {
        let links = [Arc::from("https://a.example")];
        let count = |content: Value| {
            let sent = Raw::new(&json!({ "content": content })).unwrap();
            preview_links(&links, Some(&sent)).len()
        };
        assert_eq!(count(json!({ "body": "x" })), 1);
        assert_eq!(count(json!({ "com.beeper.linkpreviews": [] })), 0);
        assert_eq!(count(json!({ "m.url_previews": [] })), 0);
        assert_eq!(count(json!({ "com.beeper.linkpreviews": [{}] })), 1);
        assert_eq!(count(json!({ "com.beeper.linkpreviews": "x" })), 1);
        assert_eq!(
            count(json!({
                "com.beeper.linkpreviews": [],
                "m.new_content": { "com.beeper.linkpreviews": [{}] }
            })),
            1
        );
    }
}
