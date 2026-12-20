use std::{io::Cursor, sync::Arc};

use gpui::{Context, DevicePixels, Size, SvgRenderer, SvgTextFont, prelude::*};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, imageops::FilterType};
use kova_core::{MessageId, ThreadCommand, UploadSource};

use crate::{settings::Settings, theme};

use super::{ChatView, timeline::Row};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const AVATAR_SIZE: u32 = 512;
const PORTRAIT_SIZE: u32 = 520;
const PORTRAIT_X: u32 = 40;
const PORTRAIT_Y: u32 = (HEIGHT - PORTRAIT_SIZE) / 2;
const FADE_START: f32 = 0.28;
const FADE_END: f32 = 0.5;
const BRIGHTNESS: f32 = 0.86;
const TEXT_CENTER_X: f32 = 910.0;
const TEXT_WIDTH: f32 = 560.0;
const QUOTE_SIZES: [f32; 3] = [40.0, 32.0, 26.0];
const MAX_LINES: usize = 7;
const MAX_LETTERS: usize = 600;
const LONGEST_WORD: usize = 24;
const LINE_HEIGHT: f32 = 1.4;
const NAME_SIZE: f32 = 28.0;
const NAME_GAP: f32 = 48.0;
const HANDLE_SIZE: f32 = 20.0;
const HANDLE_GAP: f32 = 12.0;
const FALLBACK_ADVANCE: f32 = 0.6;
const SVG_SCALE: f32 = 0.5;
const FILE_NAME: &str = "quote.png";

pub struct PendingQuote {
    avatar_key: Arc<str>,
    card: Card,
}

struct Card {
    room_id: Arc<str>,
    thread: Option<Arc<str>>,
    text: String,
    name: String,
    user_id: String,
    color: u32,
    font: String,
}

impl ChatView {
    pub fn make_quote(&mut self, id: &MessageId, cx: &mut Context<Self>) {
        let Some(room) = &self.open_room else {
            return;
        };
        let Some(Row::Message(row)) = self.row_index(id).and_then(|index| self.row_at(index))
        else {
            return;
        };
        let card = Card {
            room_id: room.id.clone(),
            thread: self.active_thread(),
            text: format!("\u{201c}{}\u{201d}", shortened(row.plain.trim())),
            name: row.sender_name.to_string(),
            user_id: row.sender_id.to_string(),
            color: theme::sender_color(&row.sender_id),
            font: cx.global::<Settings>().font_family.clone(),
        };
        match row.avatar.media().cloned() {
            Some(media) => {
                self.quote = Some(PendingQuote {
                    avatar_key: media.key.clone(),
                    card,
                });
                self.client.load_avatar(media, AVATAR_SIZE);
            }
            None => self.send_quote(card, None, cx),
        }
    }

    pub fn quote_avatar_loaded(
        &mut self,
        key: &str,
        size: u32,
        bytes: Option<Arc<[u8]>>,
        cx: &mut Context<Self>,
    ) {
        if size != AVATAR_SIZE
            || self
                .quote
                .as_ref()
                .is_none_or(|pending| *pending.avatar_key != *key)
        {
            return;
        }
        if let Some(pending) = self.quote.take() {
            self.send_quote(pending.card, bytes, cx);
        }
    }

    fn send_quote(&mut self, card: Card, avatar: Option<Arc<[u8]>>, cx: &mut Context<Self>) {
        let renderer = cx.svg_renderer();
        let task = cx.background_spawn(async move {
            compose(&renderer, &card, avatar.as_deref()).map(|png| (card.room_id, card.thread, png))
        });
        cx.spawn(async move |this, cx| {
            let Some((room_id, thread, png)) = task.await else {
                return;
            };
            let _ = this.update(cx, |this, _| {
                let same_room = this
                    .open_room
                    .as_ref()
                    .is_some_and(|room| room.id == room_id);
                let source = UploadSource::Data {
                    bytes: png,
                    name: FILE_NAME.into(),
                };
                match thread {
                    _ if !same_room || !this.may_write() => {}
                    None => this.client.upload(source, None, None, Vec::new(), None),
                    Some(root_id) if this.is_thread_open(&root_id) => {
                        this.client.thread(ThreadCommand::Upload {
                            source,
                            personal_data: None,
                            caption: None,
                            mentions: Vec::new(),
                            details: None,
                        })
                    }
                    Some(_) => {}
                }
            });
        })
        .detach();
    }
}

