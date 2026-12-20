use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, div,
    list, prelude::*, rgb,
};

use kova_core::Connection;

use crate::{
    call::{self, member_row},
    icons::{self, Icon},
    people,
    profile::{self, ProfileStore},
    skeleton, theme,
    ui::section_label,
};

use super::{
    ChatView,
    invites::Page,
    navigation::{RoomRow, SidebarRow},
    server::{draggable_category, draggable_channel, sorted_list},
    thread::THREAD_ROWS,
};

pub const WIDTH: f32 = 236.0;
const HEADER_HEIGHT: f32 = 48.0;
const HEADER_PADDING: f32 = 14.0;
const LIST_PADDING: f32 = 4.0;
const ROW_HEIGHT: f32 = 30.0;
const ROW_MARGIN: f32 = 8.0;
const ROW_PADDING: f32 = 10.0;
const ROW_GAP: f32 = 8.0;
const LABEL_INSET: f32 = 18.0;
const LABEL_TOP: f32 = 16.0;
const LABEL_BOTTOM: f32 = 4.0;

const AVATAR_SIZE: f32 = 24.0;
const LEVEL_INDENT: f32 = 12.0;
const DEEPEST_INDENT: u8 = 3;

pub fn render(view: &ChatView, cx: &mut Context<ChatView>) -> impl IntoElement {
    let rows = list(
        view.sidebar_list.clone(),
        cx.processor(|this, index: usize, window, cx| {
            let row = render_row(this, index, cx);
            this.sorted_row(index, row, window, cx)
        }),
    )
    .flex_1()
    .py(px(LIST_PADDING));
    let empty = view.navigation.sidebar.is_empty();
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(WIDTH))
        .h_full()
        .bg(rgb(theme::SURFACE))
        .rounded_t(px(theme::PANEL_RADIUS))
        .child(render_header(view, cx))
        .when(view.is_loading_rooms(), |this| {
            this.child(skeleton::members()).child(div().flex_1())
        })
        .when(empty && !view.is_loading_rooms(), |this| {
            this.child(hint(if view.place.space().is_some() {
                "No rooms here yet."
            } else {
                "No rooms or direct messages yet."
            }))
            .child(div().flex_1())
        })
        .when(view.navigation.hint, |this| {
            this.child(hint("Click a room to join it."))
        })
        .when(!empty, |this| this.child(sorted_list(rows, cx)))
        .children(view.render_connection())
        .children(crate::updates::render_notice(cx))
        .child(view.call.clone())
        .child(view.render_user_panel(cx))
}

pub fn usual_height(row: &SidebarRow) -> f32 {
    match row {
        SidebarRow::Header(_) | SidebarRow::Category { .. } | SidebarRow::Parent { .. } => {
            LABEL_TOP + LABEL_BOTTOM + theme::LABEL_TEXT_SIZE * theme::LINE_HEIGHT
        }
        SidebarRow::CallMember { .. } => call::MEMBER_ROW_HEIGHT,
        _ => ROW_HEIGHT,
    }
}

fn hint(text: &'static str) -> Div {
    div()
        .px(px(LABEL_INSET))
        .pt(px(LABEL_TOP))
        .whitespace_normal()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

fn render_header(view: &ChatView, cx: &mut Context<ChatView>) -> Stateful<Div> {
    let in_space = view.place.space().is_some();
    div()
        .id("space-header")
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(ROW_GAP))
        .h(px(HEADER_HEIGHT))
        .px(px(HEADER_PADDING))
        .rounded_t(px(theme::PANEL_RADIUS))
        .text_size(px(theme::TITLE_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_BRIGHT))
        .child(div().min_w_0().truncate().child(view.space_title()))
        .when(view.space_popover_open(), |this| this.bg(rgb(theme::FIELD)))
        .when(in_space, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(rgb(theme::FIELD)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_space_popover(cx)
                    }),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(icons::CHEVRON_DOWN),
                )
        })
}

