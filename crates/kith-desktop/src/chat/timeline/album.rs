use std::ops::Range;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, ObjectFit, SharedString, Window, div,
    prelude::*, rgb,
};
use kith_core::{AlbumPart, MediaVisibility, SendState};

use crate::{
    chat::{
        ChatView, media,
        media_cache::MediaState,
        player::{self, Spot},
        slides::{Slide, SlideMedia},
        thread::THREAD_ROWS,
    },
    icons, theme,
    ui::{ButtonKind, button, icon_button, picture},
};

use super::{
    Content, MessageRow, Row,
    actions::render_reactions,
    content::{reader, render_footer},
    message::thread_summary,
    rich,
    row::{GalleryFile, GalleryRow},
};

const GAP: f32 = 4.0;
const TOP: f32 = 4.0;
const INSET: f32 = 6.0;
const MOST_TILES: usize = 5;
const PLAY_SIZE: f32 = 32.0;
const MORE_SHADE: f32 = 0.6;
const THIRDS: f32 = 3.0;
const ROW_SHAPE: f32 = 0.75;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

struct Tile<'a> {
    index: usize,
    row: &'a MessageRow,
    slide: Slide,
}

// The size only depends on the number of pictures, so nothing moves while they load.
fn places(count: usize, width: f32) -> Vec<Place> {
    let line = |top: f32, columns: usize, height: f32| {
        let wide = (width - GAP * (columns - 1) as f32) / columns as f32;
        (0..columns).map(move |column| Place {
            left: (wide + GAP) * column as f32,
            top,
            width: wide,
            height,
        })
    };
    let half = (width - GAP) / 2.0;
    match count {
        0 => Vec::new(),
        1 => line(0.0, 1, width * ROW_SHAPE).collect(),
        2 => line(0.0, 2, half).collect(),
        3 => {
            let big = (width - GAP) * 2.0 / THIRDS;
            let small = width - GAP - big;
            let height = (big - GAP) / 2.0;
            let right = |top| Place {
                left: big + GAP,
                top,
                width: small,
                height,
            };
            let left = Place {
                left: 0.0,
                top: 0.0,
                width: big,
                height: big,
            };
            vec![left, right(0.0), right(height + GAP)]
        }
        4 => {
            let height = half * ROW_SHAPE;
            let second = line(height + GAP, 2, height);
            line(0.0, 2, height).chain(second).collect()
        }
        _ => {
            let height = half * ROW_SHAPE;
            let third = (width - 2.0 * GAP) / THIRDS;
            let second = line(height + GAP, 3, third);
            line(0.0, 2, height).chain(second).collect()
        }
    }
}

fn members(rows: &[Row], first: usize) -> Vec<(usize, &MessageRow)> {
    let mut found = Vec::new();
    for (index, row) in rows.iter().enumerate().skip(first) {
        match row {
            Row::Message(message) if message.album.is_some() => {
                found.push((index, &**message));
                if message.album == Some(AlbumPart::Last) {
                    break;
                }
            }
            Row::Message(message) if message.deleted => {}
            Row::Hidden => {}
            _ => break,
        }
    }
    found
}

pub fn head(rows: &[Row], index: usize) -> usize {
    let part = |index: usize| match rows.get(index) {
        Some(Row::Message(row)) => row.album,
        _ => None,
    };
    if !matches!(part(index), Some(AlbumPart::Middle | AlbumPart::Last)) {
        return index;
    }
    (0..index)
        .rev()
        .find(|index| part(*index) == Some(AlbumPart::First))
        .unwrap_or(index)
}

pub fn heads(rows: &[Row], changed: Range<usize>) -> Vec<usize> {
    let around = changed.start.saturating_sub(1)..(changed.end + 1).min(rows.len());
    let mut heads: Vec<usize> = around
        .filter(|index| matches!(&rows[*index], Row::Message(row) if row.album.is_some()))
        .map(|index| head(rows, index))
        .collect();
    heads.dedup();
    heads
}

pub fn last(view: &ChatView, index: usize) -> Option<(usize, &MessageRow)> {
    let (rows, base) = rows_of(view, index)?;
    let (last, row) = members(rows, index - base).pop()?;
    Some((base + last, row))
}

fn rows_of(view: &ChatView, index: usize) -> Option<(&[Row], usize)> {
    if index >= THREAD_ROWS {
        return Some((&view.thread.as_ref()?.rows, THREAD_ROWS));
    }
    Some((&view.rows, 0))
}

fn slide(row: &MessageRow, index: usize) -> Option<Slide> {
    let media = match &row.content {
        Content::Image {
            media,
            name,
            size,
            animated,
            ..
        } => SlideMedia::Picture {
            media: media.clone(),
            name: name.clone(),
            size: *size,
            animated: *animated,
        },
        Content::Video(video) => SlideMedia::Video(video.clone()),
        _ => return None,
    };
    Some(Slide {
        spot: Spot::new(&row.id, index),
        media,
    })
}

