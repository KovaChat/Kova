use std::{borrow::Cow, ops::Range};

use crate::zoom::px;
use gpui::{App, FontFallbacks, Pixels};
use kova_core::TokenKind;

pub const BACKGROUND: u32 = 0x000000;
pub const SURFACE: u32 = 0x0a0a0a;
pub const FIELD: u32 = 0x121212;
pub const SELECTED: u32 = 0x242424;
pub const LINE: u32 = 0x1c1c1c;
pub const POPOVER_LINE: u32 = 0x2a2a2a;
pub const DIM: u32 = 0x4d4d4d;
pub const MUTED: u32 = 0x6e6e6e;
pub const TEXT_SECONDARY: u32 = 0x9a9a9a;
pub const TEXT: u32 = 0xdcdcdc;
pub const TEXT_BRIGHT: u32 = 0xe6e6e6;
pub const ACCENT: u32 = 0x5a7aa8;
pub const ACCENT_FIELD: u32 = 0x1f2a3a;
pub const ACCENT_SELECTION: u32 = 0x5a7aa860;
pub const ON_ACCENT: u32 = 0x000000;
pub const ERROR: u32 = 0xa35d71;
pub const LIVE: u32 = 0x6f986c;
pub const IDLE: u32 = 0xa79775;
pub const SENDER_COLORS: [u32; 8] = [
    0x5a7aa8, 0x797faa, 0x63978f, 0x6f986c, 0xa79775, 0xa8785a, 0x886fa5, 0xa4829b,
];

pub const TEXT_FONT: &str = "IBM Plex Sans";
pub const CODE_FONT: &str = "IBM Plex Mono";
pub const ICON_FONT: &str = "Kova Icons";
pub const EMOJI_FONT: Option<&str> = if cfg!(target_os = "linux") {
    Some("Kova Emoji")
} else {
    None
};
const LIFT: f32 = 0.4;
const CROSS_MARK: char = '\u{274c}';
const SIGNS_IN_TEXT_FONT: [char; 11] = [
    '\u{203c}', '\u{2049}', '\u{2122}', '\u{2194}', '\u{2195}', '\u{2196}', '\u{2197}', '\u{2198}',
    '\u{2199}', '\u{21a9}', '\u{21aa}',
];
const KEYCAP: char = '\u{20e3}';
const EMOJI_STYLE: char = '\u{fe0f}';

pub const TEXT_SIZE: f32 = 14.0;
pub const LABEL_TEXT_SIZE: f32 = 13.0;
pub const SMALL_TEXT_SIZE: f32 = 12.0;
pub const TITLE_TEXT_SIZE: f32 = 15.0;
pub const PAGE_TITLE_TEXT_SIZE: f32 = 22.0;
pub const LINE_HEIGHT: f32 = 1.45;

pub const SMALL_RADIUS: f32 = 4.0;
pub const RADIUS: f32 = 8.0;
pub const PANEL_RADIUS: f32 = 14.0;
pub const CARD_GAP: f32 = 6.0;

pub const TEXT_FONT_FILE: &[u8] = include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf");

pub fn load_fonts(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(TEXT_FONT_FILE),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/IBMPlexSans-Italic.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/IBMPlexSans-Medium.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/IBMPlexSans-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../../assets/fonts/IBMPlexMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/KovaIcons.ttf")),
        #[cfg(target_os = "linux")]
        Cow::Borrowed(include_bytes!("../../../assets/fonts/KovaEmoji.ttf")),
    ])
}

pub fn font_fallbacks() -> Option<FontFallbacks> {
    EMOJI_FONT.map(|font| FontFallbacks::from_fonts(vec![font.to_owned()]))
}

pub fn emoji_runs(text: &str) -> impl Iterator<Item = Range<usize>> {
    text.char_indices().filter_map(|(index, letter)| {
        let before = |text: &str| text.char_indices().next_back();
        let end = index + letter.len_utf8();
        match letter {
            KEYCAP => Some(before(text[..index].trim_end_matches(EMOJI_STYLE))?.0..end),
            CROSS_MARK => Some(index..end),
            EMOJI_STYLE => before(&text[..index])
                .filter(|(_, sign)| SIGNS_IN_TEXT_FONT.contains(sign))
                .map(|(start, _)| start..end),
            _ => None,
        }
    })
}

pub fn lift(size: f32) -> Pixels {
    px((TEXT_SIZE - size) * LIFT)
}

pub fn sender_color(sender_id: &str) -> u32 {
    let hash = sender_id.bytes().fold(0u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte.into())
    });
    SENDER_COLORS[hash as usize % SENDER_COLORS.len()]
}

pub fn code_color(kind: TokenKind) -> u32 {
    match kind {
        TokenKind::Keyword => SENDER_COLORS[1],
        TokenKind::Type => SENDER_COLORS[2],
        TokenKind::Function => ACCENT,
        TokenKind::Number => IDLE,
        TokenKind::Comment => MUTED,
        TokenKind::String | TokenKind::Added => LIVE,
        TokenKind::Removed => ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sender_color_is_stable_per_user() {
        assert_eq!(
            sender_color("@alice:localhost"),
            sender_color("@alice:localhost")
        );
        assert!(SENDER_COLORS.contains(&sender_color("@bob:localhost")));
    }

    #[test]
    fn emoji_the_text_font_has_too_are_found() {
        let text = "press 1\u{fe0f}\u{20e3} or #\u{20e3}";
        let found: Vec<&str> = emoji_runs(text).map(|range| &text[range]).collect();
        assert_eq!(found, ["1\u{fe0f}\u{20e3}", "#\u{20e3}"]);
        assert_eq!(emoji_runs("1 2 3 \u{20e3}").count(), 1);
        assert_eq!(emoji_runs("\u{20e3}").count(), 0);
        let text = "\u{274c} a \u{2122} b \u{2194}\u{fe0f}";
        let found: Vec<&str> = emoji_runs(text).map(|range| &text[range]).collect();
        assert_eq!(found, ["\u{274c}", "\u{2194}\u{fe0f}"]);
    }
}
