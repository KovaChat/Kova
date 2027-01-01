use crate::zoom::px;
use gpui::{AnyElement, ClipboardItem, Context, div, prelude::*, rgb};
use kova_core::{GifCommand, GifEvent, MAX_TILE_SIZE, MIN_TILE_SIZE};

use crate::{files, gifs::import_summary, theme, ui::drag_slider};

use super::{
    controls::{Page, button, danger_button, group, page, row},
    pages::FIELD_WIDTH,
    prompt::Ask,
    view::SettingsView,
};

const GAP: f32 = 8.0;
const NUMBER_WIDTH: f32 = 16.0;
const SIZE_WIDTH: f32 = 48.0;
const SIZE_STEP: u16 = 10;
const EXPORT_SCRIPT: &str = include_str!("discord-export.js");
const IMPORT_STEPS: [&str; 5] = [
    "Open Discord with Vencord installed and press Ctrl+Shift+I, then open the Console tab.",
    "Click Copy export script, paste it into the console and press Enter. If the console blocks pasting, type allow pasting first.",
    "Save discord-gifs.json when Discord asks. If no file appears, the export is on your clipboard, so save it as discord-gifs.json yourself.",
    "Click Choose file and pick discord-gifs.json within a day, before the Discord links in it expire.",
    "Wait for the import to finish. Each GIF is uploaded once and shared by every account on this computer.",
];

impl SettingsView {
    pub fn gif_event(&mut self, event: &GifEvent, cx: &mut Context<Self>) {
        match event {
            GifEvent::Library(library) if !self.tile_slider.is_dragging() => {
                self.tile_size = library.tile_size;
            }
            GifEvent::ImportProgress { done, total } => {
                self.status = Some(format!("Importing {done} of {total}.").into());
            }
            GifEvent::Imported(result) => {
                self.gif_import_open = false;
                self.status = Some(match result {
                    Ok(report) => import_summary(report).into(),
                    Err(error) => error.to_string().into(),
                });
            }
            _ => return,
        }
        cx.notify();
    }

    pub(super) fn render_gifs(&self, cx: &mut Context<Self>) -> Page {
        page(
            "GIFs",
            "Search and send GIFs from Klipy, and keep your own library.",
            vec![
                group("Look", vec![self.render_tile_size(cx)]),
                group("Your library", self.render_library(cx)),
                self.render_klipy(cx),
            ],
        )
    }

    fn render_klipy(&self, cx: &mut Context<Self>) -> AnyElement {
        group(
            "Klipy",
            vec![
                row(
                    "API key",
                    concat!(
                        "Needed for Klipy search and trending. Get a free key at partner.klipy.com. It is kept in your ",
                        keyring!(),
                        "."
                    ),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .child(div().w(px(FIELD_WIDTH)).child(self.klipy.clone()))
                        .child(button(
                            "save-klipy",
                            "Save",
                            true,
                            Box::new(|this, _, window, cx| {
                                let key = this.klipy.read(cx).text().trim().to_string();
                                if key.is_empty() {
                                    this.status = Some("Paste a Klipy API key first.".into());
                                } else {
                                    this.client.set_klipy_key(Some(key));
                                    this.klipy.update(cx, |input, cx| input.clear(window, cx));
                                    this.status = Some("Klipy key saved.".into());
                                }
                                cx.notify();
                            }),
                            cx,
                        ))
                        .into_any_element(),
                ),
                row(
                    "Remove the key",
                    "Klipy search stops working until you add a key again. Your GIF library stays.",
                    danger_button(
                        "remove-klipy",
                        "Remove",
                        Box::new(|this, _, _, cx| {
                            this.client.set_klipy_key(None);
                            this.status = Some("Klipy key removed.".into());
                            cx.notify();
                        }),
                        cx,
                    ),
                ),
            ],
        )
    }

    fn render_tile_size(&self, cx: &mut Context<Self>) -> AnyElement {
        let range = f32::from(MAX_TILE_SIZE - MIN_TILE_SIZE);
        let fraction = f32::from(self.tile_size.saturating_sub(MIN_TILE_SIZE)) / range;
        let (view, settled) = (cx.entity().downgrade(), cx.entity().downgrade());
        let slider = drag_slider(
            "gif-size",
            fraction,
            &self.tile_slider,
            move |fraction, cx| {
                let steps = (fraction * range / f32::from(SIZE_STEP)).round() as u16;
                let _ = view.update(cx, |this, cx| {
                    this.tile_size = MIN_TILE_SIZE + steps * SIZE_STEP;
                    cx.notify();
                });
            },
            move |cx| {
                let _ = settled.update(cx, |this, _| {
                    this.client.gifs(GifCommand::SetTileSize(this.tile_size));
                });
            },
        );
        row(
            "Size of the previews",
            "How big GIFs are while you pick one.",
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(div().w(px(FIELD_WIDTH)).child(slider))
                .child(
                    div()
                        .flex_none()
                        .w(px(SIZE_WIDTH))
                        .text_color(rgb(theme::MUTED))
                        .child(format!("{} px", self.tile_size)),
                )
                .into_any_element(),
        )
    }

    fn render_library(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let open = self.gif_import_open;
        let mut rows = vec![row(
            "Import from Discord",
            "Takes over your favorite GIFs. You need Discord on a computer with Vencord.",
            button(
                "gif-import",
                if open { "Close" } else { "Import" },
                false,
                Box::new(move |this, _, _, cx| {
                    this.gif_import_open = !open;
                    cx.notify();
                }),
                cx,
            ),
        )];
        if open {
            rows.push(render_import(cx));
        }
        rows.push(row(
            "Delete all GIFs",
            "Removes all favorites, tags and recent GIFs.",
            danger_button(
                "gif-delete-all",
                "Delete",
                Box::new(|this, _, window, cx| this.ask(Ask::DeleteGifs, window, cx)),
                cx,
            ),
        ));
        rows
    }
}

fn render_import(cx: &mut Context<SettingsView>) -> AnyElement {
    let steps = IMPORT_STEPS.iter().enumerate().map(|(index, step)| {
        div()
            .flex()
            .gap(px(GAP))
            .child(
                div()
                    .flex_none()
                    .w(px(NUMBER_WIDTH))
                    .text_color(rgb(theme::MUTED))
                    .child(format!("{}.", index + 1)),
            )
            .child(div().flex_1().min_w_0().whitespace_normal().child(*step))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .p(px(GAP * 2.0))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::SURFACE))
        .children(steps)
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(GAP))
                .child(button(
                    "gif-copy-script",
                    "Copy export script",
                    false,
                    Box::new(|this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(EXPORT_SCRIPT.into()));
                        this.status = Some("Copied the export script.".into());
                        cx.notify();
                    }),
                    cx,
                ))
                .child(button(
                    "gif-choose-file",
                    "Choose file",
                    true,
                    Box::new(|_, _, _, cx| {
                        files::pick_one("Import", cx, |this: &mut SettingsView, path, cx| {
                            this.client.gifs(GifCommand::Import(path));
                            this.status = Some("Importing GIFs.".into());
                            cx.notify();
                        });
                    }),
                    cx,
                )),
        )
        .into_any_element()
}
