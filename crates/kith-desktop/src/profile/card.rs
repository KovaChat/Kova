use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    App, ClickEvent, Div, FontWeight, Img, Pixels, Point, SharedString, Stateful, Window, div,
    linear_color_stop, linear_gradient, prelude::*, rgb,
};
use jiff::{Timestamp, tz::TimeZone};
use kith_core::{MediaRef, MutualRoom, OwnProfile, Role, UserCard};

use crate::{
    avatar::{Avatar, Avatars},
    icons::{self, Icon},
    theme,
    ui::tooltip,
};

use super::{
    banner,
    presence::{self, PresenceLine},
    time,
};

pub const WIDTH: f32 = 300.0;
pub const AVATAR_SIZE: f32 = 72.0;
pub const BANNER_OVERLAP: f32 = 28.0;
pub const NAME_SIZE: f32 = 18.0;
const GLOW_HEIGHT: f32 = 96.0;
const GLOW_OPACITY: f32 = 0.35;
const BUBBLE_PADDING_X: f32 = 12.0;
const BUBBLE_PADDING_Y: f32 = 8.0;
const STATUS_LINES: usize = 3;
const ABOUT_SEPARATOR: &str = " · ";
const PADDING: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const ROW_GAP: f32 = 8.0;
const LINE_GAP: f32 = 4.0;
const LABEL_WIDTH: f32 = 112.0;

pub type AvatarClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub struct CardView {
    pub name: SharedString,
    pub user_id: SharedString,
    pub avatar: Avatar,
    pub banner: Option<MediaRef>,
    nickname: Option<(&'static str, SharedString)>,
    pronouns: Option<SharedString>,
    local_time: Option<SharedString>,
    role: Option<SharedString>,
    member_since: Option<SharedString>,
    pub mutual_servers: Vec<Arc<str>>,
    pub mutual_direct: Vec<Arc<str>>,
    pub mutual_rooms: Vec<MutualRoom>,
}

pub struct OpenCard {
    pub user_id: Arc<str>,
    pub position: Point<Pixels>,
    pub copied: bool,
    pub server_id: Option<Arc<str>>,
    pub view: CardView,
    pub presence: Option<PresenceLine>,
    pub mutual: Option<Mutual>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mutual {
    Rooms,
    Spaces,
    Direct,
}

impl CardView {
    pub fn placeholder(user_id: &str, name: SharedString, avatar: Avatar) -> Self {
        Self {
            name,
            user_id: SharedString::from(user_id.to_owned()),
            avatar,
            banner: None,
            nickname: None,
            pronouns: None,
            local_time: None,
            role: None,
            member_since: None,
            mutual_servers: Vec::new(),
            mutual_direct: Vec::new(),
            mutual_rooms: Vec::new(),
        }
    }

    pub fn own(own: &OwnProfile) -> Self {
        let name = own.name.as_ref().unwrap_or(&own.user_id).clone().into();
        let avatar = Avatar::new(&own.user_id, own.avatar.clone());
        Self {
            banner: own.banner.clone(),
            pronouns: own.pronouns.clone().map(SharedString::from),
            ..Self::placeholder(&own.user_id, name, avatar)
        }
    }

    pub fn from_card(
        card: &UserCard,
        in_server: bool,
        zone: &TimeZone,
        clock_24h: bool,
        now: Timestamp,
    ) -> Self {
        let name: SharedString = card.name.as_ref().unwrap_or(&card.user_id).clone().into();
        let media = card.room_avatar.clone().or_else(|| card.avatar.clone());
        let nickname_label = if in_server {
            "Space nickname"
        } else {
            "Room nickname"
        };
        let avatar = Avatar::new(&card.user_id, media);
        Self {
            nickname: card
                .room_name
                .clone()
                .map(|nickname| (nickname_label, nickname.into())),
            banner: card.banner.clone(),
            pronouns: card.pronouns.clone().map(SharedString::from),
            local_time: card
                .time_zone
                .as_deref()
                .and_then(|zone| time::local_time(zone, now, clock_24h)),
            role: card
                .power_level
                .map(|level| role_label(level, card.custom_role.as_deref())),
            member_since: card
                .member_since_ms
                .and_then(|since| time::date(since, zone)),
            mutual_servers: card.mutual_servers.clone(),
            mutual_direct: card.mutual_direct.clone(),
            mutual_rooms: card.mutual_rooms.clone().unwrap_or_default(),
            ..Self::placeholder(&card.user_id, name, avatar)
        }
    }
}

pub fn role_label(level: i64, custom: Option<&str>) -> SharedString {
    match (custom, Role::for_level(level)) {
        (Some(name), _) => SharedString::from(name.to_owned()),
        (None, Role::Admin) => "Admin".into(),
        (None, Role::Moderator) => "Moderator".into(),
        (None, Role::Member) => "Member".into(),
        (None, Role::Custom(level)) => format!("Level {level}").into(),
    }
}

pub fn body(
    view: &CardView,
    user_id: Stateful<Div>,
    nickname: Option<&Arc<str>>,
    presence: Option<&PresenceLine>,
    avatars: &Avatars,
    banner: Option<Img>,
    on_avatar: Option<AvatarClick>,
) -> Div {
    let details = [
        view.nickname
            .as_ref()
            .map(|(label, nickname)| (*label, nickname)),
        view.member_since
            .as_ref()
            .map(|since| ("Member since", since)),
    ]
    .into_iter()
    .flatten()
    .map(|(label, value)| detail(label, value))
    .collect::<Vec<_>>();
    let chips = [
        view.role
            .clone()
            .map(|role| chip("profile-role", icons::SHIELD_ACCOUNT, "Role", role)),
        view.local_time
            .clone()
            .map(|time| chip("profile-time", icons::CLOCK, "Local time", time)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let status = presence.and_then(|line| line.status.clone());
    let has_banner = view.banner.is_some();
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(SECTION_GAP))
        .p(px(PADDING))
        .when(has_banner, |this| {
            this.pt(px(banner::HEIGHT - BANNER_OVERLAP))
        })
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .text_size(px(theme::TEXT_SIZE))
        .child(glow(&view.user_id))
        .children(banner.map(|banner| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(banner::HEIGHT))
                .child(banner.rounded_t(px(theme::PANEL_RADIUS)))
        }))
        .child(
            div()
                .relative()
                .flex()
                .map(|this| {
                    if has_banner {
                        this.items_start()
                    } else {
                        this.items_end()
                    }
                })
                .gap(px(SECTION_GAP))
                .child(
                    div()
                        .id("profile-avatar")
                        .flex_none()
                        .when_some(on_avatar, |this, open| {
                            this.cursor_pointer()
                                .tooltip(tooltip("View picture"))
                                .on_click(open)
                        })
                        .child(presence::with_dot(
                            avatars.render(&view.avatar, AVATAR_SIZE),
                            AVATAR_SIZE,
                            presence.map(|line| line.presence),
                            theme::SURFACE,
                        )),
                )
                .children(status.map(|status| {
                    status_bubble(status)
                        .when(has_banner, |this| this.mt(px(BANNER_OVERLAP + ROW_GAP)))
                })),
        )
        .child(identity(view, user_id, nickname, presence))
        .when(!chips.is_empty(), |this| {
            this.child(div().flex().flex_wrap().gap(px(ROW_GAP)).children(chips))
        })
        .when(!details.is_empty(), |this| {
            this.child(div().flex().flex_col().gap(px(ROW_GAP)).children(details))
        })
}

fn glow(user_id: &str) -> Div {
    let color = rgb(theme::sender_color(user_id));
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(GLOW_HEIGHT))
        .rounded_t(px(theme::PANEL_RADIUS))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(color.alpha(GLOW_OPACITY), 0.0),
            linear_color_stop(color.alpha(0.0), 1.0),
        ))
}

