use std::sync::Arc;

use gpui::{
    App, BorrowAppContext, Context, Entity, FocusHandle, Focusable, KeyBinding, Pixels, Point,
    SharedString, Subscription, Window, actions, prelude::*,
};
use kova_core::{
    EditReport, Emoji, EmojiCommand, ExistingImage, ManagedPack, PackEdit, PackRef, PackRoom,
    PackUsage, Sticker, one_line, shortcode_from_file_name, shortcode_problem,
};

use crate::{
    input::{Submitted, TextInput},
    settings::{self, Settings},
    toast,
};

use super::{
    EmojiStore,
    manager::{pack_name, typed_shortcode},
    menu::EmojiMenu,
};

pub(super) const CONTEXT: &str = "EmojiCopyDialog";
pub(super) const PERSONAL: &str = "Your emoji";
const FALLBACK_NAME: &str = "emoji";

actions!(emoji_copy, [CloseCopyDialog]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseCopyDialog, Some(CONTEXT))]);
}

#[derive(Clone)]
pub struct CopySource {
    pub emoji: Emoji,
    pub image: ExistingImage,
}

impl CopySource {
    pub fn emoji(emoji: Emoji) -> Self {
        Self {
            image: ExistingImage {
                url: emoji.key.clone(),
                usage: PackUsage::Emoticon,
                ..ExistingImage::default()
            },
            emoji,
        }
    }

    pub fn sticker(sticker: &Sticker) -> Self {
        Self {
            emoji: sticker.emoji.clone(),
            image: ExistingImage {
                url: sticker.emoji.key.clone(),
                usage: PackUsage::Sticker,
                body: Some(sticker.body.clone()),
                width: sticker.width,
                height: sticker.height,
                mimetype: sticker.mimetype.clone(),
            },
        }
    }

