use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{AnyElement, Context, ObjectFit, RenderImage, SharedString, div, img, prelude::*, rgb};
use kith_core::MediaRef;

use crate::{
    files, icons,
    settings::Settings,
    theme,
    ui::{picture, tooltip},
};

use super::media_cache::MediaState;
use super::{ChatView, player::Spot, thread::THREAD_ROWS};

const LOAD_FAILED: &str = "Couldn't load this image. Click to try again.";
const MIN_SIDE: f32 = 32.0;
const MAX_WIDTH: f32 = 400.0;
const MAX_WIDTH_IN_THREAD: f32 = 243.0;
const STAR_SIZE: f32 = 24.0;
const STAR_INSET: f32 = 6.0;
pub const GIF_GROUP: &str = "gif";
const MAX_HEIGHT: f32 = 320.0;
const FALLBACK_WIDTH: f32 = 320.0;
const FALLBACK_HEIGHT: f32 = 240.0;
const FILE_TOP: f32 = 5.0;
const FILE_GAP: f32 = 14.0;
const FILE_PADDING_Y: f32 = 6.0;
const FILE_SIZE_TEXT: f32 = 11.0;
const CARD_PADDING: f32 = 10.0;
const WHOLE_FROM: f64 = 10.0;
const KILOBYTE: f64 = 1024.0;
pub(super) const BLUR_SIZE: u32 = 32;
const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];

impl ChatView {
    pub fn save(&mut self, media: MediaRef, name: SharedString, cx: &mut Context<Self>) {
        let directory = dirs::download_dir().unwrap_or_else(|| PathBuf::from("."));
        files::save_as(&directory, &name, cx, move |this, path| {
            this.downloads.insert(media.key.clone(), 0);
            this.client.save_media(media, path)
        });
    }
}

pub fn render_image(
    view: &ChatView,
    media: &MediaRef,
    size: Option<(u32, u32)>,
    animated: bool,
    spot: Spot,
    max_width: f32,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let star = {
        let gifs = view.gifs.read(cx);
        let favorited = gifs.is_favorite(&media.key);
        let local = gifs.is_on_this_device_only(&media.key);
        let (gifs, media, key) = (view.gifs.clone(), media.clone(), media.key.clone());
        favorite_star(favorited, local, move |cx| {
            gifs.update(cx, |gifs, _| {
                if favorited {
                    gifs.set_favorite(unknown_gif(key.clone()), false);
                } else {
                    gifs.favorite_media(media.clone(), size);
                }
            })
        })
    };
    let plays = animated && cx.global::<Settings>().animate_gifs;
    let (width, height) = fit(size, max_width);
    let media_for_click = media.clone();
    let frame = div()
        .id("image")
        .group(GIF_GROUP)
        .relative()
        .flex_none()
        .overflow_hidden()
        .max_w_full()
        .w(px(width))
        .h(px(height))
        .mt(px(4.0))
        .rounded(px(theme::RADIUS));
    if let Some(thumbnail) = view
        .viewer
        .as_ref()
        .and_then(|viewer| viewer.thumbnail_at(&spot))
    {
        return frame.child(thumbnail).into_any_element();
    }
    let frame = frame
        .bg(rgb(theme::SURFACE))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_viewer(media_for_click.clone(), size, Some(spot.clone()), None, cx)
        }));
    let state = view.media.get(&media.key, !animated);
    match state {
        Some(MediaState::Ready(image)) => {
            let image = picture(image.clone(), ObjectFit::Contain).rounded(px(theme::RADIUS));
            frame
                .child(if plays {
                    image.id("animation").into_any_element()
                } else {
                    image.into_any_element()
                })
                .child(star)
                .into_any_element()
        }
        Some(MediaState::Failed) => frame
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(theme::ERROR))
            .tooltip(tooltip(LOAD_FAILED))
            .child(icons::ALERT)
            .into_any_element(),
        _ => frame
            .children(
                view.media
                    .blurs
                    .get(&media.key)
                    .map(|blur| render_blur(blur.clone(), width, height)),
            )
            .into_any_element(),
    }
}

fn render_blur(blur: Arc<RenderImage>, width: f32, height: f32) -> AnyElement {
    let (edge_x, edge_y) = (width / BLUR_SIZE as f32, height / BLUR_SIZE as f32);
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(
            img(blur)
                .absolute()
                .left(px(-edge_x))
                .top(px(-edge_y))
                .w(px(width + 2.0 * edge_x))
                .h(px(height + 2.0 * edge_y))
                .object_fit(ObjectFit::Fill),
        )
        .into_any_element()
}