pub fn render(view: &ChatView, index: usize, cx: &mut Context<ChatView>) -> AnyElement {
    let Some((rows, base)) = rows_of(view, index) else {
        return div().into_any_element();
    };
    let members: Vec<(usize, &MessageRow)> = members(rows, index - base)
        .into_iter()
        .map(|(index, row)| (base + index, row))
        .collect();
    let tiles: Vec<Tile> = members
        .iter()
        .filter_map(|(index, row)| {
            Some(Tile {
                index: *index,
                row,
                slide: slide(row, *index)?,
            })
        })
        .collect();
    let captions: Vec<_> = members
        .iter()
        .enumerate()
        .filter_map(|(place, (index, row))| Some((place, *index, *row, row.caption.as_ref()?)))
        .collect();
    let numbered = captions.len() > 1;
    let hidden: Vec<_> = members
        .iter()
        .filter(|(_, row)| row.media == MediaVisibility::Hidden)
        .map(|(_, row)| row.id.clone())
        .collect();
    div()
        .flex()
        .flex_col()
        .child(grid(view, &tiles, media::max_width(index), cx))
        .when(!hidden.is_empty(), |this| {
            this.child(
                div().flex().pt(px(GAP)).child(
                    button(("show-all", index), "Show all", ButtonKind::Plain)
                        .tab_index(0)
                        .focus_visible(|style| style.underline())
                        .on_click(cx.listener(move |this, _, _, _| {
                            for id in &hidden {
                                this.show_media(id.clone(), true);
                            }
                        })),
                ),
            )
        })
        .children(captions.into_iter().map(|(place, index, row, caption)| {
            let number = numbered.then(|| format!("{}.", place + 1));
            div()
                .flex()
                .gap(px(INSET))
                .pt(px(GAP))
                .children(number.map(|number| {
                    div()
                        .flex_none()
                        .text_color(rgb(theme::MUTED))
                        .child(number)
                }))
                .child(div().min_w_0().child(rich::render(
                    caption,
                    theme::TEXT,
                    &reader(view, row, index, cx),
                    cx,
                )))
        }))
        .children(
            members
                .iter()
                .filter_map(|(index, row)| render_footer(view, row, *index, cx))
                .collect::<Vec<_>>(),
        )
        .children(
            members
                .iter()
                .filter_map(|(index, row)| thread_summary(view, row, *index, cx))
                .collect::<Vec<_>>(),
        )
        .into_any_element()
}

pub fn render_gallery(
    view: &ChatView,
    row: &MessageRow,
    gallery: &GalleryRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let tiles: Vec<Tile> = gallery
        .slides
        .iter()
        .map(|media| Tile {
            index,
            row,
            slide: Slide {
                spot: Spot::new(&row.id, index).item(media.item),
                media: media.media.clone(),
            },
        })
        .collect();
    let hidden =
        (row.media == MediaVisibility::Hidden && !tiles.is_empty()).then(|| row.id.clone());
    let files: Vec<AnyElement> = gallery
        .files
        .iter()
        .map(|file| match file {
            GalleryFile::Audio { item, audio } => {
                let spot = Spot::new(&row.id, index).item(*item);
                player::render_audio(view, audio, spot, cx)
            }
            GalleryFile::File { media, name, size } => {
                media::render_file(view, media, name, size, cx)
            }
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .when(!tiles.is_empty(), |this| {
            this.child(grid(view, &tiles, media::max_width(index), cx))
        })
        .when_some(hidden, |this, id| {
            this.child(
                div().flex().pt(px(GAP)).child(
                    button(("show-all", index), "Show all", ButtonKind::Plain)
                        .tab_index(0)
                        .focus_visible(|style| style.underline())
                        .on_click(
                            cx.listener(move |this, _, _, _| this.show_media(id.clone(), true)),
                        ),
                ),
            )
        })
        .children(files)
        .children(row.caption.as_ref().map(|caption| {
            div().pt(px(GAP)).child(rich::render(
                caption,
                theme::TEXT,
                &reader(view, row, index, cx),
                cx,
            ))
        }))
        .into_any_element()
}

fn grid(view: &ChatView, tiles: &[Tile], width: f32, cx: &mut Context<ChatView>) -> AnyElement {
    let shown = tiles.len().min(MOST_TILES);
    let places = places(shown, width);
    let height = places
        .iter()
        .map(|place| place.top + place.height)
        .fold(0.0, f32::max);
    let slides: Vec<Slide> = tiles
        .iter()
        .filter(|tile| tile.row.media != MediaVisibility::Hidden)
        .map(|tile| tile.slide.clone())
        .collect();
    let left_out = tiles.len() - shown;
    let drawn: Vec<AnyElement> = tiles
        .iter()
        .zip(places)
        .enumerate()
        .map(|(number, (tile, place))| {
            let more = (number + 1 == shown && left_out > 0).then_some(left_out);
            render_tile(view, tile, (number, place), more, &slides, cx)
        })
        .collect();
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .mt(px(TOP))
        .overflow_hidden()
        .children(drawn)
        .into_any_element()
}

fn render_tile(
    view: &ChatView,
    tile: &Tile,
    (number, place): (usize, Place),
    more: Option<usize>,
    slides: &[Slide],
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let (index, row) = (tile.index, tile.row);
    let hidden = row.media == MediaVisibility::Hidden;
    let group = SharedString::from(format!("tile-{index}-{number}"));
    let failed = row.state == SendState::Failed;
    let marked = view.is_target(&row.id) || view.marks.highlighted(&row.id) > 0.0;
    let at = slides
        .iter()
        .position(|slide| slide.spot == tile.slide.spot)
        .unwrap_or_default();
    let (slides, id) = (slides.to_vec(), row.id.clone());
    let open = move |this: &mut ChatView, window: &mut Window, cx: &mut Context<ChatView>| {
        if hidden {
            this.show_media(id.clone(), true);
        } else {
            this.open_slides(slides.clone(), at, window, cx);
        }
    };
    div()
        .id(group.clone())
        .group(group.clone())
        .absolute()
        .left(px(place.left))
        .top(px(place.top))
        .w(px(place.width))
        .h(px(place.height))
        .overflow_hidden()
        .rounded(px(theme::RADIUS))
        .bg(rgb(if hidden { theme::FIELD } else { theme::SURFACE }))
        .when(marked, |this| {
            this.border_2().border_color(rgb(theme::ACCENT))
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, window, cx| open(this, window, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.open_message_menu(index, event.position, window, cx);
            }),
        )
        .when(!hidden, |this| this.child(preview(view, tile)))
        .when(hidden && more.is_none(), |this| {
            this.child(placeholder(&tile.slide.media))
        })
        .when_some(more, |this, more| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(theme::RADIUS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(theme::BACKGROUND).alpha(MORE_SHADE))
                    .text_size(px(theme::TITLE_TEXT_SIZE))
                    .text_color(rgb(theme::TEXT_BRIGHT))
                    .child(format!("+{more}")),
            )
        })
        .when(failed, |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(INSET))
                    .left(px(INSET))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(theme::BACKGROUND))
                    .text_color(rgb(theme::ERROR))
                    .child(icons::ALERT_CIRCLE),
            )
        })
        .when(!matches!(row.content, Content::Gallery(_)), |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(INSET))
                    .right(px(INSET))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(theme::BACKGROUND))
                    .invisible()
                    .group_hover(group, |style| style.visible())
                    .child(
                        icon_button(("tile-more", index), icons::MORE, "More").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_message_menu(index, event.position, window, cx);
                            }),
                        ),
                    ),
            )
            .when(!row.reactions.is_empty(), |this| {
                this.child(
                    div()
                        .absolute()
                        .left(px(INSET))
                        .right(px(INSET))
                        .bottom(px(INSET))
                        .child(render_reactions(view, &row.reactions, index, cx)),
                )
            })
        })
        .into_any_element()
}

