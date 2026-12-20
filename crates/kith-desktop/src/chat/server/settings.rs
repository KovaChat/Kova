use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Div, SharedString, div, img, prelude::*, rgb};
use kith_core::{Access, AvatarChange, History, RoomSettings};

use crate::{
    avatar, theme,
    ui::{self, ButtonKind, radio, section_label},
};

use super::{
    super::{
        ChatView,
        menu::{Confirm, ConfirmAction},
    },
    ServerAction, form,
    overview::tile,
    panel::{ServerPanel, panel},
    shell::CONTENT_WIDTH,
};

const UPGRADE_HINT: &str =
    "The old one closes and stays readable. People follow with one click, and you can't go back.";
const IMAGE_SIZE: f32 = 88.0;
const IMAGE_GAP: f32 = 20.0;
const FIELD_GAP: f32 = 20.0;
const TOPIC_HEIGHT: f32 = 76.0;
const OPTION_GAP: f32 = 6.0;
const OPTION_PADDING_X: f32 = 12.0;
const OPTION_PADDING_Y: f32 = 10.0;
const RADIO_TOP: f32 = 2.0;
const BAR_HEIGHT: f32 = 48.0;
const BAR_BOTTOM: f32 = 28.0;
const BAR_PADDING: f32 = 16.0;
const ACCESS_LABEL: &str = "Who can join";
const HISTORY_LABEL: &str = "Who can read old messages";
const ENCRYPTION_LABEL: &str = "End-to-end encryption";
const ACCESS: [(Access, &str, &str); 4] = [
    (
        Access::InviteOnly,
        "Invite only",
        "People need an invite from an admin or moderator.",
    ),
    (
        Access::Public,
        "Anyone with the link",
        "Anyone on any homeserver can join, no invite needed.",
    ),
    (
        Access::Knock,
        "Ask to join",
        "Anyone can ask, and an admin or moderator lets them in.",
    ),
    (
        Access::ServerMembers,
        "Members of another space",
        "People in a space you pick can join without an invite.",
    ),
];
const HISTORY: [(History, &str); 4] = [
    (History::Anyone, "Anyone"),
    (History::Members, "Members"),
    (History::SinceInvited, "Since invited"),
    (History::SinceJoined, "Since joined"),
];

