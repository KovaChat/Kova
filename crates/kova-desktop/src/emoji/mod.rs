mod complete;
mod copy;
mod copy_view;
mod manager;
mod menu;
mod picker;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, App, BorrowAppContext, ElementId, Entity, Global, ObjectFit, RenderImage,
    SharedString, Window, div, prelude::*,
};
use image::{Frame, ImageFormat, imageops::FilterType};
use kova_core::{
    Client, EditReport, Emoji, EmojiCommand, EmojiEvent, EmojiPack, EmojiSettings, MediaRef,
    PackLibrary, RoomPacks, Sticker, StickerPack,
};

use crate::{
    avatar::cache::{Cache, State},
    gifs,
    settings::{OpenSettings, Settings},
    theme,
    ui::picture,
};

pub use copy::{CopyDialog, CopySource, open as copy_to_pack};
pub use manager::EmojiManager;
pub use menu::{EmojiMenu, open as open_menu, render as menu};

pub use complete::{
    CONTEXT as COMPLETE_CONTEXT, CompleteAccept, CompleteDismiss, CompleteNext, CompletePrevious,
    Completion,
};
pub use picker::{EmojiPicker, Picked, PickedSticker, PickerClosed};

const IMAGE_PIXELS: u32 = 96;
const ANIMATED_PIXELS: u32 = 64;
const BYTES_PER_PIXEL: usize = 4;
const UNICODE_SCALE: f32 = 0.8;

pub fn bind_keys(cx: &mut App) {
    copy::bind_keys(cx);
    menu::bind_keys(cx);
    complete::bind_keys(cx);
    picker::bind_keys(cx);
}

pub type Scope = Option<Arc<str>>;

pub struct EmojiStore {
    client: Rc<Client>,
    settings: Arc<EmojiSettings>,
    room: Option<Arc<str>>,
    packs: Option<Arc<RoomPacks>>,
    requested: bool,
    revision: u64,
    images: RefCell<Cache>,
    library: Option<(Scope, Arc<PackLibrary>)>,
    every_pack: Option<Arc<PackLibrary>>,
    menu: Option<EmojiMenu>,
    pack_revision: u64,
    progress: Option<(usize, usize)>,
    report: Option<Arc<EditReport>>,
    open_manager: bool,
    dialog: Option<Entity<CopyDialog>>,
}

impl Global for EmojiStore {}

impl EmojiStore {
    pub fn new(client: Rc<Client>) -> Self {
        Self {
            client,
            settings: Arc::default(),
            room: None,
            packs: None,
            requested: false,
            revision: 0,
            images: RefCell::default(),
            library: None,
            every_pack: None,
            menu: None,
            pack_revision: 0,
            progress: None,
            report: None,
            open_manager: false,
            dialog: None,
        }
    }

    pub fn settings(&self) -> &EmojiSettings {
        &self.settings
    }

    pub fn packs(&self) -> &[EmojiPack] {
        self.packs.as_ref().map_or(&[], |packs| &packs.packs)
    }

    pub fn stickers(&self) -> &[StickerPack] {
        self.packs.as_ref().map_or(&[], |packs| &packs.stickers)
    }

    pub fn sticker(&self, key: &str) -> Option<&Sticker> {
        self.stickers()
            .iter()
            .flat_map(|pack| &pack.stickers)
            .find(|sticker| &*sticker.emoji.key == key)
    }

    pub fn every_pack(&self) -> Option<&Arc<PackLibrary>> {
        self.every_pack.as_ref()
    }

    pub fn has_menu(&self) -> bool {
        self.menu.is_some()
    }

    pub fn library(&self, scope: &Scope) -> Option<&Arc<PackLibrary>> {
        if scope.is_none() {
            return self.every_pack.as_ref();
        }
        self.library
            .as_ref()
            .filter(|(loaded, _)| loaded == scope)
            .map(|(_, library)| library)
    }

    pub fn pack_revision(&self) -> u64 {
        self.pack_revision
    }

    pub fn progress(&self) -> Option<(usize, usize)> {
        self.progress
    }

