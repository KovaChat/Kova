use gpui::{BorrowAppContext, Context, Pixels, Point, Window};
use kova_core::{ReportTarget, one_line};

use crate::{emoji::EmojiStore, icons};

use super::{Entry, Item, MenuAction};
use crate::chat::{ChatView, hidden_media, thread::THREAD_ROWS, timeline::Row};

const MAX_EMOJI_ITEMS: usize = 3;

impl ChatView {
    pub fn open_message_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_pane_of(index, cx);
        let pointed = self.pointed.take();
        let (Some(Row::Message(row)), Some(room)) = (self.row_at(index), &self.open_room) else {
            return;
        };
        let room_id = room.id.clone();
        let mut entries = Vec::new();
        if self.selection.covers(index)
            && let Some(text) = self.selected_text(cx)
        {
            entries.extend([
                Entry::Item(Item::new(
                    icons::COPY,
                    "Copy selected text",
                    MenuAction::Copy(text.into()),
                )),
                Entry::Separator,
            ]);
        }
        if !row.deleted {
            if self.may_here(|rights| rights.react) {
                entries.extend([Entry::Reactions(row.id.clone()), Entry::Separator]);
            }
            if self.may_write() {
                entries.push(Entry::Item(Item::new(
                    icons::REPLY,
                    "Reply",
                    MenuAction::Reply(row.id.clone()),
                )));
            }
        }
        if let Some(root_id) = row
            .id
            .event_id()
            .filter(|_| index < THREAD_ROWS && self.may_open_thread(row))
        {
            let label = if row.thread.is_some() {
                "Open thread"
            } else {
                "Create thread"
            };
            entries.push(Entry::Item(Item::new(
                icons::THREAD,
                label,
                MenuAction::OpenThread(root_id.into()),
            )));
        }
        if self.may_edit(row) {
            entries.push(Entry::Item(Item::new(
                icons::EDIT,
                "Edit message",
                MenuAction::Edit(row.id.clone()),
            )));
        }
        if let Some((show, label)) = hidden_media::menu_label(row)
            && row.id.event_id().is_some()
        {
            entries.push(Entry::Item(Item::new(
                if show { icons::EYE } else { icons::EYE_OFF },
                label,
                MenuAction::ShowMedia(row.id.clone(), show),
            )));
        }
        let sources = match pointed {
            Some(pointed) => vec![pointed],
            None => row.copy_sources(),
        };
        let many = sources.len() > 1;
        if !sources.is_empty() {
            cx.update_global::<EmojiStore, _>(|store, _| store.ensure_packs());
        }
        for source in sources.into_iter().take(MAX_EMOJI_ITEMS) {
            let code = source
                .emoji
                .shortcode
                .clone()
                .or_else(|| cx.global::<EmojiStore>().shortcode_of(&source.emoji.key))
                .filter(|_| many);
            let label = match code {
                Some(code) => format!("Copy :{}: to pack", one_line(code.trim_matches(':'))),
                None if many => "Copy reaction to pack".to_string(),
                None => "Copy to pack".to_string(),
            };
            entries.push(Entry::Item(Item::new(
                icons::IMAGE_PLUS,
                label,
                MenuAction::CopyEmoji(source),
            )));
        }
        if !row.deleted {
            entries.push(Entry::Item(
                Item::new(
                    icons::COPY,
                    "Copy text",
                    MenuAction::Copy(row.plain.clone()),
                )
                .enabled(!row.plain.is_empty()),
            ));
        }
        if !row.deleted && row.id.event_id().is_some() {
            entries.push(Entry::Item(Item::new(
                icons::FORWARD,
                "Forward",
                MenuAction::Forward(row.id.clone()),
            )));
        }
        if !row.deleted && !row.plain.is_empty() && self.may_write() {
            entries.push(Entry::Item(Item::new(
                icons::QUOTE,
                "Quote as image",
                MenuAction::Quote(row.id.clone()),
            )));
        }
        if let Some(event_id) = row.id.event_id() {
            entries.push(Entry::Item(Item::new(
                icons::LINK,
                "Copy message link",
                MenuAction::Link {
                    room_id: room_id.clone(),
                    event_id: Some(event_id.into()),
                },
            )));
        }
        if let Some(pin) = self.pin_action(&row.id).filter(|pin| !pin || !row.deleted) {
            let (icon, label) = if pin {
                (icons::PIN, "Pin message")
            } else {
                (icons::PIN_OFF, "Unpin message")
            };
            entries.push(Entry::Item(Item::new(
                icon,
                label,
                MenuAction::Pin(row.id.clone(), pin),
            )));
        }
        if row.id.event_id().is_some() {
            entries.push(Entry::Item(Item::new(
                icons::SOURCE,
                "View source",
                MenuAction::Source(row.id.clone()),
            )));
        }
        if !row.deleted {
            entries.push(Entry::Separator);
            if let Some(event_id) = row.id.event_id().filter(|_| !row.own) {
                entries.push(Entry::Item(
                    Item::new(
                        icons::FLAG,
                        "Report message",
                        MenuAction::Report {
                            target: ReportTarget::Message {
                                room_id,
                                event_id: event_id.into(),
                            },
                            name: "this message".into(),
                        },
                    )
                    .danger(),
                ));
            }
            if self.may_delete(row) {
                entries.push(Entry::Item(
                    Item::new(
                        icons::DELETE,
                        "Delete message",
                        MenuAction::Delete(row.id.clone()),
                    )
                    .danger(),
                ));
            }
        }
        self.open_menu(position, entries, window, cx);
    }
}
