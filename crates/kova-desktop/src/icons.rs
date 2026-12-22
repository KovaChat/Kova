use crate::zoom::px;
use gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*, relative};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, IntoElement)]
pub struct Icon(&'static str);

impl Icon {
    pub fn size(self, size: f32) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .justify_center()
            .w(px(size))
            .text_size(px(size))
            .child(self)
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .font_family(theme::ICON_FONT)
            .line_height(relative(1.0))
            .child(self.0)
    }
}

pub const MICROPHONE: Icon = Icon("\u{f036e}");
pub const MICROPHONE_OFF: Icon = Icon("\u{f036d}");
pub const HEADPHONES: Icon = Icon("\u{f02cb}");
pub const HEADPHONES_OFF: Icon = Icon("\u{f07ce}");
pub const HANG_UP: Icon = Icon("\u{f03f5}");
pub const PHONE: Icon = Icon("\u{f03f2}");
pub const SCREEN_SHARE: Icon = Icon("\u{f1483}");
pub const VIDEO: Icon = Icon("\u{f0bdc}");
pub const VIDEO_OFF: Icon = Icon("\u{f0bdb}");
pub const VOLUME: Icon = Icon("\u{f057e}");
pub const VOLUME_OFF: Icon = Icon("\u{f0581}");
pub const PLAY: Icon = Icon("\u{f040a}");
pub const PAUSE: Icon = Icon("\u{f03e4}");
pub const REPLAY: Icon = Icon("\u{f0459}");
pub const LIVE: Icon = Icon("\u{f044a}");
pub const GRID: Icon = Icon("\u{f0570}");
pub const FULLSCREEN: Icon = Icon("\u{f0293}");
pub const FULLSCREEN_EXIT: Icon = Icon("\u{f0294}");
pub const SEND: Icon = Icon("\u{f048a}");
pub const SETTINGS: Icon = Icon("\u{f08bb}");
pub const MESSAGE: Icon = Icon("\u{f0361}");
pub const EMAIL: Icon = Icon("\u{f01ee}");
pub const SOURCE: Icon = Icon("\u{f0169}");
pub const MAP_MARKER: Icon = Icon("\u{f034e}");
pub const CHANNEL: Icon = Icon("\u{f0423}");
pub const MEMBERS: Icon = Icon("\u{f000f}");
pub const ACCOUNT: Icon = Icon("\u{f0013}");
pub const MENU: Icon = Icon("\u{f035c}");
pub const MENTION: Icon = Icon("\u{f0065}");
pub const SEARCH: Icon = Icon("\u{f0349}");
pub const BELL_OFF: Icon = Icon("\u{f009b}");
pub const BELL_OUTLINE: Icon = Icon("\u{f009c}");
pub const BELL_RING: Icon = Icon("\u{f009e}");
pub const BELL_BADGE: Icon = Icon("\u{f116b}");
pub const LOCK: Icon = Icon("\u{f033e}");
pub const SHIELD_LOCK: Icon = Icon("\u{f099d}");
pub const CALENDAR: Icon = Icon("\u{f00ed}");
pub const KEY: Icon = Icon("\u{f0306}");
pub const LOG_OUT: Icon = Icon("\u{f0343}");
pub const CLOSE: Icon = Icon("\u{f0156}");
pub const ALERT: Icon = Icon("\u{f05d6}");
pub const ADD: Icon = Icon("\u{f0415}");
pub const EMOJI: Icon = Icon("\u{f01f5}");
pub const STAR: Icon = Icon("\u{f04ce}");
pub const STAR_OUTLINE: Icon = Icon("\u{f04d2}");
pub const REPLY: Icon = Icon("\u{f045a}");
pub const EDIT: Icon = Icon("\u{f03eb}");
pub const EYE: Icon = Icon("\u{f0208}");
pub const EYE_OFF: Icon = Icon("\u{f0209}");
pub const DELETE: Icon = Icon("\u{f01b4}");
pub const FILE: Icon = Icon("\u{f0224}");
pub const MUSIC: Icon = Icon("\u{f0387}");
pub const DOWNLOAD: Icon = Icon("\u{f01da}");
pub const MORE: Icon = Icon("\u{f01d9}");
pub const CHEVRON_DOWN: Icon = Icon("\u{f0140}");
pub const LINK: Icon = Icon("\u{f0337}");
pub const QUOTE: Icon = Icon("\u{f0757}");
pub const FORWARD: Icon = Icon("\u{f0496}");
pub const POLL: Icon = Icon("\u{f0128}");
pub const COPY: Icon = Icon("\u{f018f}");
pub const CHECK_ALL: Icon = Icon("\u{f012d}");
pub const ACCOUNT_PLUS: Icon = Icon("\u{f0014}");
pub const ACCOUNT_EDIT: Icon = Icon("\u{f06bc}");
pub const ACCOUNT_REMOVE: Icon = Icon("\u{f0015}");
pub const BAN: Icon = Icon("\u{f00ad}");
pub const CHEVRON_UP: Icon = Icon("\u{f0143}");
pub const FOLDER_PLUS: Icon = Icon("\u{f0257}");
pub const SHIELD_ACCOUNT: Icon = Icon("\u{f088f}");
pub const DOOR_OPEN: Icon = Icon("\u{f081c}");
pub const CLOCK: Icon = Icon("\u{f0150}");
pub const PAW: Icon = Icon("\u{f03e9}");
pub const FOOD: Icon = Icon("\u{f025a}");
pub const CAR: Icon = Icon("\u{f010b}");
pub const SOCCER: Icon = Icon("\u{f04b8}");
pub const LIGHTBULB: Icon = Icon("\u{f0336}");
pub const HEART: Icon = Icon("\u{f02d5}");
pub const FLAG: Icon = Icon("\u{f023b}");
pub const PACKAGE: Icon = Icon("\u{f03d6}");
pub const CHECK: Icon = Icon("\u{f012c}");
pub const SHIELD_CHECK: Icon = Icon("\u{f0565}");
pub const SHIELD_ALERT: Icon = Icon("\u{f0ecc}");
pub const ALERT_CIRCLE: Icon = Icon("\u{f0028}");
pub const CHECKBOX: Icon = Icon("\u{f0131}");
pub const CHECKBOX_CHECKED: Icon = Icon("\u{f0132}");
pub const IMAGE_PLUS: Icon = Icon("\u{f087c}");
pub const PIN: Icon = Icon("\u{f0931}");
pub const PIN_OFF: Icon = Icon("\u{f0404}");
pub const LOG_IN: Icon = Icon("\u{f0342}");
pub const IMAGE: Icon = Icon("\u{f02e9}");
pub const ARROW_DOWN: Icon = Icon("\u{f0045}");
pub const ARROW_UP: Icon = Icon("\u{f005d}");
pub const COMPASS: Icon = Icon("\u{f018c}");
pub const FOLDER_MOVE: Icon = Icon("\u{f0252}");
pub const CHEVRON_LEFT: Icon = Icon("\u{f0141}");
pub const CHEVRON_RIGHT: Icon = Icon("\u{f0142}");
pub const THREAD: Icon = Icon("\u{f0822}");