pub fn favorite_star(
    favorited: bool,
    local: bool,
    toggle: impl Fn(&mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id("favorite-gif")
        .absolute()
        .top(px(STAR_INSET))
        .right(px(STAR_INSET))
        .size(px(STAR_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::BACKGROUND))
        .text_color(rgb(if favorited {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_SECONDARY
        }))
        .when(!favorited, |star| {
            star.invisible()
                .group_hover(GIF_GROUP, |style| style.visible())
        })
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .tooltip(tooltip(match (favorited, local) {
            (true, true) => "Favorite on this device only. It is gone when you log out.",
            (true, false) => "Remove from favorite GIFs",
            (false, _) => "Add to favorite GIFs",
        }))
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle(cx);
        })
        .child(if favorited {
            icons::STAR
        } else {
            icons::STAR_OUTLINE
        })
        .into_any_element()
}

pub fn unknown_gif(url: Arc<str>) -> kith_core::Gif {
    kith_core::Gif {
        src: url.clone(),
        url,
        width: 0,
        height: 0,
        klipy_slug: None,
        unavailable: false,
        encrypted: None,
    }
}

pub fn render_file(
    view: &ChatView,
    media: &MediaRef,
    name: &SharedString,
    size: &SharedString,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let note: SharedString = match view.downloads.get(&media.key) {
        Some(percent) => format!("Saving {percent}%").into(),
        None => size.clone(),
    };
    let media = media.clone();
    let save_name = name.clone();
    div()
        .flex()
        .mt(px(FILE_TOP))
        .child(
            div()
                .id("file")
                .flex()
                .items_baseline()
                .gap(px(FILE_GAP))
                .max_w_full()
                .px(px(CARD_PADDING))
                .py(px(FILE_PADDING_Y))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .cursor_pointer()
                .tooltip(tooltip("Download"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(media.clone(), save_name.clone(), cx)
                }))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(theme::TEXT))
                        .underline()
                        .child(name.clone()),
                )
                .when(!note.is_empty(), |this| {
                    this.child(
                        div()
                            .flex_none()
                            .text_size(px(FILE_SIZE_TEXT))
                            .pb(theme::lift(FILE_SIZE_TEXT))
                            .text_color(rgb(theme::MUTED))
                            .child(note),
                    )
                }),
        )
        .into_any_element()
}

pub fn size_label(size: Option<u64>) -> SharedString {
    let Some(size) = size else {
        return SharedString::default();
    };
    let mut value = size as f64;
    let mut unit = 0;
    while value >= KILOBYTE && unit < UNITS.len() - 1 {
        value /= KILOBYTE;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} {}", UNITS[0]).into()
    } else if value >= WHOLE_FROM {
        format!("{value:.0} {}", UNITS[unit]).into()
    } else {
        format!("{value:.1} {}", UNITS[unit]).into()
    }
}

pub fn max_width(index: usize) -> f32 {
    if index >= THREAD_ROWS {
        MAX_WIDTH_IN_THREAD
    } else {
        MAX_WIDTH
    }
}

pub(super) fn fit(size: Option<(u32, u32)>, max_width: f32) -> (f32, f32) {
    let Some((width, height)) = size.filter(|(width, height)| *width > 0 && *height > 0) else {
        return (FALLBACK_WIDTH.min(max_width), FALLBACK_HEIGHT);
    };
    let (width, height) = (width as f32, height as f32);
    let scale = (max_width / width).min(MAX_HEIGHT / height).min(1.0);
    (
        (width * scale).max(MIN_SIDE),
        (height * scale).max(MIN_SIDE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_shrink_to_fit_and_keep_their_ratio() {
        assert_eq!(fit(Some((800, 400)), MAX_WIDTH), (400.0, 200.0));
        assert_eq!(fit(Some((800, 400)), 200.0), (200.0, 100.0));
        assert_eq!(fit(Some((100, 50)), MAX_WIDTH), (100.0, 50.0));
        assert_eq!(
            fit(Some((0, 50)), MAX_WIDTH),
            (FALLBACK_WIDTH, FALLBACK_HEIGHT)
        );
        assert_eq!(fit(None, MAX_WIDTH), (FALLBACK_WIDTH, FALLBACK_HEIGHT));
    }

    #[test]
    fn any_announced_size_gives_a_box_that_fits_the_timeline() {
        for (width, height) in [
            (1, 1),
            (1, u32::MAX),
            (u32::MAX, 1),
            (u32::MAX, u32::MAX),
            (10_000, 3),
            (0, 0),
            (7, 0),
        ] {
            let (box_width, box_height) = fit(Some((width, height)), MAX_WIDTH);
            assert!(
                (MIN_SIDE..=MAX_WIDTH).contains(&box_width)
                    && (MIN_SIDE..=MAX_HEIGHT).contains(&box_height),
                "{width} x {height} gave {box_width} x {box_height}"
            );
        }
    }

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(size_label(Some(512)).as_ref(), "512 B");
        assert_eq!(size_label(Some(1536)).as_ref(), "1.5 KB");
        assert_eq!(size_label(Some(5 * 1024 * 1024)).as_ref(), "5.0 MB");
        assert_eq!(size_label(None).as_ref(), "");
    }
}