fn preview(view: &ChatView, tile: &Tile) -> AnyElement {
    let (media, thumbnail) = match &tile.slide.media {
        SlideMedia::Picture {
            media, animated, ..
        } => (Some(media), !animated),
        SlideMedia::Video(video) => (video.poster.as_ref(), true),
    };
    let state = media.and_then(|media| view.media.get(&media.key, thumbnail));
    let blur = media.and_then(|media| view.media.blurs.get(&media.key));
    let is_video = matches!(tile.slide.media, SlideMedia::Video(_));
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .children(match state {
            Some(MediaState::Ready(image)) => Some(
                picture(image.clone(), ObjectFit::Cover)
                    .rounded(px(theme::RADIUS))
                    .into_any_element(),
            ),
            Some(MediaState::Failed) => Some(
                div()
                    .text_color(rgb(theme::ERROR))
                    .child(icons::ALERT)
                    .into_any_element(),
            ),
            _ => blur.map(|blur| {
                picture(blur.clone(), ObjectFit::Fill)
                    .rounded(px(theme::RADIUS))
                    .into_any_element()
            }),
        })
        .when(is_video, |this| {
            this.child(
                div()
                    .relative()
                    .size(px(PLAY_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(theme::PANEL_RADIUS))
                    .bg(rgb(theme::SURFACE))
                    .text_color(rgb(theme::TEXT))
                    .child(icons::PLAY),
            )
        })
        .into_any_element()
}

fn placeholder(media: &SlideMedia) -> AnyElement {
    let (icon, label) = match media {
        SlideMedia::Picture { .. } => (icons::IMAGE, "Show picture"),
        SlideMedia::Video(_) => (icons::VIDEO, "Show video"),
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(GAP))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(icon)
        .child(label)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_the_width_without_overlapping() {
        for width in [243.0, 400.0] {
            for count in 1..=MOST_TILES {
                let places = places(count, width);
                assert_eq!(places.len(), count);
                let right = |place: &Place| place.left + place.width;
                let bottom = |place: &Place| place.top + place.height;
                let widest = places.iter().map(right).fold(0.0, f32::max);
                assert!((widest - width).abs() < 0.01, "{count}");
                for (index, one) in places.iter().enumerate() {
                    for other in &places[index + 1..] {
                        let apart = right(one) < other.left
                            || right(other) < one.left
                            || bottom(one) < other.top
                            || bottom(other) < one.top;
                        assert!(apart, "{count}: {one:?} {other:?}");
                    }
                }
            }
        }
    }
}