fn render_row(view: &ChatView, index: usize, cx: &mut Context<ChatView>) -> AnyElement {
    match &view.navigation.sidebar[index] {
        SidebarRow::Inbox => inset(
            page_row(
                "inbox-entry",
                icons::BELL_OUTLINE,
                "Inbox",
                view.shown_page() == Some(Page::Inbox),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.set_rooms_over(false, cx);
                this.show_inbox(window, cx)
            })),
        ),
        SidebarRow::Devices => inset(
            page_row(
                "devices-entry",
                icons::SEND,
                "My devices",
                view.shown_page() == Some(Page::Devices),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.set_rooms_over(false, cx);
                this.show_devices(window, cx)
            })),
        ),
        SidebarRow::Invites(count) => inset(
            page_row(
                "invites-entry",
                icons::EMAIL,
                "Invites",
                view.shown_page() == Some(Page::Invites),
            )
            .text_color(rgb(theme::TEXT_BRIGHT))
            .font_weight(FontWeight::SEMIBOLD)
            .child(note(count.clone(), theme::TEXT_BRIGHT))
            .on_click(cx.listener(|this, _, _, cx| {
                this.set_rooms_over(false, cx);
                this.show_invites(cx)
            })),
        ),
        SidebarRow::Header(title) => group_label(title).into_any_element(),
        SidebarRow::Category { id, name, depth } => {
            let (menu_id, depth) = (id.clone(), *depth);
            let label = group_frame()
                .pl(px(LABEL_INSET + indent(depth)))
                .id(("category", index))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.open_category_menu(menu_id.clone(), depth, event.position, window, cx)
                    }),
                );
            label
                .when_some(view.arranged_space(id), |this, space_id| {
                    draggable_category(this, space_id, id.clone(), name.clone(), cx)
                })
                .when(view.drops_into(id), |this| this.bg(rgb(theme::FIELD)))
                .child(group_title(name))
                .into_any_element()
        }
        SidebarRow::Parent { name, address } => {
            let joining = view.joining().contains(address);
            let address = address.clone();
            group_label(name)
                .flex()
                .justify_between()
                .child(if joining {
                    div()
                        .text_color(rgb(theme::DIM))
                        .child("Joining")
                        .into_any_element()
                } else {
                    div()
                        .id(("join-parent", index))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(theme::MUTED))
                        .cursor_pointer()
                        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.join_in_background(address.clone(), cx)
                        }))
                        .child("Join space")
                        .into_any_element()
                })
                .into_any_element()
        }
        SidebarRow::Room(room) => render_room(view, room, index, cx),
        SidebarRow::CallMember {
            room_id,
            user_id,
            name,
            avatar: person,
            level,
        } => {
            let voice = view.call.read(cx).voice(room_id, user_id);
            let shown = people::name(user_id, name, cx);
            let avatar = view.avatars.render(person, call::PARTICIPANT_AVATAR_SIZE);
            let silenced = call::volumes::of(user_id, cx).muted;
            let (caller, caller_name) = (user_id.clone(), name.clone());
            let (user_id, seed) = (user_id.clone(), (name.clone(), person.clone()));
            div()
                .id(("call-member", index))
                .w_full()
                .pl(px(indent(*level)))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_profile(
                            user_id.clone(),
                            Some(seed.clone()),
                            event.position,
                            window,
                            cx,
                        )
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.open_voice_menu(
                            caller.clone(),
                            caller_name.clone(),
                            event.position,
                            window,
                            cx,
                        )
                    }),
                )
                .child(member_row(avatar, shown, voice, silenced))
                .into_any_element()
        }
    }
}

fn indent(level: u8) -> f32 {
    f32::from(level.min(DEEPEST_INDENT)) * LEVEL_INDENT
}

fn group_label(title: &SharedString) -> Div {
    group_frame().child(group_title(title))
}

fn group_frame() -> Div {
    section_label()
        .w_full()
        .px(px(LABEL_INSET))
        .pt(px(LABEL_TOP))
        .pb(px(LABEL_BOTTOM))
}

fn group_title(title: &SharedString) -> Div {
    div().relative().min_w_0().truncate().child(title.clone())
}

fn inset(row: Stateful<Div>) -> AnyElement {
    div()
        .w_full()
        .px(px(ROW_MARGIN))
        .child(row)
        .into_any_element()
}

fn sidebar_row(id: impl Into<gpui::ElementId>, selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .when(selected, |this| this.bg(rgb(theme::SELECTED)))
        .when(!selected, |this| {
            this.hover(|style| style.bg(rgb(theme::FIELD)))
        })
}

fn note(text: SharedString, color: u32) -> Div {
    div()
        .flex_none()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(color))
        .child(text)
}

