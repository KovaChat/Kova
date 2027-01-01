use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, ClipboardEntry, Context, ObjectFit, RenderImage, SharedString, div, prelude::*, rgb,
};
use image::{Frame, Rgba, RgbaImage};
use kova_core::{ScanFrame, SecurityCommand};

use crate::{
    files, theme,
    ui::{ButtonKind, button},
};

use super::ChatView;

const GAP: f32 = 8.0;
const PREVIEW_HEIGHT: f32 = 240.0;
const NO_PICTURE: &str = "There is no picture on the clipboard. Copy a picture of the code first.";

#[derive(Default)]
pub struct Scan {
    camera: bool,
    frame: Option<Arc<RenderImage>>,
    problem: Option<SharedString>,
}

fn picture(frame: &ScanFrame) -> Option<Arc<RenderImage>> {
    let expected = frame.width as usize * frame.height as usize;
    if frame.gray.len() != expected || expected == 0 {
        return None;
    }
    let image = RgbaImage::from_fn(frame.width, frame.height, |x, y| {
        let gray = frame.gray[y as usize * frame.width as usize + x as usize];
        Rgba([gray, gray, gray, u8::MAX])
    });
    Some(Arc::new(RenderImage::new([Frame::new(image)])))
}

impl ChatView {
    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        self.change_scan(|scan| *scan = Some(Scan::default()), cx);
    }

    pub fn stop_scan(&mut self, cx: &mut Context<Self>) {
        self.client.security(SecurityCommand::StopCamera);
        self.change_scan(|scan| *scan = None, cx);
    }

    fn change_scan(&mut self, change: impl FnOnce(&mut Option<Scan>), cx: &mut Context<Self>) {
        let Some(view) = self.verification.as_mut() else {
            return;
        };
        let shown = view.scan.as_ref().and_then(|scan| scan.frame.clone());
        change(&mut view.scan);
        let kept = view.scan.as_ref().and_then(|scan| scan.frame.as_ref());
        if let Some(shown) = shown
            && !kept.is_some_and(|kept| Arc::ptr_eq(kept, &shown))
        {
            cx.drop_image(shown, None);
        }
        cx.notify();
    }

    pub fn scan_frame(&mut self, frame: &ScanFrame, cx: &mut Context<Self>) {
        let Some(picture) = picture(frame) else {
            return;
        };
        self.change_scan(
            |scan| {
                if let Some(scan) = scan {
                    scan.frame = Some(picture);
                }
            },
            cx,
        );
    }

    fn scan_camera(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.verification.as_ref().map(|view| view.id().clone()) else {
            return;
        };
        self.client.security(SecurityCommand::ScanWithCamera(id));
        self.change_scan(
            |scan| {
                *scan = Some(Scan {
                    camera: true,
                    ..Scan::default()
                })
            },
            cx,
        );
    }

    fn scan_bytes(&mut self, bytes: Vec<u8>) {
        if let Some(view) = &self.verification {
            self.client.security(SecurityCommand::ScanImage {
                id: view.id().clone(),
                bytes,
            });
        }
    }

    fn scan_file(&mut self, cx: &mut Context<Self>) {
        files::pick_one("Scan", cx, |_, path, cx| {
            let read = cx.background_spawn(async move { kova_platform::fs::read(path) });
            cx.spawn(async move |this, cx| {
                let bytes = read.await;
                let _ = this.update(cx, |this, cx| match bytes {
                    Ok(bytes) => this.scan_bytes(bytes),
                    Err(error) => {
                        this.scan_problem(format!("Couldn't read the picture: {error}"), cx)
                    }
                });
            })
            .detach();
        });
    }

    fn scan_clipboard(&mut self, cx: &mut Context<Self>) {
        let item = cx.read_from_clipboard_async();
        cx.spawn(async move |this, cx| {
            let picture = item.await.ok().flatten().and_then(|item| {
                item.into_entries().find_map(|entry| match entry {
                    ClipboardEntry::Image(image) => Some(image.bytes),
                    _ => None,
                })
            });
            let _ = this.update(cx, |this, cx| match picture {
                Some(bytes) => this.scan_bytes(bytes),
                None => this.scan_problem(NO_PICTURE, cx),
            });
        })
        .detach();
    }

    pub fn scan_problem(&mut self, problem: impl Into<SharedString>, cx: &mut Context<Self>) {
        let problem = problem.into();
        self.change_scan(
            |scan| {
                if let Some(scan) = scan {
                    scan.camera = false;
                    scan.frame = None;
                    scan.problem = Some(problem);
                }
            },
            cx,
        );
    }
}

pub fn render(scan: &Scan, cx: &mut Context<ChatView>) -> AnyElement {
    let source = |id: &'static str, label: &'static str, kind: ButtonKind| button(id, label, kind);
    div()
        .flex()
        .flex_col()
        .gap(px(GAP * 2.0))
        .when(scan.camera, |this| {
            this.child(
                div()
                    .relative()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .h(px(PREVIEW_HEIGHT))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(theme::BACKGROUND))
                    .child(match &scan.frame {
                        Some(frame) => {
                            crate::ui::picture(frame.clone(), ObjectFit::Contain).into_any_element()
                        }
                        None => div()
                            .text_color(rgb(theme::MUTED))
                            .child("Starting the camera")
                            .into_any_element(),
                    }),
            )
        })
        .children(scan.problem.clone().map(|problem| {
            div()
                .whitespace_normal()
                .text_color(rgb(theme::ERROR))
                .child(problem)
        }))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(GAP))
                .when(!scan.camera, |this| {
                    this.child(
                        source("scan-camera", "Use the camera", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| this.scan_camera(cx))),
                    )
                })
                .child(
                    source("scan-file", "Choose a picture", ButtonKind::Plain)
                        .on_click(cx.listener(|this, _, _, cx| this.scan_file(cx))),
                )
                .child(
                    source("scan-clipboard", "Paste a picture", ButtonKind::Plain)
                        .on_click(cx.listener(|this, _, _, cx| this.scan_clipboard(cx))),
                ),
        )
        .child(
            div().flex().justify_end().child(
                source("scan-back", "Back", ButtonKind::Quiet)
                    .on_click(cx.listener(|this, _, _, cx| this.stop_scan(cx))),
            ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_with_the_wrong_size_are_skipped() {
        let frame = |width, height, length| ScanFrame {
            width,
            height,
            gray: vec![7; length].into(),
        };
        assert!(picture(&frame(4, 2, 8)).is_some());
        assert!(picture(&frame(4, 2, 7)).is_none());
        assert!(picture(&frame(0, 0, 0)).is_none());
    }
}
