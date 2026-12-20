use std::{ops::Range, sync::Arc};

use crate::zoom::px;
use gpui::{
    FontStyle, FontWeight, HighlightStyle, SharedString, StrikethroughStyle, UnderlineStyle, rgb,
};
use kith_core::{MediaRef, NicknameMap, Span, SpanStyle, Token};

use crate::theme;

const MENTION_PREFIX: &str = "https://matrix.to/#/@";
const USER_PREFIX: &str = "https://matrix.to/#/";
const QUERY: char = '?';
const WORD_BREAK: char = ' ';
const DECORATION_THICKNESS: f32 = 1.0;
const READABLE_CHANNEL: u32 = 96;
const PLAIN_SCRIPT: &str = "0123456789+-=()n";
const SUPERSCRIPT: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿ";
const SUBSCRIPT: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₙ";

#[derive(Clone, Default)]
pub struct Secrets {
    count: usize,
}

type Fonts = Vec<(Range<usize>, SharedString)>;

pub struct Passage {
    pub text: SharedString,
    pub highlights: Vec<Highlight>,
    pub fonts: Fonts,
    pub links: Vec<(Range<usize>, Arc<str>)>,
    pub pieces: Option<Vec<Piece>>,
}

pub struct Highlight {
    pub range: Range<usize>,
    pub style: Option<HighlightStyle>,
    pub secret: Option<usize>,
}

pub enum Piece {
    Text {
        text: SharedString,
        style: Option<HighlightStyle>,
        link: Option<Arc<str>>,
        font: Option<SharedString>,
        secret: Option<usize>,
    },
    Emoticon {
        media: MediaRef,
        alt: SharedString,
        secret: Option<usize>,
    },
    Break,
}

struct Run<'a> {
    span: &'a Span,
    text: String,
    style: Option<HighlightStyle>,
    code: bool,
    secret: Option<usize>,
}

impl Passage {
    pub fn new(
        spans: &[Span],
        code_block: bool,
        nicknames: &NicknameMap,
        secrets: &mut Secrets,
    ) -> Self {
        let runs = runs(spans, code_block, nicknames, secrets);
        let mut text = String::new();
        let mut highlights = Vec::new();
        let mut links = Vec::new();
        let mut fonts = Vec::new();
        for run in &runs {
            let start = text.len();
            text.push_str(&run.text);
            let range = start..text.len();
            for (part, font) in segments(&run.text, run.code) {
                let part = start + part.start..start + part.end;
                if let Some(font) = font {
                    fonts.push((part.clone(), font.into()));
                }
                if run.style.is_some() || run.secret.is_some() || font.is_some() {
                    highlights.push(Highlight {
                        range: part,
                        style: run
                            .style
                            .or_else(|| font.map(|_| HighlightStyle::default())),
                        secret: run.secret,
                    });
                }
            }
            if let Some(link) = &run.span.link {
                links.push((range, link.clone()));
            }
        }
        Self {
            text: text.into(),
            highlights,
            fonts,
            links,
            pieces: spans
                .iter()
                .any(|span| span.emoticon.is_some())
                .then(|| pieces(&runs)),
        }
    }
}

impl Passage {
    pub fn code(
        spans: &[Span],
        tokens: &[Token],
        nicknames: &NicknameMap,
        secrets: &mut Secrets,
    ) -> Self {
        let mut passage = Self::new(spans, true, nicknames, secrets);
        let mut styled = passage.highlights.iter().peekable();
        let colored: Vec<Highlight> = tokens
            .iter()
            .filter(|token| {
                while styled
                    .next_if(|highlight| highlight.range.end <= token.range.start)
                    .is_some()
                {}
                token.range.end <= passage.text.len()
                    && styled
                        .peek()
                        .is_none_or(|highlight| highlight.range.start >= token.range.end)
            })
            .map(|token| Highlight {
                range: token.range.clone(),
                style: Some(rgb(theme::code_color(token.kind)).into()),
                secret: None,
            })
            .collect();
        passage.highlights.extend(colored);
        passage
            .highlights
            .sort_by_key(|highlight| highlight.range.start);
        passage
    }

    pub fn add_leaves(&self, mut before: String, leaves: &mut Vec<(String, SharedString)>) {
        let Some(pieces) = &self.pieces else {
            leaves.push((before, self.text.clone()));
            return;
        };
        for piece in pieces {
            let text = match piece {
                Piece::Text { text, .. } => text.clone(),
                Piece::Emoticon { alt, .. } => alt.clone(),
                Piece::Break => {
                    before.push('\n');
                    leaves.push((String::new(), SharedString::default()));
                    continue;
                }
            };
            leaves.push((std::mem::take(&mut before), text));
        }
    }
}