fn render_room(
    view: &ChatView,
    room: &RoomRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let selected = view
        .open_room
        .as_ref()
        .is_some_and(|open| open.id == room.id);
    let id = room.id.clone();
    let joining = !room.joined && view.pending_open.as_ref() == Some(&room.id);
    let bright = room.unread || room.live;
    let color = if selected {
        theme::TEXT_BRIGHT
    } else if bright {
        theme::TEXT
    } else if room.joined && !room.muted {
        theme::TEXT_SECONDARY
    } else {
        theme::DIM
    };
    let mark = match &room.avatar {
        Some(avatar) if room.direct => profile::with_dot(
            view.avatars.render(avatar, AVATAR_SIZE),
            AVATAR_SIZE,
            room.direct_user
                .as_deref()
                .and_then(|user| cx.global::<ProfileStore>().presence(user)),
            theme::SURFACE,
        ),
        Some(avatar) if !room.voice => view.avatars.render(avatar, AVATAR_SIZE),
        _ => div()
            .flex()
            .flex_none()
            .justify_center()
            .w(px(AVATAR_SIZE))
            .font_weight(FontWeight::NORMAL)
            .text_color(rgb(if room.live { theme::LIVE } else { theme::MUTED }))
            .map(|this| match (room.voice || room.live, room.direct) {
                (true, _) => this.child(icons::VOLUME),
                (false, true) => this.child("@"),
                (false, false) => this.child("#"),
            })
            .into_any_element(),
    };
    let row =
        sidebar_row(("room", index), selected)
            .when_some(view.arranged_space(&room.id), |this, space_id| {
                draggable_channel(this, space_id, room.id.clone(), room.name.clone(), cx)
            })
            .text_color(rgb(color))
            .when(selected || bright, |this| {
                this.font_weight(FontWeight::SEMIBOLD)
            })
            .child(mark)
            .child(div().flex_1().min_w_0().truncate().child(people::room_name(
                room.direct_user.as_deref(),
                &room.name,
                cx,
            )))
            .when(joining, |this| {
                this.child(note("Joining".into(), theme::DIM))
            })
            .when(room.muted, |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::DIM))
                        .child(icons::BELL_OFF),
                )
            })
            .when(
                !room.note.is_empty() && (room.live || room.mentions > 0 || !selected),
                |this| {
                    this.child(note(
                        room.note.clone(),
                        if room.live {
                            theme::LIVE
                        } else if room.joined {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::MUTED
                        },
                    ))
                },
            )
            .when(room.invited, |this| {
                let decline = room.id.clone();
                this.child(note("Decline".into(), theme::ERROR).id("decline").on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.decline(decline.clone());
                    }),
                ))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_rooms_over(false, cx);
                this.open(&id, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_room_menu(index, event.position, window, cx)
                }),
            );
    div()
        .w_full()
        .pl(px(ROW_MARGIN + indent(room.level)))
        .pr(px(ROW_MARGIN))
        .child(row)
        .into_any_element()
}

fn page_row(id: &'static str, icon: Icon, label: &'static str, selected: bool) -> Stateful<Div> {
    sidebar_row(id, selected)
        .child(
            div()
                .flex_none()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(icon),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
}

impl ChatView {
    pub fn is_online(&self) -> bool {
        self.connection == Connection::Online
    }

    pub fn connection_changed(&mut self, connection: Connection, cx: &mut Context<Self>) {
        if connection == Connection::Online {
            self.reload_members();
            self.media.forget_failed();
            self.request_media(0..self.rows.len());
            let replies = self.thread.as_ref().map_or(0, |thread| thread.rows.len());
            self.request_media(THREAD_ROWS..THREAD_ROWS + replies);
            self.avatars.forget_failed();
            crate::profile::forget_failed_images(cx);
            crate::emoji::forget_failed_images(cx);
        }
        self.connection = connection;
        cx.notify();
    }

    fn render_connection(&self) -> Option<Div> {
        let text = match self.connection {
            Connection::Online | Connection::Locked => return None,
            Connection::Offline => "No connection, trying again",
            Connection::Failing => "Your homeserver is not answering",
        };
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(ROW_GAP))
                .px(px(HEADER_PADDING))
                .py(px(ROW_GAP))
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::IDLE))
                .child(icons::ALERT_CIRCLE)
                .child(div().min_w_0().truncate().child(text)),
        )
    }
}