fn status_bubble(status: SharedString) -> Stateful<Div> {
    div()
        .id("profile-status")
        .min_w_0()
        .px(px(BUBBLE_PADDING_X))
        .py(px(BUBBLE_PADDING_Y))
        .rounded(px(theme::PANEL_RADIUS))
        .rounded_bl(px(theme::SMALL_RADIUS))
        .bg(rgb(theme::SELECTED))
        .text_color(rgb(theme::TEXT))
        .tooltip(tooltip(status.clone()))
        .child(
            div()
                .whitespace_normal()
                .line_clamp(STATUS_LINES)
                .child(status),
        )
}

fn chip(id: &'static str, icon: Icon, label: &'static str, value: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .max_w_full()
        .gap(px(LINE_GAP))
        .px(px(ROW_GAP))
        .py(px(LINE_GAP))
        .rounded_full()
        .bg(rgb(theme::FIELD))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .tooltip(tooltip(label))
        .child(icon.size(theme::TEXT_SIZE))
        .child(div().min_w_0().truncate().child(value))
}

pub fn copyable_id(user_id: &SharedString, copied: bool) -> Stateful<Div> {
    let (icon, label, color) = if copied {
        (icons::CHECK, "Copied", theme::LIVE)
    } else {
        (icons::COPY, "Copy user ID", theme::TEXT_SECONDARY)
    };
    div()
        .id("profile-copy")
        .flex()
        .items_center()
        .max_w_full()
        .gap(px(LINE_GAP))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .tooltip(tooltip(label))
        .child(div().min_w_0().truncate().child(user_id.clone()))
        .child(
            div()
                .flex_none()
                .text_color(rgb(color))
                .child(icon.size(theme::TEXT_SIZE)),
        )
}

fn identity(
    view: &CardView,
    user_id: Stateful<Div>,
    nickname: Option<&Arc<str>>,
    presence: Option<&PresenceLine>,
) -> Div {
    let small = |text: SharedString| {
        div()
            .whitespace_normal()
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::TEXT_SECONDARY))
            .child(text)
    };
    let about = [
        view.pronouns.as_deref(),
        presence.map(|line| line.label.as_ref()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(ABOUT_SEPARATOR);
    div()
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(LINE_GAP))
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(NAME_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(nickname.map_or_else(|| view.name.clone(), SharedString::from)),
        )
        .when(nickname.is_some(), |this| {
            this.child(small(view.name.clone()))
        })
        .child(user_id)
        .when(!about.is_empty(), |this| this.child(small(about.into())))
}

fn detail(label: &'static str, value: &SharedString) -> Div {
    div()
        .flex()
        .gap(px(ROW_GAP))
        .child(
            div()
                .flex_none()
                .w(px(LABEL_WIDTH))
                .text_color(rgb(theme::MUTED))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .text_color(rgb(theme::TEXT))
                .child(value.clone()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_levels_map_to_role_names() {
        assert_eq!(role_label(100, None).as_ref(), "Admin");
        assert_eq!(role_label(50, None).as_ref(), "Moderator");
        assert_eq!(role_label(0, None).as_ref(), "Member");
        assert_eq!(role_label(25, None).as_ref(), "Level 25");
        assert_eq!(role_label(25, Some("Helper")).as_ref(), "Helper");
    }
}
