use matrix_sdk::ruma::events::room::message::{
    FormattedBody, MessageType, TextMessageEventContent,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{BlockKind, RichText};

use super::{
    EmojiPack,
    unicode::{is_emoji, unicode_shortcode},
};

const JUMBO_LIMIT: usize = 27;
const EMOTICON_HEIGHT: u32 = 32;
const DEFAULT_TONE: u8 = 0;

pub fn expand_shortcodes(text: &str, tone: u8) -> Option<String> {
    rewrite(text, |code| {
        unicode_shortcode(code, tone).map(str::to_string)
    })
}

pub(crate) fn has_custom_candidates(text: &str) -> bool {
    let mut found = false;
    rewrite(text, |code| {
        found |= unicode_shortcode(code, DEFAULT_TONE).is_none();
        None
    });
    found
}

pub(crate) fn mark_emoticons(body: &str, packs: &[EmojiPack]) -> (String, Option<String>) {
    let plain = expand_shortcodes(body, DEFAULT_TONE).unwrap_or_else(|| body.to_string());
    let marked = rewrite(&plain, |code| {
        packs
            .iter()
            .flat_map(|pack| &pack.emoji)
            .find(|emoji| emoji.shortcode.as_deref() == Some(code))
            .map(|emoji| emoticon_html(&emoji.key, code))
    });
    (plain, marked)
}

pub(crate) fn message(plain: String, marked: Option<String>) -> MessageType {
    let marked = crate::rich_text::mark(marked.as_deref().unwrap_or(&plain)).or(marked);
    match marked {
        Some(marked) => {
            let html = FormattedBody::markdown(&marked).map_or(marked, |formatted| formatted.body);
            let plain = crate::rich_text::hide_spoilers(&plain);
            MessageType::Text(TextMessageEventContent::html(plain, html))
        }
        None => MessageType::text_markdown(plain),
    }
}

pub fn is_jumbo(rich: &RichText) -> bool {
    let mut count = 0;
    for block in &rich.blocks {
        if block.kind != BlockKind::Paragraph {
            return false;
        }
        for span in &block.spans {
            if span.emoticon.is_some() {
                count += 1;
                continue;
            }
            if span.link.is_some() || span.style.code {
                return false;
            }
            for grapheme in span.text.graphemes(true) {
                if grapheme.trim().is_empty() {
                    continue;
                }
                if !is_emoji(grapheme) {
                    return false;
                }
                count += 1;
            }
        }
    }
    (1..=JUMBO_LIMIT).contains(&count)
}

fn emoticon_html(url: &str, code: &str) -> String {
    let url = escape(url);
    format!(
        "<img data-mx-emoticon src=\"{url}\" alt=\":{code}:\" title=\":{code}:\" height=\"{EMOTICON_HEIGHT}\">"
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn is_shortcode_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '+' | '-')
}

fn rewrite(text: &str, mut replacement: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let bytes = text.as_bytes();
    let mut output: Option<String> = None;
    let mut copied = 0;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'`' => {
                let run = bytes[index..]
                    .iter()
                    .take_while(|byte| **byte == b'`')
                    .count();
                let fence = &text[index..index + run];
                index += run;
                if let Some(end) = text[index..].find(fence) {
                    index += end + run;
                }
            }
            b':' => {
                let start = index + 1;
                let length = text[start..]
                    .bytes()
                    .take_while(|byte| is_shortcode_char(char::from(*byte)))
                    .count();
                let end = start + length;
                let opens = index == 0 || !bytes[index - 1].is_ascii_alphanumeric();
                let closes = bytes.get(end) == Some(&b':')
                    && bytes
                        .get(end + 1)
                        .is_none_or(|byte| !byte.is_ascii_alphanumeric());
                match (length > 0 && opens && closes)
                    .then(|| replacement(&text[start..end]))
                    .flatten()
                {
                    Some(new) => {
                        let output =
                            output.get_or_insert_with(|| String::with_capacity(text.len()));
                        output.push_str(&text[copied..index]);
                        output.push_str(&new);
                        index = end + 1;
                        copied = index;
                    }
                    None => index += 1,
                }
            }
            _ => index += 1,
        }
    }
    output.map(|mut output| {
        output.push_str(&text[copied..]);
        output
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block, Span, SpanStyle, emoji::Emoji, emoji::PackRef};

    fn blob_pack() -> EmojiPack {
        EmojiPack {
            id: "personal".into(),
            name: None,
            avatar: None,
            emoji: vec![Emoji::from_key("mxc://localhost/blob", Some("blob"))],
            pack: PackRef::Personal,
        }
    }

    fn html_of(message: &MessageType) -> Option<&str> {
        match message {
            MessageType::Text(content) => content.formatted.as_ref().map(|body| &*body.body),
            _ => None,
        }
    }

    #[test]
    fn shortcodes_expand_outside_code_and_words() {
        assert_eq!(
            expand_shortcodes("so sad :sob: :+1::sob:", 0).as_deref(),
            Some("so sad \u{1f62d} \u{1f44d}\u{1f62d}")
        );
        assert_eq!(expand_shortcodes("at 10:30:45 :nope:", 0), None);
        assert_eq!(expand_shortcodes("`:sob:` and ```\n:sob:\n```", 0), None);
        assert_eq!(
            expand_shortcodes("`code` :sob:", 0).as_deref(),
            Some("`code` \u{1f62d}")
        );
        assert_eq!(
            expand_shortcodes(":+1:", 2).as_deref(),
            Some("\u{1f44d}\u{1f3fc}")
        );
    }

    fn send(body: &str, packs: &[EmojiPack]) -> MessageType {
        let (plain, marked) = mark_emoticons(body, packs);
        message(plain, marked)
    }

    #[test]
    fn custom_emoji_become_emoticon_images_in_html_only() {
        let sent = send("hi :blob: :sob:", &[blob_pack()]);
        assert_eq!(sent.body(), "hi :blob: \u{1f62d}");
        assert_eq!(
            html_of(&sent),
            Some(
                "hi <img data-mx-emoticon src=\"mxc://localhost/blob\" alt=\":blob:\" \
                 title=\":blob:\" height=\"32\"> \u{1f62d}"
            )
        );
        let unknown = send("hi :nyan_blob: **bold**", &[blob_pack()]);
        assert_eq!(unknown.body(), "hi :nyan_blob: **bold**");
        assert_eq!(
            html_of(&unknown),
            Some("hi :nyan_blob: <strong>bold</strong>")
        );
        assert!(has_custom_candidates("hi :nyan_blob:"));
        assert!(!has_custom_candidates("hi :sob: 10:30"));
    }

    fn text(content: &str) -> Span {
        Span {
            text: content.into(),
            style: SpanStyle::default(),
            link: None,
            emoticon: None,
        }
    }

    fn paragraph(spans: Vec<Span>) -> RichText {
        RichText {
            previews: Vec::new(),
            blocks: vec![Block {
                kind: BlockKind::Paragraph,
                spans,
                ..Block::default()
            }],
        }
    }

    #[test]
    fn only_emoji_messages_are_jumbo() {
        let emoticon = Span {
            emoticon: Some(Emoji::from_key("mxc://localhost/blob", None).media.unwrap()),
            ..text(":blob:")
        };
        assert!(is_jumbo(&paragraph(vec![text(
            "\u{1f62d} \u{2764}\u{fe0f}"
        )])));
        assert!(is_jumbo(&paragraph(vec![
            emoticon.clone(),
            text(" \u{1f44d}\u{1f3fd}")
        ])));
        assert!(!is_jumbo(&paragraph(vec![text("\u{1f62d} ok")])));
        assert!(!is_jumbo(&paragraph(vec![text("   ")])));
        let many: String = "\u{1f62d}".repeat(JUMBO_LIMIT + 1);
        assert!(!is_jumbo(&paragraph(vec![text(&many)])));
    }
}