    pub fn report(&self) -> Option<&Arc<EditReport>> {
        self.report.as_ref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn command(&self, command: EmojiCommand) {
        self.client.emoji(command);
    }

    pub fn set_room(&mut self, room: Option<Arc<str>>) {
        if self.room != room {
            self.room = room;
            self.packs = None;
            self.requested = false;
            self.revision += 1;
        }
    }

    pub fn ensure_packs(&mut self) {
        if let Some(room) = &self.room
            && !self.requested
        {
            self.requested = true;
            self.client.emoji(EmojiCommand::LoadPacks(room.clone()));
        }
    }

    pub fn shortcode_of(&self, key: &str) -> Option<Arc<str>> {
        self.packs()
            .iter()
            .flat_map(|pack| &pack.emoji)
            .chain(&self.settings.favorites)
            .chain(&self.settings.recent)
            .find(|emoji| &*emoji.key == key)
            .and_then(|emoji| emoji.shortcode.clone())
    }

    pub fn image(&self, media: &MediaRef) -> Option<Arc<RenderImage>> {
        self.cached(&media.key, || EmojiCommand::LoadImage(media.clone()))
    }

    pub fn file_image(&self, path: &Arc<str>) -> Option<Arc<RenderImage>> {
        self.cached(path, || EmojiCommand::LoadFile(path.clone()))
    }

    fn cached(
        &self,
        key: &Arc<str>,
        load: impl FnOnce() -> EmojiCommand,
    ) -> Option<Arc<RenderImage>> {
        let mut images = self.images.borrow_mut();
        match images.touch(key, IMAGE_PIXELS) {
            Some(State::Ready(image)) => Some(image.clone()),
            Some(State::Loading | State::Failed) => None,
            None => {
                images.start(key.clone(), IMAGE_PIXELS);
                self.client.emoji(load());
                None
            }
        }
    }
}

pub fn forget_failed_images(cx: &App) {
    cx.global::<EmojiStore>()
        .images
        .borrow_mut()
        .forget_failed();
}

pub fn open_manager(window: &mut Window, cx: &mut App) {
    cx.update_global::<EmojiStore, _>(|store, _| store.open_manager = true);
    window.dispatch_action(Box::new(OpenSettings), cx);
}

pub fn take_open_manager(cx: &mut App) -> bool {
    cx.global::<EmojiStore>().open_manager
        && cx.update_global::<EmojiStore, _>(|store, _| std::mem::take(&mut store.open_manager))
}

pub fn dialog(cx: &App) -> Option<Entity<CopyDialog>> {
    cx.global::<EmojiStore>().dialog.clone()
}

pub fn release(cx: &mut App) {
    cx.update_global::<EmojiStore, _>(|store, _| {
        store.images.take();
        store.dialog = None;
        store.library = None;
        store.every_pack = None;
        store.menu = None;
        store.open_manager = false;
    });
}

pub fn handle(event: EmojiEvent, window: Option<&mut Window>, cx: &mut App) {
    match event {
        EmojiEvent::Settings(settings) => cx.update_global::<EmojiStore, _>(|store, _| {
            store.settings = settings;
            store.revision += 1;
        }),
        EmojiEvent::Packs { room_id, packs } => cx.update_global::<EmojiStore, _>(|store, _| {
            if store.room.as_deref() == Some(&*room_id) {
                store.packs = Some(packs);
                store.revision += 1;
            }
        }),
        EmojiEvent::PacksChanged => cx.update_global::<EmojiStore, _>(|store, _| {
            store.pack_revision += 1;
            if store.requested {
                store.requested = false;
                store.ensure_packs();
            }
        }),
        EmojiEvent::Image { key, bytes } => {
            let decoded = cx.background_spawn(async move { decode(&bytes?, IMAGE_PIXELS) });
            cx.spawn(async move |cx| {
                let image = decoded.await;
                cx.update(|cx| {
                    let released = cx.update_global::<EmojiStore, _>(|store, _| {
                        store.images.borrow_mut().finish(key, IMAGE_PIXELS, image)
                    });
                    for image in released {
                        cx.drop_image(image, None);
                    }
                });
            })
            .detach();
        }
        EmojiEvent::Library { scope, library } => {
            cx.update_global::<EmojiStore, _>(|store, _| match scope {
                None => {
                    store.every_pack = Some(match &store.every_pack {
                        Some(known) if library.partial => Arc::new(known.with_personal(&library)),
                        _ => library,
                    })
                }
                scope => store.library = Some((scope, library)),
            })
        }
        EmojiEvent::Progress { done, total } => {
            cx.update_global::<EmojiStore, _>(|store, _| store.progress = Some((done, total)))
        }
        EmojiEvent::Edited(report) => {
            if let Some(window) = window {
                copy::edited(&report, window, cx);
            }
            cx.update_global::<EmojiStore, _>(|store, _| {
                store.progress = None;
                store.report = Some(report);
            });
        }
    }
}

pub fn render_emoji(emoji: &Emoji, size: f32, cx: &App) -> AnyElement {
    match &emoji.media {
        Some(media) => render_image(media, size, cx),
        None => div()
            .when_some(
                theme::EMOJI_FONT.filter(|_| theme::emoji_runs(&emoji.key).next().is_some()),
                |this, font| this.font_family(font),
            )
            .flex_none()
            .text_size(px(size * UNICODE_SCALE))
            .line_height(px(size))
            .child(SharedString::from(emoji.key.clone()))
            .into_any_element(),
    }
}

pub fn render_image(media: &MediaRef, size: f32, cx: &App) -> AnyElement {
    let frame = div()
        .relative()
        .flex_none()
        .overflow_hidden()
        .size(px(size));
    match cx.global::<EmojiStore>().image(media) {
        Some(image) => {
            let animated = image.frame_count() > 1 && cx.global::<Settings>().animate_gifs;
            let image = picture(image, ObjectFit::Contain);
            frame
                .child(if animated {
                    image
                        .id(ElementId::Name(media.key.clone().into()))
                        .into_any_element()
                } else {
                    image.into_any_element()
                })
                .into_any_element()
        }
        None => frame.into_any_element(),
    }
}

pub fn insert_text(emoji: &Emoji) -> String {
    match (&emoji.media, &emoji.shortcode) {
        (Some(_), Some(shortcode)) => format!(":{shortcode}: "),
        _ => emoji.key.to_string(),
    }
}

fn decode(bytes: &[u8], size: u32) -> Option<Arc<RenderImage>> {
    if matches!(
        image::guess_format(bytes),
        Ok(ImageFormat::Gif | ImageFormat::WebP)
    ) {
        return gifs::decode(bytes, ANIMATED_PIXELS);
    }
    let image = image::load_from_memory(bytes).ok()?;
    let mut image = if image.width() > size || image.height() > size {
        image.resize(size, size, FilterType::Triangle)
    } else {
        image
    }
    .into_rgba8();
    for pixel in image.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(image)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_emoji_insert_as_shortcodes_and_unicode_as_itself() {
        let custom = Emoji::from_key("mxc://localhost/blob", Some("blob"));
        assert_eq!(insert_text(&custom), ":blob: ");
        assert_eq!(
            insert_text(&Emoji::from_key("\u{1f62d}", None)),
            "\u{1f62d}"
        );
    }

    #[test]
    fn animated_emoticons_keep_every_frame() {
        let mut bytes = Vec::new();
        let frames = (0..3).map(|shade| {
            image::Frame::new(image::RgbaImage::from_pixel(
                8,
                8,
                image::Rgba([shade * 80, 0, 0, 255]),
            ))
        });
        image::codecs::gif::GifEncoder::new(&mut bytes)
            .encode_frames(frames)
            .unwrap();
        assert_eq!(decode(&bytes, IMAGE_PIXELS).unwrap().frame_count(), 3);
    }

    #[test]
    fn large_emoticons_shrink_and_keep_their_ratio() {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgba8(200, 100)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        let image = decode(&bytes, IMAGE_PIXELS).unwrap();
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (96, 48));
    }
}
