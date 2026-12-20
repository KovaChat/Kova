use std::{cmp::Reverse, sync::Arc};

use matrix_sdk::ruma::{OwnedUserId, events::Mentions};

const LINK_PREFIX: &str = "https://matrix.to/#/";
const ROOM_TEXT: &str = "@room";
const CODE_FENCE: u8 = b'`';
const PLACEHOLDER_START: char = '\u{e000}';
const PLACEHOLDER_END: char = '\u{e001}';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mention {
    User { user_id: Arc<str>, name: Arc<str> },
    Room,
    RoomLink { room_id: Arc<str>, name: Arc<str> },
}

impl Mention {
    pub fn text(&self) -> String {
        match self {
            Self::User { name, .. } => format!("@{name}"),
            Self::Room => ROOM_TEXT.to_string(),
            Self::RoomLink { name, .. } => format!("#{name}"),
        }
    }
}

pub(crate) struct Linked {
    pub plain: String,
    pub marked: Option<String>,
    pub mentions: Mentions,
}

pub(crate) fn user_link(user_id: &str) -> String {
    format!("{LINK_PREFIX}{user_id}")
}

pub(crate) fn room_link(target: &str, via: Option<&str>) -> String {
    match via {
        Some(via) => format!("{LINK_PREFIX}{target}?via={via}"),
        None => format!("{LINK_PREFIX}{target}"),
    }
}

pub(crate) fn link(
    plain: String,
    marked: Option<String>,
    mentions: &[Mention],
    room_href: impl Fn(&str) -> String,
) -> Linked {
    let mut found = Mentions::new();
    let html = marked.is_some();
    let mut marked = marked.unwrap_or_else(|| plain.clone());
    let mut plain = plain;
    let mut ordered: Vec<(String, &Mention)> = mentions
        .iter()
        .map(|mention| (mention.text(), mention))
        .collect();
    ordered.sort_by_key(|(text, _)| Reverse(text.len()));
    let mut anchors: Vec<(String, String)> = Vec::new();
    for (text, mention) in ordered {
        let (shown, href) = match mention {
            Mention::User { user_id, name } => (name.to_string(), Some(user_link(user_id))),
            Mention::Room => (text.clone(), None),
            Mention::RoomLink { room_id, .. } => (text.clone(), Some(room_href(room_id))),
        };
        let Some(replaced) = replace_word(&plain, &text, &shown) else {
            continue;
        };
        plain = replaced;
        let placeholder = format!("{PLACEHOLDER_START}{}{PLACEHOLDER_END}", anchors.len());
        if let Some(href) = href
            && let Some(replaced) = replace_word(&marked, &text, &placeholder)
        {
            marked = replaced;
            anchors.push((placeholder, anchor(&href, &shown)));
        }
        match mention {
            Mention::User { user_id, .. } => {
                if let Ok(user_id) = OwnedUserId::try_from(&**user_id) {
                    found.user_ids.insert(user_id);
                }
            }
            Mention::Room => found.room = true,
            Mention::RoomLink { .. } => {}
        }
    }
    for (placeholder, anchor) in &anchors {
        marked = marked.replace(placeholder, anchor);
    }
    Linked {
        plain,
        marked: (html || !anchors.is_empty()).then_some(marked),
        mentions: found,
    }
}

fn anchor(href: &str, text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            character if character.is_ascii_punctuation() => {
                escaped.push('\\');
                escaped.push(character);
            }
            character => escaped.push(character),
        }
    }
    let href = href.replace('&', "&amp;").replace('"', "&quot;");
    format!("<a href=\"{href}\">{escaped}</a>")
}

fn replace_word(text: &str, needle: &str, replacement: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut output: Option<String> = None;
    let mut copied = 0;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == CODE_FENCE {
            let run = bytes[index..]
                .iter()
                .take_while(|byte| **byte == CODE_FENCE)
                .count();
            let fence = &text[index..index + run];
            index += run;
            if let Some(end) = text[index..].find(fence) {
                index += end + run;
            }
            continue;
        }
        let end = index + needle.len();
        let starts = text[..index]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric());
        let ends = text
            .get(end..)
            .and_then(|after| after.chars().next())
            .is_none_or(|after| !after.is_alphanumeric() && after != '_');
        if starts && ends && text.get(index..end) == Some(needle) {
            let output = output.get_or_insert_with(|| String::with_capacity(text.len()));
            output.push_str(&text[copied..index]);
            output.push_str(replacement);
            index = end;
            copied = end;
            continue;
        }
        index += text[index..].chars().next().map_or(1, char::len_utf8);
    }
    output.map(|mut output| {
        output.push_str(&text[copied..]);
        output
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alice() -> Mention {
        Mention::User {
            user_id: "@alice:localhost".into(),
            name: "Alice".into(),
        }
    }

    fn href(room_id: &str) -> String {
        room_link(room_id, Some("localhost"))
    }

    #[test]
    fn user_mentions_become_pills_and_names_in_the_plain_body() {
        let linked = link("hi @Alice, ok?".into(), None, &[alice()], href);
        assert_eq!(linked.plain, "hi Alice, ok?");
        assert_eq!(
            linked.marked.as_deref(),
            Some("hi <a href=\"https://matrix.to/#/@alice:localhost\">Alice</a>, ok?")
        );
        let ids: Vec<&str> = linked
            .mentions
            .user_ids
            .iter()
            .map(|id| id.as_str())
            .collect();
        assert_eq!(ids, vec!["@alice:localhost"]);
        assert!(!linked.mentions.room);
    }

    #[test]
    fn removed_mentions_and_partial_words_are_ignored() {
        let linked = link("hi @Alicex and `@Alice`".into(), None, &[alice()], href);
        assert_eq!(linked.plain, "hi @Alicex and `@Alice`");
        assert!(linked.marked.is_none());
        assert!(linked.mentions.user_ids.is_empty());
    }

    #[test]
    fn room_mentions_set_the_flag_and_room_links_point_to_the_room() {
        let room = Mention::RoomLink {
            room_id: "!abc:localhost".into(),
            name: "General".into(),
        };
        let linked = link(
            "@room see #General".into(),
            None,
            &[Mention::Room, room],
            href,
        );
        assert!(linked.mentions.room);
        assert_eq!(linked.plain, "@room see #General");
        assert_eq!(
            linked.marked.as_deref(),
            Some(
                "@room see <a href=\"https://matrix.to/#/!abc:localhost?via=localhost\">\\#General</a>"
            )
        );
        let only_room = link("@room".into(), None, &[Mention::Room], href);
        assert!(only_room.marked.is_none() && only_room.mentions.room);
    }

    #[test]
    fn names_are_escaped_and_longer_mentions_win() {
        let tricky = Mention::User {
            user_id: "@b:localhost".into(),
            name: "<b> *x*".into(),
        };
        let short = Mention::User {
            user_id: "@al:localhost".into(),
            name: "Al".into(),
        };
        let linked = link(
            "@Al @Alice @<b> *x*".into(),
            None,
            &[short, alice(), tricky],
            href,
        );
        assert_eq!(linked.plain, "Al Alice <b> *x*");
        assert_eq!(
            linked.marked.as_deref(),
            Some(
                "<a href=\"https://matrix.to/#/@al:localhost\">Al</a> \
                 <a href=\"https://matrix.to/#/@alice:localhost\">Alice</a> \
                 <a href=\"https://matrix.to/#/@b:localhost\">&lt;b&gt; \\*x\\*</a>"
            )
        );
        assert_eq!(linked.mentions.user_ids.len(), 3);
    }
}