fn runs<'a>(
    spans: &'a [Span],
    code_block: bool,
    nicknames: &NicknameMap,
    secrets: &mut Secrets,
) -> Vec<Run<'a>> {
    let mut open = false;
    spans
        .iter()
        .map(|span| {
            if span.style.spoiler && !open {
                secrets.count += 1;
            }
            open = span.style.spoiler;
            let mention = mentioned_user(span);
            let style = SpanStyle {
                code: (span.style.code || span.style.math) && !code_block,
                ..span.style
            };
            Run {
                span,
                text: match mention {
                    Some(user) => {
                        let written = span.text.strip_prefix('@').unwrap_or(&span.text);
                        let name = nicknames.get(user).map_or(written, |name| name);
                        format!("@{name}")
                    }
                    None => scripted(&span.text, style),
                },
                style: highlight(style, span.link.is_some(), mention.is_some()),
                code: style.code,
                secret: open.then(|| secrets.count - 1),
            }
        })
        .collect()
}

fn pieces(runs: &[Run]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for run in runs {
        if let Some(media) = &run.span.emoticon {
            pieces.push(Piece::Emoticon {
                media: media.clone(),
                alt: run.text.clone().into(),
                secret: run.secret,
            });
            continue;
        }
        for (line, words) in run.text.split('\n').enumerate() {
            if line > 0 {
                pieces.push(Piece::Break);
            }
            for word in words.split_inclusive(WORD_BREAK) {
                for (part, font) in segments(word, run.code) {
                    pieces.push(Piece::Text {
                        text: word[part].to_string().into(),
                        style: run.style,
                        link: run.span.link.clone(),
                        font: font.map(SharedString::from),
                        secret: run.secret,
                    });
                }
            }
        }
    }
    pieces
}

fn segments(text: &str, code: bool) -> Vec<(Range<usize>, Option<&'static str>)> {
    if code {
        return vec![(0..text.len(), Some(theme::CODE_FONT))];
    }
    let mut segments = Vec::new();
    let mut end = 0;
    if theme::EMOJI_FONT.is_some() {
        for emoji in theme::emoji_runs(text) {
            if emoji.start > end {
                segments.push((end..emoji.start, None));
            }
            end = emoji.end;
            segments.push((emoji, theme::EMOJI_FONT));
        }
    }
    if end < text.len() {
        segments.push((end..text.len(), None));
    }
    segments
}

pub fn mentioned_user(span: &Span) -> Option<&str> {
    let link = span.link.as_deref()?;
    link.starts_with(MENTION_PREFIX).then(|| {
        let user = &link[USER_PREFIX.len()..];
        user.split(QUERY).next().unwrap_or(user)
    })
}

fn scripted(text: &str, style: SpanStyle) -> String {
    let (letters, mark) = match (style.superscript, style.subscript) {
        (true, _) => (SUPERSCRIPT, '^'),
        (_, true) => (SUBSCRIPT, '_'),
        _ => return text.to_owned(),
    };
    if text.len() > 1 && text.chars().all(char::is_alphabetic) {
        return text.to_owned();
    }
    text.chars()
        .map(|letter| {
            let index = PLAIN_SCRIPT.chars().position(|plain| plain == letter)?;
            letters.chars().nth(index)
        })
        .collect::<Option<String>>()
        .unwrap_or_else(|| format!("{mark}{text}"))
}

fn readable(color: u32) -> bool {
    [color >> 16, color >> 8, color]
        .iter()
        .any(|channel| channel & 0xff >= READABLE_CHANNEL)
}

fn highlight(style: SpanStyle, link: bool, mention: bool) -> Option<HighlightStyle> {
    let mut highlight = HighlightStyle::default();
    if style.bold || mention {
        highlight.font_weight = Some(FontWeight::SEMIBOLD);
    }
    if style.italic {
        highlight.font_style = Some(FontStyle::Italic);
    }
    if style.code || mention {
        highlight.background_color = Some(rgb(theme::SELECTED).into());
    }
    if let Some(background) = style.background {
        highlight.background_color = Some(rgb(background).into());
    }
    if let Some(color) = style
        .color
        .filter(|color| style.background.is_some() || readable(*color))
    {
        highlight.color = Some(rgb(color).into());
    }
    if style.strike {
        highlight.strikethrough = Some(StrikethroughStyle {
            thickness: px(DECORATION_THICKNESS),
            color: None,
        });
    }
    if style.underline || (link && !mention) {
        highlight.underline = Some(UnderlineStyle {
            thickness: px(DECORATION_THICKNESS),
            color: None,
            wavy: false,
        });
    }
    if mention {
        highlight.color = Some(rgb(theme::TEXT_BRIGHT).into());
    }
    (highlight != HighlightStyle::default()).then_some(highlight)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_use_small_letters_or_a_mark() {
        let raised = SpanStyle {
            superscript: true,
            ..SpanStyle::default()
        };
        let lowered = SpanStyle {
            subscript: true,
            ..SpanStyle::default()
        };
        assert_eq!(scripted("2", raised), "²");
        assert_eq!(scripted("2", lowered), "₂");
        assert_eq!(scripted("a1", lowered), "_a1");
        assert_eq!(scripted("th", raised), "th");
    }

    #[test]
    fn dark_text_colors_are_ignored_without_a_background() {
        let dark = SpanStyle {
            color: Some(0x000040),
            ..SpanStyle::default()
        };
        assert!(highlight(dark, false, false).is_none());
        let marked = SpanStyle {
            background: Some(0xffffff),
            ..dark
        };
        assert!(highlight(marked, false, false).is_some_and(|style| style.color.is_some()));
    }
}