impl ServerPanel {
    pub fn render_overview(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let overview = &self.overview;
        let Some(settings) = &overview.settings else {
            return form::help("Loading the settings.");
        };
        let rights = self.rights(view);
        let ready = !self.status.busy;
        let is_space = settings.is_space;
        let name = if is_space { "Space name" } else { "Room name" };
        let name = if rights.allow(|rights| rights.set_name) {
            form::field(name, &overview.name)
        } else {
            form::fixed(name, text_or(&settings.name, "No name"))
        };
        let topic = if rights.allow(|rights| rights.set_topic) {
            div()
                .flex()
                .flex_col()
                .gap(px(OPTION_GAP))
                .child(form::label("Topic"))
                .child(
                    div()
                        .min_h(px(TOPIC_HEIGHT))
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::FIELD))
                        .child(overview.topic.clone()),
                )
                .into_any_element()
        } else {
            form::fixed("Topic", text_or(&settings.topic, "No topic"))
        };
        let access = if rights.allow(|rights| rights.set_access) {
            self.render_access(view, ready, cx)
        } else {
            fixed_access(view, settings)
        };
        let history = if rights.allow(|rights| rights.set_history) {
            form::choices(
                "settings-history",
                HISTORY_LABEL,
                &HISTORY,
                overview.history,
                ready,
                |this, history| {
                    if let Some(panel) = panel(this) {
                        panel.overview.history = history;
                    }
                },
                cx,
            )
        } else {
            let chosen = HISTORY
                .iter()
                .find(|(history, _)| *history == settings.history);
            form::fixed(HISTORY_LABEL, chosen.map_or("", |(_, label)| label))
        };
        let guests = if rights.allow(|rights| rights.set_guests) {
            form::toggle(
                "settings-guests",
                "Guests can join without an account",
                overview.guests,
                ready,
                |this| {
                    if let Some(panel) = panel(this) {
                        panel.overview.guests = !panel.overview.guests;
                    }
                },
                cx,
            )
        } else {
            form::fixed(
                "Guests without an account",
                if settings.guests {
                    "Can join"
                } else {
                    "Can't join"
                },
            )
        };
        let encryption = (!is_space).then(|| {
            self.render_encryption(settings, rights.allow(|rights| rights.set_encryption), cx)
        });
        let may_upgrade = rights.allow(|rights| rights.upgrade);
        let may_change_picture = rights.allow(|rights| rights.set_avatar);
        let content = div()
            .id("overview-content")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(FIELD_GAP))
                    .w(px(CONTENT_WIDTH))
                    .max_w_full()
                    .pb(px(FIELD_GAP))
                    .child(self.render_image(view, settings, may_change_picture, cx))
                    .child(name)
                    .child(topic)
                    .child(access)
                    .child(history)
                    .child(guests)
                    .children(encryption)
                    .child(self.render_version(settings, may_upgrade, cx))
                    .children(
                        view.deletable_from(&self.room_id)
                            .map(|space_id| self.render_delete(space_id, is_space, cx)),
                    ),
            );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(content)
            .when(overview.changed(rights, cx), |this| {
                this.child(render_save_bar(self.status.busy, cx))
            })
            .into_any_element()
    }

    fn render_delete(
        &self,
        space_id: Arc<str>,
        category: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let room_id = self.room_id.clone();
        let label = if category {
            "Delete category"
        } else {
            "Delete room"
        };
        div()
            .flex()
            .child(
                ui::button("delete-room", label, ButtonKind::Danger).on_click(cx.listener(
                    move |this, _, window, cx| {
                        let (space_id, room_id) = (space_id.clone(), room_id.clone());
                        this.server_action(
                            ServerAction::DeleteChannel { space_id, room_id },
                            window,
                            cx,
                        );
                    },
                )),
            )
            .into_any_element()
    }

    fn render_access(
        &self,
        view: &ChatView,
        ready: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let overview = &self.overview;
        let mut access = div()
            .flex()
            .flex_col()
            .gap(px(OPTION_GAP))
            .child(form::label(ACCESS_LABEL));
        for (index, (option, title, help)) in ACCESS.into_iter().enumerate() {
            let selected =
                overview.access == option || option == Access::ServerMembers && overview.by_space();
            access = access.child(option_row(index, title, help, selected, ready, option, cx));
        }
        if overview.by_space() {
            access = access.child(self.render_allowed(view, ready, cx));
        }
        access.into_any_element()
    }

    fn render_encryption(
        &self,
        settings: &RoomSettings,
        may_edit: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        if settings.encrypted || !may_edit {
            return form::fixed(
                ENCRYPTION_LABEL,
                if settings.encrypted { "On" } else { "Off" },
            );
        }
        div()
            .child(form::toggle(
                "settings-encrypted",
                ENCRYPTION_LABEL,
                self.overview.encrypted,
                !self.status.busy,
                |this| {
                    if let Some(panel) = panel(this) {
                        panel.overview.encrypted = !panel.overview.encrypted;
                    }
                },
                cx,
            ))
            .child(form::help("It can't be turned off once it is on."))
            .into_any_element()
    }

    fn render_image(
        &self,
        view: &ChatView,
        settings: &RoomSettings,
        may_edit: bool,
        cx: &mut Context<ChatView>,
    ) -> Div {
        let editable = !self.status.busy;
        let avatar = |media| {
            let tile = tile(&self.room_id, &settings.name, settings.is_space, media);
            view.avatars.render(&tile, IMAGE_SIZE)
        };
        if !may_edit {
            return div().child(avatar(settings.avatar.clone()));
        }
        let chosen = match (&self.overview.avatar, &self.overview.uploaded) {
            (AvatarChange::Keep, Some(path)) => AvatarChange::Set(path.clone()),
            (change, _) => change.clone(),
        };
        let (image, removable) = match chosen {
            AvatarChange::Keep => (avatar(settings.avatar.clone()), settings.avatar.is_some()),
            AvatarChange::Remove => (avatar(None), false),
            AvatarChange::Set(path) => (
                img(path)
                    .size(px(IMAGE_SIZE))
                    .flex_none()
                    .rounded(px(if settings.is_space {
                        avatar::square_radius(IMAGE_SIZE)
                    } else {
                        avatar::radius(IMAGE_SIZE)
                    }))
                    .object_fit(gpui::ObjectFit::Cover)
                    .into_any_element(),
                true,
            ),
        };
        div()
            .flex()
            .items_center()
            .gap(px(IMAGE_GAP))
            .child(image)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(OPTION_GAP))
                    .child(form::button(
                        "upload-image",
                        "Upload image",
                        false,
                        editable,
                        Box::new(|this, _, cx| this.pick_avatar(cx)),
                        cx,
                    ))
                    .when(removable && editable, |this| {
                        this.child(
                            ui::button("remove-image", "Remove image", ButtonKind::Quiet)
                                .h(px(FIELD_GAP))
                                .px_0()
                                .text_size(px(theme::LABEL_TEXT_SIZE))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(panel) = panel(this) {
                                        panel.overview.avatar = AvatarChange::Remove;
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }

    fn render_version(
        &self,
        settings: &RoomSettings,
        may_upgrade: bool,
        cx: &mut Context<ChatView>,
    ) -> Div {
        let newer = settings.newest_version.clone().filter(|_| may_upgrade);
        let room_id = self.room_id.clone();
        let title = self.title.clone();
        div()
            .flex()
            .items_center()
            .gap(px(OPTION_PADDING_X))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(format!("Version {}", settings.version))
                    .child(form::help(if newer.is_some() {
                        "A newer version is available. An upgrade makes a new one and moves people over."
                    } else {
                        "This is how the homeserver handles it. Nothing to do here."
                    })),
            )
            .children(newer.map(|version| {
                form::button(
                    "upgrade-room",
                    "Upgrade",
                    false,
                    !self.status.busy,
                    Box::new(move |this, _, _| {
                        this.confirm = Some(Confirm {
                            title: format!("Upgrade {title}?").into(),
                            hint: UPGRADE_HINT,
                            button: "Upgrade",
                            action: ConfirmAction::Upgrade {
                                room_id: room_id.clone(),
                                version: version.to_string(),
                            },
                        });
                    }),
                    cx,
                )
            }))
    }

    fn render_allowed(
        &self,
        view: &ChatView,
        editable: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let spaces: Vec<AnyElement> = view
            .spaces
            .iter()
            .filter(|space| space.id != self.room_id)
            .enumerate()
            .map(|(index, space)| {
                let picked = self.overview.allowed.contains(&space.id);
                let id = space.id.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(OPTION_PADDING_X))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(space.name.to_string()),
                    )
                    .child(form::enable(
                        ui::switch(("allowed-space", index), picked),
                        editable,
                        Box::new(move |this, _, _| {
                            if let Some(panel) = panel(this) {
                                let allowed = &mut panel.overview.allowed;
                                if picked {
                                    allowed.retain(|space| *space != id);
                                } else {
                                    allowed.push(id.clone());
                                }
                            }
                        }),
                        cx,
                    ))
                    .into_any_element()
            })
            .collect();
        if spaces.is_empty() {
            return form::help("You are in no other space yet.");
        }
        div()
            .flex()
            .flex_col()
            .gap(px(OPTION_PADDING_Y))
            .pt(px(OPTION_GAP))
            .child(section_label().child("Spaces whose members can join"))
            .children(spaces)
            .child(form::toggle(
                "access-others-ask",
                "Other people can ask to join",
                self.overview.access == Access::KnockOrServerMembers,
                editable,
                |this| {
                    if let Some(panel) = panel(this) {
                        let access = &mut panel.overview.access;
                        *access = if *access == Access::KnockOrServerMembers {
                            Access::ServerMembers
                        } else {
                            Access::KnockOrServerMembers
                        };
                    }
                },
                cx,
            ))
            .into_any_element()
    }
}

