use std::{path::Path, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, ExternalPaths, Image, ImageFormat, ObjectFit, SharedString, div,
    prelude::*, rgb,
};
use kova_core::{MediaDetails, PersonalData, PickedFile, UploadSource, one_line, personal_data};

use crate::{
    files::{self, Pick},
    icons,
    input::{PastedFile, PastedFiles},
    multimedia, theme,
    ui::{picture, tooltip},
};

use super::{ChatView, media::size_label, media_cache::image_format, thread::Thread};

const CARD_SIZE: f32 = 120.0;
const CARD_GAP: f32 = 8.0;
const CARD_PADDING: f32 = 6.0;
const PREVIEW_LIMIT_BYTES: u64 = 20 * 1024 * 1024;
const PREVIEW_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
const VIDEO_EXTENSIONS: [&str; 4] = ["mp4", "webm", "mkv", "mov"];

pub struct Pending {
    id: u64,
    source: Option<UploadSource>,
    details: Option<MediaDetails>,
    personal_data: Option<PersonalData>,
    probing: bool,
    name: SharedString,
    size: SharedString,
    preview: Option<Arc<Image>>,
}

#[derive(Clone, Copy)]
pub struct PersonalFiles {
    pub data: PersonalData,
    pub count: usize,
}

impl PersonalFiles {
    pub fn sum(files: impl Iterator<Item = Option<PersonalData>>) -> Option<Self> {
        files
            .flatten()
            .map(|data| Self { data, count: 1 })
            .reduce(|one, other| Self {
                data: one.data.with(other.data),
                count: one.count + other.count,
            })
    }
}

impl ChatView {
    pub fn attach(&mut self, cx: &mut Context<Self>) {
        if self.open_room.is_none() || !self.may_write() {
            return;
        }
        files::pick(Pick::Files, "Send", cx, |this, paths, cx| {
            for path in paths {
                this.add_pending(UploadSource::Path(path), cx);
            }
        });
    }

    pub fn paste_files(&mut self, files: &PastedFiles, cx: &mut Context<Self>) {
        if self.open_room.is_none() || !self.may_write() {
            return;
        }
        for (index, file) in files.0.iter().enumerate() {
            let source = match file {
                PastedFile::Path(path) if kova_platform::fs::is_file(path) => {
                    UploadSource::Path(path.clone())
                }
                PastedFile::Path(_) => continue,
                PastedFile::Image(image) => UploadSource::Data {
                    bytes: image.bytes().to_vec(),
                    name: format!("pasted-{index}.{}", extension(image.format())),
                },
            };
            self.add_pending(source, cx);
        }
    }