fn compose(renderer: &SvgRenderer, card: &Card, avatar: Option<&[u8]>) -> Option<Vec<u8>> {
    let portrait = avatar.and_then(|bytes| image::load_from_memory(bytes).ok());
    let mut canvas = RgbImage::new(WIDTH, HEIGHT);
    if let Some(portrait) = &portrait {
        draw_portrait(&mut canvas, portrait);
    }
    let svg = card_svg(renderer, card, portrait.is_none());
    let layer = renderer
        .render_single_frame(svg.as_bytes(), SVG_SCALE)
        .ok()?;
    blend(&mut canvas, layer.as_bytes(0)?, layer.size(0))?;
    let mut png = Cursor::new(Vec::new());
    canvas.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

fn draw_portrait(canvas: &mut RgbImage, portrait: &DynamicImage) {
    let gray = portrait
        .resize_to_fill(PORTRAIT_SIZE, PORTRAIT_SIZE, FilterType::Triangle)
        .to_luma8();
    let size = PORTRAIT_SIZE as f32;
    for (x, y, pixel) in gray.enumerate_pixels() {
        let dx = x as f32 / size - 0.5;
        let dy = y as f32 / size - 0.5;
        let fade = 1.0 - smoothstep((dx * dx + dy * dy).sqrt());
        let value = (f32::from(pixel.0[0]) * fade * BRIGHTNESS) as u8;
        canvas.put_pixel(PORTRAIT_X + x, PORTRAIT_Y + y, Rgb([value; 3]));
    }
}

fn smoothstep(distance: f32) -> f32 {
    let t = ((distance - FADE_START) / (FADE_END - FADE_START)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(canvas: &mut RgbImage, bgra: &[u8], size: Size<DevicePixels>) -> Option<()> {
    if size.width.0 as u32 != WIDTH || size.height.0 as u32 != HEIGHT {
        return None;
    }
    for (pixel, source) in canvas.pixels_mut().zip(bgra.as_chunks::<4>().0) {
        let alpha = u32::from(source[3]);
        if alpha == 0 {
            continue;
        }
        for channel in 0..3 {
            let over = u32::from(source[2 - channel]) * alpha;
            let under = u32::from(pixel.0[channel]) * (255 - alpha);
            pixel.0[channel] = ((over + under) / 255) as u8;
        }
    }
    Some(())
}

fn card_svg(renderer: &SvgRenderer, card: &Card, initial: bool) -> String {
    let family = format!("'{}'", card.font);
    let measure = |text: &str, size: f32| {
        renderer
            .measure_text_width(
                text,
                &SvgTextFont {
                    family: &family,
                    size,
                    weight: "400",
                    style: "normal",
                },
            )
            .unwrap_or(text.chars().count() as f32 * size * FALLBACK_ADVANCE)
    };
    let (size, lines) = fit(&card.text, measure);
    let line_height = size * LINE_HEIGHT;
    let block = lines.len() as f32 * line_height + NAME_GAP + NAME_SIZE + HANDLE_GAP + HANDLE_SIZE;
    let top = (HEIGHT as f32 - block) / 2.0;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" font-family="{}" text-anchor="middle">"#,
        escape(&family)
    );
    if initial {
        svg.push_str(&format!(
            r##"<rect x="{PORTRAIT_X}" y="{PORTRAIT_Y}" width="{PORTRAIT_SIZE}" height="{PORTRAIT_SIZE}" fill="#{:06x}"/>"##,
            card.color
        ));
    }
    for (index, line) in lines.iter().enumerate() {
        svg.push_str(&format!(
            r##"<text x="{TEXT_CENTER_X}" y="{}" font-size="{size}" fill="#{:06x}" xml:space="preserve">{}</text>"##,
            top + size + index as f32 * line_height,
            theme::TEXT,
            escape(line)
        ));
    }
    let name_y = top + lines.len() as f32 * line_height + NAME_GAP + NAME_SIZE;
    svg.push_str(&format!(
        r##"<text x="{TEXT_CENTER_X}" y="{name_y}" font-size="{NAME_SIZE}" font-weight="600" fill="#{:06x}">{}</text><text x="{TEXT_CENTER_X}" y="{}" font-size="{HANDLE_SIZE}" fill="#{:06x}">{}</text></svg>"##,
        theme::TEXT_BRIGHT,
        escape(&card.name),
        name_y + HANDLE_GAP + HANDLE_SIZE,
        theme::MUTED,
        escape(&card.user_id)
    ));
    svg
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(MAX_LETTERS) {
        Some((end, _)) => format!("{}\u{2026}", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

fn pieces(word: &str) -> impl Iterator<Item = &str> {
    let mut rest = word;
    std::iter::from_fn(move || {
        let end = rest
            .char_indices()
            .nth(LONGEST_WORD)
            .map_or(rest.len(), |(end, _)| end);
        let (piece, after) = rest.split_at(end);
        rest = after;
        (!piece.is_empty()).then_some(piece)
    })
}

fn fit(text: &str, measure: impl Fn(&str, f32) -> f32) -> (f32, Vec<String>) {
    let mut fitted = (0.0, Vec::new());
    for size in QUOTE_SIZES {
        let lines = wrap(text, |line| measure(line, size));
        let fits = lines.len() <= MAX_LINES;
        fitted = (size, lines);
        if fits {
            return fitted;
        }
    }
    fitted.1.truncate(MAX_LINES);
    if let Some(last) = fitted.1.last_mut() {
        last.push('\u{2026}');
    }
    fitted
}

fn wrap(text: &str, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace().flat_map(pieces) {
            if line.is_empty() {
                line.push_str(word);
                continue;
            }
            let candidate = format!("{line} {word}");
            if measure(&candidate) <= TEXT_WIDTH {
                line = candidate;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
        }
        lines.push(line);
    }
    lines
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_characters(text: &str) -> f32 {
        text.chars().count() as f32 * 40.0
    }

    #[test]
    fn long_quotes_wrap_by_word_and_keep_paragraphs() {
        assert_eq!(
            wrap("one two three four five six\nseven", by_characters),
            ["one two three", "four five six", "seven"]
        );
    }

    #[test]
    fn long_words_break_and_long_messages_end() {
        assert_eq!(
            wrap(&"a".repeat(30), by_characters),
            ["a".repeat(24), "a".repeat(6)]
        );
        assert_eq!(shortened(&"b".repeat(700)).chars().count(), 601);
        assert_eq!(shortened("short"), "short");
    }

    #[test]
    fn quotes_too_long_for_every_size_end_with_an_ellipsis() {
        let text = vec!["word"; 200].join(" ");
        let (size, lines) = fit(&text, |line, size| line.chars().count() as f32 * size);
        assert_eq!(size, QUOTE_SIZES[QUOTE_SIZES.len() - 1]);
        assert_eq!(lines.len(), MAX_LINES);
        assert!(lines[MAX_LINES - 1].ends_with('\u{2026}'));
    }
}