#[cfg(test)]
mod tests {
    const FONT: &[u8] = include_bytes!("../../../assets/fonts/KovaIcons.ttf");
    const SOURCE: &str = include_str!("icons.rs");
    const GROUPED_FORMAT: u16 = 12;

    fn number(offset: usize, length: usize) -> usize {
        FONT[offset..offset + length]
            .iter()
            .fold(0, |value, byte| value << 8 | usize::from(*byte))
    }

    fn bundled(codepoint: usize) -> bool {
        let table = (0..number(4, 2))
            .map(|index| 12 + index * 16)
            .find(|record| &FONT[*record..*record + 4] == b"cmap")
            .map(|record| number(record + 8, 4))
            .expect("the font has a character map");
        (0..number(table + 2, 2))
            .map(|index| table + number(table + 4 + index * 8 + 4, 4))
            .filter(|map| number(*map, 2) == usize::from(GROUPED_FORMAT))
            .any(|map| {
                (0..number(map + 12, 4)).any(|group| {
                    let group = map + 16 + group * 12;
                    (number(group, 4)..=number(group + 4, 4)).contains(&codepoint)
                })
            })
    }

    #[test]
    fn the_bundled_font_has_the_name_the_app_asks_for() {
        let name: Vec<u8> = crate::theme::ICON_FONT
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert!(FONT.windows(name.len()).any(|bytes| bytes == name));
    }

    #[test]
    fn every_icon_is_in_the_bundled_font() {
        let codepoints: Vec<usize> = SOURCE
            .split("Icon(\"\\u{")
            .skip(1)
            .filter_map(|rest| usize::from_str_radix(rest.split('}').next()?, 16).ok())
            .collect();
        assert!(codepoints.len() > 50);
        for codepoint in codepoints {
            assert!(bundled(codepoint), "{codepoint:x} is missing");
        }
    }
}