    pub fn drop_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if self.open_room.is_none() || !self.may_write() {
            return;
        }
        for path in paths.paths() {
            if kova_platform::fs::is_file(path) {
                self.add_pending(UploadSource::Path(path.clone()), cx);
            }
        }
    }

    pub fn add_pending(&mut self, source: UploadSource, cx: &mut Context<Self>) {
        self.pending_counter += 1;
        let id = self.pending_counter;
        let (name, size, preview, path) = match &source {
            UploadSource::Path(path) => (
                file_name(path),
                size_label(
                    kova_platform::fs::metadata(path)
                        .ok()
                        .map(|meta| meta.len()),
                ),
                None,
                previewable(path).then(|| path.clone()),
            ),
            UploadSource::Data { bytes, name } => (
                SharedString::from(name.clone()),
                size_label(Some(bytes.len() as u64)),
                decode(bytes.clone()),
                None,
            ),
        };
        let video = match &source {
            UploadSource::Path(path) if has_extension(path, &VIDEO_EXTENSIONS) => {
                Some(path.clone())
            }
            _ => None,
        };
        let checked = source.clone();
        self.pending.push(Pending {
            id,
            source: Some(source),
            details: None,
            personal_data: None,
            probing: true,
            name,
            size,
            preview,
        });
        if let Some(path) = path {
            let task = cx.background_spawn(async move { kova_platform::fs::read(path).ok() });
            cx.spawn(async move |this, cx| {
                let preview = task.await.and_then(decode);
                let _ = this.update(cx, |this, cx| {
                    if let Some(pending) = this.pending_file(id) {
                        pending.preview = preview;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        let personal_data = cx.background_spawn(async move { personal_data(&checked) });
        let details = video.map(|path| multimedia::probe_video(path, cx));
        cx.spawn(async move |this, cx| {
            let personal_data = personal_data.await;
            let details = match details {
                Some(details) => details.await,
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                if let Some(pending) = this.pending_file(id) {
                    pending.personal_data = personal_data;
                    pending.details = details;
                    pending.probing = false;
                    cx.notify();
                }
            });
        })
        .detach();
        self.refocus_composer = true;
        cx.notify();
    }

    pub fn remove_pending(&mut self, id: u64, cx: &mut Context<Self>) {
        self.pending.retain(|pending| pending.id != id);
        cx.notify();
    }

    fn pending_file(&mut self, id: u64) -> Option<&mut Pending> {
        let in_thread = self.thread.iter_mut().flat_map(Thread::pending);
        self.pending
            .iter_mut()
            .chain(in_thread)
            .chain(self.parked_files.values_mut().flatten())
            .find(|pending| pending.id == id)
    }

    pub fn park_attachments(&mut self) {
        if let Some(room) = self
            .open_room
            .as_ref()
            .filter(|_| !self.composing_in_thread())
        {
            if !self.pending.is_empty() {
                self.parked_files
                    .insert(room.id.clone(), std::mem::take(&mut self.pending));
            }
            if let Some(dock) = self.dock.take() {
                self.parked_docks.insert(room.id.clone(), dock);
            }
        }
    }

    pub fn is_probing(&self) -> bool {
        self.pending.iter().any(|pending| pending.probing)
    }

    pub fn pending_personal_data(&self) -> Option<PersonalFiles> {
        PersonalFiles::sum(self.pending.iter().map(|pending| pending.personal_data))
    }

    pub fn take_pending(&mut self) -> Vec<PickedFile> {
        std::mem::take(&mut self.pending)
            .into_iter()
            .filter_map(|pending| {
                Some(PickedFile {
                    source: pending.source?,
                    details: pending.details,
                })
            })
            .collect()
    }

    pub fn render_pending(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.pending.is_empty() {
            return None;
        }
        Some(
            div()
                .id("pending-attachments")
                .flex()
                .gap(px(CARD_GAP))
                .pb(px(CARD_GAP))
                .overflow_x_scroll()
                .children(self.pending.iter().map(|pending| {
                    let id = pending.id;
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w(px(CARD_SIZE))
                        .p(px(CARD_PADDING))
                        .gap(px(CARD_PADDING / 2.0))
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::FIELD))
                        .child(
                            div()
                                .relative()
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(px(CARD_SIZE - 3.0 * CARD_PADDING * 2.0))
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .child(match &pending.preview {
                                    Some(image) => picture(image.clone(), ObjectFit::Contain)
                                        .into_any_element(),
                                    None => div().child(icons::FILE).into_any_element(),
                                }),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::TEXT))
                                .child(pending.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::MUTED))
                                .child(pending.size.clone()),
                        )
                        .child(
                            div()
                                .id(("remove-pending", id))
                                .absolute()
                                .top(px(CARD_PADDING / 2.0))
                                .right(px(CARD_PADDING / 2.0))
                                .px(px(CARD_PADDING / 2.0))
                                .rounded(px(theme::RADIUS))
                                .bg(rgb(theme::SELECTED))
                                .text_color(rgb(theme::TEXT_SECONDARY))
                                .cursor_pointer()
                                .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                                .tooltip(tooltip("Remove"))
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.remove_pending(id, cx)),
                                )
                                .child(icons::CLOSE),
                        )
                }))
                .into_any_element(),
        )
    }
}

fn file_name(path: &Path) -> SharedString {
    path.file_name()
        .map(|name| one_line(&name.to_string_lossy()))
        .unwrap_or_default()
        .into()
}

fn previewable(path: &Path) -> bool {
    has_extension(path, &PREVIEW_EXTENSIONS)
        && kova_platform::fs::metadata(path).is_ok_and(|meta| meta.len() <= PREVIEW_LIMIT_BYTES)
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    extensions.contains(&extension.as_str())
}

fn decode(bytes: Vec<u8>) -> Option<Arc<Image>> {
    image_format(&bytes).map(|format| Arc::new(Image::from_bytes(format, bytes)))
}

fn extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Gif => "gif",
        ImageFormat::Webp => "webp",
        _ => "png",
    }
}