fn text_or(text: &str, empty: &'static str) -> SharedString {
    match text.trim() {
        "" => empty.into(),
        text => text.to_owned().into(),
    }
}

fn fixed_access(view: &ChatView, settings: &RoomSettings) -> AnyElement {
    let by_space = matches!(
        settings.access,
        Access::ServerMembers | Access::KnockOrServerMembers
    );
    let option = if by_space {
        Access::ServerMembers
    } else {
        settings.access
    };
    let chosen = ACCESS.iter().find(|(access, ..)| *access == option);
    let spaces: Vec<String> = settings
        .allowed_spaces
        .iter()
        .filter(|_| by_space)
        .map(|id| view.room_title(id).to_string())
        .collect();
    let mut text = chosen.map_or("", |(_, title, _)| title).to_owned();
    if !spaces.is_empty() {
        text = format!("{text}: {}", spaces.join(", "));
    }
    if settings.access == Access::KnockOrServerMembers {
        text.push_str(". Other people can ask to join.");
    }
    form::fixed(ACCESS_LABEL, text)
}

pub(super) fn option_row(
    index: usize,
    title: &'static str,
    help: &'static str,
    selected: bool,
    editable: bool,
    access: Access,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    div()
        .id(("access", index))
        .flex()
        .items_start()
        .gap(px(OPTION_PADDING_X))
        .px(px(OPTION_PADDING_X))
        .py(px(OPTION_PADDING_Y))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .when(editable, |this| {
            this.cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(panel) = panel(this) {
                        panel.overview.access = access;
                    }
                    cx.notify();
                }))
        })
        .child(radio(selected).mt(px(RADIO_TOP)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_color(rgb(theme::TEXT_BRIGHT)).child(title))
                .child(form::help(help)),
        )
        .into_any_element()
}

fn render_save_bar(busy: bool, cx: &mut Context<ChatView>) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .mt(px(BAR_PADDING / 2.0))
        .mb(px(BAR_BOTTOM))
        .items_center()
        .gap(px(OPTION_PADDING_X))
        .w(px(CONTENT_WIDTH))
        .max_w_full()
        .h(px(BAR_HEIGHT))
        .pl(px(BAR_PADDING))
        .pr(px(BAR_PADDING / 2.0))
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::FIELD))
        .child(div().flex_1().child("You have unsaved changes"))
        .child(
            ui::button("settings-reset", "Reset", ButtonKind::Quiet).on_click(cx.listener(
                |this, _, window, cx| {
                    if let Some(panel) = panel(this) {
                        panel.overview.reset(window, cx);
                    }
                    cx.notify();
                },
            )),
        )
        .child(form::button(
            "settings-save",
            if busy { "Saving" } else { "Save changes" },
            true,
            !busy,
            Box::new(|this, _, cx| this.save_settings(cx)),
            cx,
        ))
        .into_any_element()
}