    pub(super) fn is_encrypted(&self) -> bool {
        self.emoji
            .media
            .as_ref()
            .is_some_and(|media| media.is_encrypted())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Target {
    Pack(PackRef),
    New(Arc<str>),
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Stage {
    Choosing,
    Copying(Target),
}

pub struct CopyDialog {
    pub(super) source: CopySource,
    pub(super) code: Entity<TextInput>,
    pub(super) pack_name: Entity<TextInput>,
    chosen: Option<Target>,
    pub(super) stage: Stage,
    pub(super) error: Option<SharedString>,
    pub(super) focus: FocusHandle,
    pub(super) position: Point<Pixels>,
    came_from: Option<FocusHandle>,
    _subscriptions: [Subscription; 4],
}

pub fn open(source: CopySource, window: &mut Window, cx: &mut App) {
    if source.emoji.media.is_none() {
        return;
    }
    let code = suggestion(&source.emoji, cx);
    let position = window.mouse_position();
    let menu = cx.update_global::<EmojiStore, _>(|store, _| store.menu.take());
    let came_from = menu.map_or_else(|| window.focused(cx), EmojiMenu::came_from);
    let dialog = cx.new(|cx| {
        let mut input = |placeholder: &'static str, text: &str| {
            let input = cx.new(|cx| TextInput::new(placeholder, false, cx));
            input.update(cx, |input, cx| input.set_text(text, window, cx));
            let submitted = cx.subscribe(&input, |this: &mut CopyDialog, _, _: &Submitted, cx| {
                this.submit(cx)
            });
            (input, submitted)
        };
        let (code, on_code) = input("Shortcode", &code);
        let (pack_name, on_name) = input("Name of the new pack", "");
        CopyDialog {
            _subscriptions: [
                on_code,
                on_name,
                cx.observe(&code, |_, _, cx| cx.notify()),
                cx.observe_global::<EmojiStore>(|_, cx| cx.notify()),
            ],
            source,
            code,
            pack_name,
            chosen: None,
            stage: Stage::Choosing,
            error: None,
            focus: cx.focus_handle(),
            position,
            came_from,
        }
    });
    let focus = {
        let dialog = dialog.read(cx);
        if dialog.source.is_encrypted() {
            dialog.focus.clone()
        } else {
            dialog.code.focus_handle(cx)
        }
    };
    cx.update_global::<EmojiStore, _>(|store, _| {
        store.dialog = Some(dialog);
        store.command(EmojiCommand::LoadLibrary(None));
    });
    window.focus(&focus, cx);
    window.refresh();
}

fn suggestion(emoji: &Emoji, cx: &App) -> String {
    let name = emoji
        .shortcode
        .clone()
        .or_else(|| cx.global::<EmojiStore>().shortcode_of(&emoji.key))
        .map(|code| code.trim_matches(':').to_lowercase())
        .unwrap_or_else(|| FALLBACK_NAME.into());
    if shortcode_problem(&name, false).is_some() {
        shortcode_from_file_name(&name)
    } else {
        name
    }
}

pub fn edited(report: &EditReport, window: &mut Window, cx: &mut App) {
    let Some(dialog) = cx.global::<EmojiStore>().dialog.clone() else {
        return;
    };
    let done = dialog.update(cx, |dialog, cx| {
        cx.notify();
        dialog.edited(report, cx)
    });
    if done {
        close(window, cx);
    }
}

pub(super) fn close(window: &mut Window, cx: &mut App) {
    let dialog = cx.update_global::<EmojiStore, _>(|store, _| store.dialog.take());
    if let Some(before) = dialog.and_then(|dialog| dialog.read(cx).came_from.clone()) {
        window.focus(&before, cx);
    }
    window.refresh();
}

pub(super) fn choices(cx: &App) -> (Vec<&ManagedPack>, &[PackRoom]) {
    cx.global::<EmojiStore>()
        .every_pack()
        .map_or((Vec::new(), &[]), |library| {
            let packs = library.packs.iter().filter(|pack| pack.editable).collect();
            (packs, &library.rooms)
        })
}

pub(super) fn last_used(cx: &App) -> PackRef {
    match &cx.global::<Settings>().emoji_pack {
        Some((room_id, state_key)) => PackRef::Room {
            room_id: room_id.as_str().into(),
            state_key: state_key.as_str().into(),
        },
        None => PackRef::Personal,
    }
}

impl CopyDialog {
    pub(super) fn target(&self, cx: &App) -> Target {
        self.chosen.clone().unwrap_or_else(|| {
            let last = last_used(cx);
            let known = choices(cx).0.iter().any(|pack| pack.pack == last);
            Target::Pack(if known { last } else { PackRef::Personal })
        })
    }

    pub(super) fn codes(&self, target: &Target, cx: &App) -> Vec<(Arc<str>, Arc<str>)> {
        let Target::Pack(pack) = target else {
            return Vec::new();
        };
        choices(cx)
            .0
            .iter()
            .find(|managed| managed.pack == *pack)
            .into_iter()
            .flat_map(|managed| managed.entries.iter())
            .map(|entry| (entry.shortcode.clone(), entry.emoji.key.clone()))
            .collect()
    }

    pub(super) fn submit(&mut self, cx: &mut Context<Self>) {
        let target = self.target(cx);
        let codes = self.codes(&target, cx);
        let code = typed_shortcode(&self.code, cx);
        let taken = codes.iter().any(|(known, _)| **known == *code);
        let there = codes.iter().any(|(_, key)| *key == self.source.emoji.key);
        if self.stage != Stage::Choosing
            || cx.global::<EmojiStore>().every_pack().is_none()
            || there
            || self.source.is_encrypted()
            || shortcode_problem(&code, taken).is_some()
        {
            return;
        }
        self.error = None;
        match target {
            Target::Pack(pack) => {
                self.stage = Stage::Copying(Target::Pack(pack.clone()));
                cx.global::<EmojiStore>().command(EmojiCommand::EditPack {
                    pack,
                    edits: vec![PackEdit::AddExisting {
                        shortcode: code,
                        image: self.source.image.clone(),
                    }],
                });
            }
            Target::New(room_id) => {
                let name = self.pack_name.read(cx).text().trim().to_owned();
                if name.is_empty() {
                    self.error = Some("Give the new pack a name.".into());
                } else {
                    self.stage = Stage::Copying(Target::New(room_id.clone()));
                    cx.global::<EmojiStore>().command(EmojiCommand::CreatePack {
                        room_id,
                        name,
                        image: Some((code, self.source.image.clone())),
                    });
                }
            }
        }
        cx.notify();
    }

    fn edited(&mut self, report: &EditReport, cx: &mut Context<Self>) -> bool {
        let failure = report
            .error
            .clone()
            .or_else(|| report.failed.first().map(|(_, reason)| reason.clone()));
        let is_ours = match &self.stage {
            Stage::Choosing => false,
            Stage::Copying(Target::Pack(pack)) => *pack == report.pack,
            Stage::Copying(Target::New(room)) => {
                matches!(&report.pack, PackRef::Room { room_id, .. } if room_id == room)
            }
        };
        if !is_ours {
            return false;
        }
        let pack = &report.pack;
        match failure {
            Some(reason) => {
                self.stage = Stage::Choosing;
                self.error = Some(format!("Couldn't copy it: {}.", one_line(&reason)).into());
                false
            }
            None => {
                let name = choices(cx)
                    .0
                    .iter()
                    .find(|managed| managed.pack == *pack)
                    .map_or_else(
                        || match pack {
                            PackRef::Personal => PERSONAL.to_owned(),
                            PackRef::Room { .. } => self.pack_name.read(cx).text().to_owned(),
                        },
                        |managed| pack_name(managed).to_string(),
                    );
                for code in &report.added {
                    toast::tell(format!("Copied :{code}: to {name}"), cx);
                }
                let used = match pack {
                    PackRef::Personal => None,
                    PackRef::Room { room_id, state_key } => {
                        Some((room_id.to_string(), state_key.to_string()))
                    }
                };
                if let Err(error) = settings::change(|settings| settings.emoji_pack = used, cx) {
                    toast::report(format!("Couldn't save your settings. {error}"), cx);
                }
                true
            }
        }
    }

    pub(super) fn choose(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != Stage::Choosing {
            return;
        }
        if let Target::New(room_id) = &target {
            let name = choices(cx)
                .1
                .iter()
                .find(|room| room.room_id == *room_id)
                .map(|room| room.name.to_string())
                .unwrap_or_default();
            self.pack_name
                .update(cx, |input, cx| input.set_text(&name, window, cx));
        }
        self.chosen = Some(target);
        self.error = None;
        cx.notify();
    }
}
