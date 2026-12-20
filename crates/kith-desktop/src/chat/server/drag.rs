use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    App, Context, Div, Entity, Pixels, Point, SharedString, Stateful, WeakEntity, Window, div,
    prelude::*, rgb,
};
use kith_core::{Channel, ChannelKind, Place};

use crate::{icons, theme};

use super::{
    super::{
        ChatView,
        menu::{Entry, Item, MenuAction},
    },
    ServerAction,
    arrange::inside,
};

const PREVIEW_PADDING_X: f32 = 8.0;
const PREVIEW_PADDING_Y: f32 = 4.0;
const PREVIEW_MAX_WIDTH: f32 = 200.0;

pub struct DraggedServer {
    id: Arc<str>,
    name: SharedString,
}

pub struct DraggedCategory(pub(super) DraggedChannel);

pub struct DraggedChannel {
    space_id: Arc<str>,
    pub(super) room_id: Arc<str>,
    name: SharedString,
}

struct DragPreview(SharedString);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(PREVIEW_MAX_WIDTH))
            .px(px(PREVIEW_PADDING_X))
            .py(px(PREVIEW_PADDING_Y))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::POPOVER_LINE))
            .rounded(px(theme::RADIUS))
            .font_family(theme::TEXT_FONT)
            .text_size(px(theme::TEXT_SIZE))
            .text_color(rgb(theme::TEXT_BRIGHT))
            .truncate()
            .child(self.0.clone())
    }
}

pub fn draggable_server(
    element: Stateful<Div>,
    id: Arc<str>,
    name: SharedString,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    let target = id.clone();
    element
        .on_drag(DraggedServer { id, name }, |dragged, _, _, cx| {
            cx.new(|_| DragPreview(dragged.name.clone()))
        })
        .drag_over::<DraggedServer>(|style, _, _, _| style.bg(rgb(theme::FIELD)))
        .on_drop(cx.listener(move |this, dragged: &DraggedServer, _, _| {
            if dragged.id != target {
                this.move_server(dragged.id.clone(), Place::At(target.clone()));
            }
        }))
}

pub fn draggable_channel(
    element: Stateful<Div>,
    space_id: Arc<str>,
    room_id: Arc<str>,
    name: SharedString,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    let dragged = DraggedChannel {
        space_id,
        room_id,
        name,
    };
    let view = cx.weak_entity();
    element.on_drag(dragged, move |dragged, _, _, cx| {
        pick_up(dragged, &view, cx)
    })
}

pub fn draggable_category(
    element: Stateful<Div>,
    space_id: Arc<str>,
    room_id: Arc<str>,
    name: SharedString,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    let dragged = DraggedCategory(DraggedChannel {
        space_id,
        room_id,
        name,
    });
    let view = cx.weak_entity();
    element.on_drag(dragged, move |dragged, _, _, cx| {
        pick_up(&dragged.0, &view, cx)
    })
}

fn pick_up(
    dragged: &DraggedChannel,
    view: &WeakEntity<ChatView>,
    cx: &mut App,
) -> Entity<DragPreview> {
    let _ = view.update(cx, |view, cx| view.start_sorting(&dragged.room_id, cx));
    cx.new(|_| DragPreview(dragged.name.clone()))
}

pub fn sorted_list(list: impl IntoElement, cx: &mut Context<ChatView>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .on_drag_move(cx.listener(ChatView::drag_channel))
        .on_drag_move(cx.listener(ChatView::drag_category))
        .on_drop(cx.listener(ChatView::drop_sorted))
        .on_drop(cx.listener(|this, dragged: &DraggedCategory, window, cx| {
            this.drop_sorted(&dragged.0, window, cx)
        }))
        .child(list)
}

fn path(channels: &[Channel], category: &Channel) -> String {
    let mut path = category.name.to_string();
    let mut parent = &category.parent;
    while let Some(above) = channels.iter().find(|channel| channel.id == *parent) {
        path = format!("{} / {path}", above.name);
        parent = &above.parent;
    }
    path
}

impl ChatView {
    pub(super) fn drop_into(&mut self, dragged: &DraggedChannel, target: &Arc<str>, place: &Place) {
        if dragged.room_id != *target && self.place.space() == Some(&dragged.space_id) {
            self.move_channel(
                dragged.space_id.clone(),
                dragged.room_id.clone(),
                place.clone(),
            );
        }
    }

    pub fn open_move_menu(
        &mut self,
        space_id: Arc<str>,
        room_id: Arc<str>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .channels
            .iter()
            .find(|channel| channel.id == room_id)
            .map_or(&space_id, |channel| &channel.parent);
        let inside = inside(&self.channels, &room_id);
        let item = |category: &Arc<str>, label: SharedString| {
            Entry::Item(
                Item::new(
                    icons::FOLDER_MOVE,
                    label,
                    MenuAction::Server(ServerAction::MoveToCategory {
                        space_id: space_id.clone(),
                        room_id: room_id.clone(),
                        category: category.clone(),
                    }),
                )
                .checked(category == current)
                .enabled(category != current),
            )
        };
        let mut entries = Vec::new();
        if self.may_manage(&space_id) {
            entries.push(item(&space_id, "No category".into()));
        }
        entries.extend(
            self.channels
                .iter()
                .filter(|channel| channel.kind == ChannelKind::Category)
                .filter(|channel| !inside.contains(&*channel.id))
                .filter(|channel| self.may_manage(&channel.id))
                .map(|channel| item(&channel.id, path(&self.channels, channel).into())),
        );
        self.open_menu(position, entries, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, kind: ChannelKind) -> Channel {
        Channel {
            id: id.into(),
            name: id.into(),
            kind,
            is_voice: false,
            parent: "space".into(),
            depth: 0,
        }
    }

    #[test]
    fn a_category_can_go_anywhere_but_into_itself() {
        let nested = |id: &str, kind, parent: &str| Channel {
            parent: parent.into(),
            ..channel(id, kind)
        };
        let channels = [
            channel("projects", ChannelKind::Category),
            nested("rust", ChannelKind::Category, "projects"),
            nested("help", ChannelKind::Room, "rust"),
            channel("games", ChannelKind::Category),
        ];
        let mut found: Vec<&str> = inside(&channels, "projects").into_iter().collect();
        found.sort_unstable();
        assert_eq!(found, ["help", "projects", "rust"]);
        assert_eq!(path(&channels, &channels[1]), "projects / rust");
        assert_eq!(path(&channels, &channels[3]), "games");
    }
}
