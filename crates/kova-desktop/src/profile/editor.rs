use crate::zoom::px;
use gpui::{
    AnyElement, App, AppContext, BorrowAppContext, Context, Div, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, SharedString, Subscription, Window, div, prelude::*, rgb, rgba,
};
use kova_core::{AvatarChange, OwnProfile, PictureSlot, ProfileCommand, ProfileSupport};

use crate::{
    avatar::{self, Avatar},
    files, icons,
    input::{Submitted, TextInput},
    theme,
    ui::{
        ButtonKind, button, dialog_layer, icon_button, radio_row, section_label, switch, tooltip,
    },
};

use super::{
    CONTEXT, CloseProfile, PRESENCES, ProfileStore, banner,
    card::{self, AVATAR_SIZE, BANNER_OVERLAP, NAME_SIZE},
    crop::{Cropped, Cropper},
    time,
};

const GAP: f32 = 8.0;
const PADDING: f32 = 16.0;
const FOOTER_HEIGHT: f32 = 32.0;
const AVATAR_GROUP: &str = "own-avatar";
const BANNER_GROUP: &str = "own-banner";
const RING: f32 = 4.0;
const EDGE: f32 = 6.0;
const BUBBLE_PADDING_X: f32 = 12.0;
const BUBBLE_PADDING_Y: f32 = 8.0;
const SHADE: u32 = 0x000000b3;
const SETTINGS_MIN_WIDTH: f32 = 280.0;
const DIALOG_WIDTH: f32 = 720.0;
const DIALOG_PADDING: f32 = 24.0;
const DIALOG_MARGIN: f32 = 32.0;
const NOT_A_PICTURE: &str = "That file isn't a picture. Choose one like a PNG or JPEG.";
const UNSAVED: &str = "Save or reset your changes.";
const UNKNOWN_ZONE: &str = "That time zone isn't known. Use a name like Europe/Rome.";

#[derive(Clone, Copy, PartialEq)]
enum Text {
    Name,
    Pronouns,
    Status,
}

pub struct ProfileEditor {
    name: Entity<TextInput>,
    pronouns: Entity<TextInput>,
    time_zone: Entity<TextInput>,
    status: Entity<TextInput>,
    shows_time: bool,
    editing: Option<Text>,
    cropping: Option<(Entity<Cropper>, Subscription)>,
    known: Option<OwnProfile>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

pub struct EditorClosed;

impl EventEmitter<EditorClosed> for ProfileEditor {}

pub fn open_editor(window: &mut Window, cx: &mut App) -> Entity<ProfileEditor> {
    let editor = cx.new(ProfileEditor::new);
    let own = cx.update_global::<ProfileStore, _>(|store, _| {
        store.editor = Some(editor.clone());
        store.status = None;
        store.client.profile(ProfileCommand::LoadOwn);
        store.own.clone()
    });
    editor.update(cx, |editor, cx| {
        if let Some(own) = &own {
            editor.fill(own, window, cx);
        }
        editor.focus.focus(window, cx);
    });
    editor
}

pub fn close_editor(cx: &mut App) {
    cx.update_global::<ProfileStore, _>(|store, _| {
        store.editor = None;
        store.status = None;
    });
}

impl ProfileEditor {
    fn new(cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &'static str, cx: &mut Context<Self>| {
            cx.new(|cx| TextInput::new(placeholder, false, cx))
        };
        let name = input("Display name", cx);
        let pronouns = input("Pronouns, like they/them", cx);
        let time_zone = input("Europe/Rome", cx);
        let status = input("What are you up to?", cx);
        let subscriptions = [&name, &pronouns, &time_zone, &status]
            .into_iter()
            .flat_map(|input| {
                [
                    cx.observe(input, |_, _, cx| cx.notify()),
                    cx.subscribe(input, |this, _, _: &Submitted, cx| {
                        this.editing = None;
                        this.save(cx);
                    }),
                ]
            })
            .collect();
        Self {
            name,
            pronouns,
            time_zone,
            status,
            shows_time: false,
            editing: None,
            cropping: None,
            known: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    pub fn fill(&mut self, own: &OwnProfile, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.known.replace(own.clone());
        let (old, new) = (before.as_ref().map(texts), texts(own));
        let inputs = [&self.name, &self.pronouns, &self.status, &self.time_zone];
        for (index, input) in inputs.into_iter().enumerate() {
            let untouched = old
                .as_ref()
                .is_none_or(|old| input.read(cx).text().trim() == old[index]);
            if untouched {
                input.update(cx, |input, cx| input.set_text(&new[index], window, cx));
            }
        }
        if before.is_none_or(|before| before.time_zone.is_some() == self.shows_time) {
            self.shows_time = own.time_zone.is_some();
        }
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            self.focus.focus(window, cx);
        } else if self.changes(cx).is_empty() {
            cx.emit(EditorClosed);
        } else {
            cx.update_global::<ProfileStore, _>(|store, _| {
                store.status = Some(UNSAVED.into());
            });
        }
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(own) = self.known.take() {
            self.fill(&own, window, cx);
        }
    }

    fn send(command: ProfileCommand, cx: &mut Context<Self>) {
        cx.update_global::<ProfileStore, _>(|store, _| {
            store.status = Some("Saving...".into());
            store.client.profile(command);
        });
        cx.notify();
    }

    fn changes(&self, cx: &App) -> Vec<ProfileCommand> {
        let Some(own) = &self.known else {
            return Vec::new();
        };
        let text = |input: &Entity<TextInput>| input.read(cx).text().trim().to_owned();
        let known = |value: &Option<std::sync::Arc<str>>| value.as_deref().map(str::to_owned);
        let given = |value: String| Some(value).filter(|value| !value.is_empty());
        let (name, pronouns) = (text(&self.name), given(text(&self.pronouns)));
        let status = given(text(&self.status));
        let zone = self
            .shows_time
            .then(|| given(text(&self.time_zone)))
            .flatten();
        let mut changes = Vec::new();
        if name != own.name.as_deref().unwrap_or_default() {
            changes.push(ProfileCommand::SetName(name));
        }
        if pronouns != known(&own.pronouns) {
            changes.push(ProfileCommand::SetPronouns(pronouns));
        }
        if zone != known(&own.time_zone) {
            changes.push(ProfileCommand::SetTimeZone(zone));
        }
        if status != known(&own.status) {
            let presence = own.presence;
            changes.push(ProfileCommand::SetPresence { presence, status });
        }
        changes
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let zone = self.time_zone.read(cx).text().trim().to_owned();
        if self.shows_time && !time::is_valid_zone(&zone) {
            cx.update_global::<ProfileStore, _>(|store, _| {
                store.status = Some(UNKNOWN_ZONE.into());
            });
            cx.notify();
            return;
        }
        for change in self.changes(cx) {
            Self::send(change, cx);
        }
    }

    fn input(&self, text: Text) -> &Entity<TextInput> {
        match text {
            Text::Name => &self.name,
            Text::Pronouns => &self.pronouns,
            Text::Status => &self.status,
        }
    }

    fn edit(&mut self, text: Text, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = Some(text);
        self.input(text).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn render_text(
        &self,
        text: Text,
        id: &'static str,
        empty: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let input = self.input(text);
        if self.editing == Some(text) {
            return div().w_full().child(input.clone()).into_any_element();
        }
        let value = input.read(cx).text().trim().to_owned();
        div()
            .id(id)
            .max_w_full()
            .px(px(EDGE))
            .rounded(px(theme::SMALL_RADIUS))
            .truncate()
            .cursor_pointer()
            .tab_index(0)
            .hover(|style| style.bg(rgb(theme::SELECTED)))
            .focus_visible(|style| style.bg(rgb(theme::SELECTED)))
            .tooltip(tooltip("Edit"))
            .map(|this| {
                if value.is_empty() {
                    this.text_color(rgb(theme::MUTED)).child(empty)
                } else {
                    this.child(value)
                }
            })
            .on_click(cx.listener(move |this, _, window, cx| this.edit(text, window, cx)))
            .into_any_element()
    }

    fn pick(slot: PictureSlot, cx: &mut Context<Self>) {
        files::pick_one("Choose", cx, move |this, path, cx| {
            let cropper = cx.new(|cx| Cropper::new(slot, path, cx));
            let subscription = cx.subscribe(&cropper, |this, _, event: &Cropped, cx| {
                match event {
                    Cropped::Done(slot, path, crop) => {
                        let (slot, path, crop) = (*slot, path.clone(), *crop);
                        Self::send(ProfileCommand::SetCropped { slot, path, crop }, cx);
                    }
                    Cropped::Failed => {
                        cx.update_global::<ProfileStore, _>(|store, _| {
                            store.status = Some(NOT_A_PICTURE.into());
                        });
                    }
                    Cropped::Cancelled => {}
                }
                this.cropping = None;
                cx.notify();
            });
            this.cropping = Some((cropper, subscription));
            cx.notify();
        });
    }

    fn remove_badge(
        id: &'static str,
        label: &'static str,
        group: &'static str,
        command: fn() -> ProfileCommand,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        icon_button(id, icons::DELETE, label)
            .absolute()
            .top(px(EDGE))
            .right(px(EDGE))
            .bg(rgb(theme::SELECTED))
            .tab_index(0)
            .invisible()
            .group_hover(group, |style| style.visible())
            .focus_visible(|style| style.visible())
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                Self::send(command(), cx);
            }))
            .into_any_element()
    }

    fn shade(text: &'static str, group: &'static str, radius: f32) -> Div {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius))
            .bg(rgba(SHADE))
            .text_color(rgb(theme::TEXT_BRIGHT))
            .invisible()
            .group_hover(group, |style| style.visible())
            .child(text)
    }

    fn render_avatar(own: &OwnProfile, editable: bool, cx: &mut Context<Self>) -> AnyElement {
        let avatar = Avatar::new(&own.user_id, own.avatar.clone());
        let picture = cx
            .global::<ProfileStore>()
            .avatars
            .render(&avatar, AVATAR_SIZE);
        let radius = avatar::radius(AVATAR_SIZE);
        div()
            .id("change-avatar")
            .group(AVATAR_GROUP)
            .relative()
            .flex_none()
            .p(px(RING))
            .rounded(px(radius + RING))
            .bg(rgb(theme::SURFACE))
            .child(picture)
            .when(editable, |this| {
                this.cursor_pointer()
                    .tab_index(0)
                    .tooltip(tooltip("Change picture"))
                    .on_click(cx.listener(|_, _, _, cx| Self::pick(PictureSlot::Avatar, cx)))
                    .child(div().absolute().inset(px(RING)).child(Self::shade(
                        "Change",
                        AVATAR_GROUP,
                        radius,
                    )))
                    .when(own.avatar.is_some(), |this| {
                        this.child(Self::remove_badge(
                            "remove-avatar",
                            "Remove picture",
                            AVATAR_GROUP,
                            || ProfileCommand::SetAvatar(AvatarChange::Remove),
                            cx,
                        ))
                    })
            })
            .into_any_element()
    }

    fn render_banner(own: &OwnProfile, editable: bool, cx: &mut Context<Self>) -> AnyElement {
        let picture = own
            .banner
            .as_ref()
            .and_then(|media| cx.global::<ProfileStore>().banners.render(media));
        div()
            .id("change-banner")
            .group(BANNER_GROUP)
            .relative()
            .w_full()
            .aspect_ratio(banner::RATIO)
            .rounded_t(px(theme::PANEL_RADIUS))
            .bg(rgb(theme::sender_color(&own.user_id)))
            .children(picture.map(|picture| picture.size_full().rounded_t(px(theme::PANEL_RADIUS))))
            .when(editable, |this| {
                let label = if own.banner.is_some() {
                    "Change banner"
                } else {
                    "Add banner"
                };
                this.cursor_pointer()
                    .tab_index(0)
                    .tooltip(tooltip(label))
                    .on_click(cx.listener(|_, _, _, cx| Self::pick(PictureSlot::Banner, cx)))
                    .child(Self::shade(label, BANNER_GROUP, 0.0).rounded_t(px(theme::PANEL_RADIUS)))
                    .when(own.banner.is_some(), |this| {
                        this.child(Self::remove_badge(
                            "remove-banner",
                            "Remove banner",
                            BANNER_GROUP,
                            || ProfileCommand::SetBanner(None),
                            cx,
                        ))
                    })
            })
            .into_any_element()
    }

    fn render_presences(own: &OwnProfile, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .children(PRESENCES.map(|(id, presence, label, meaning)| {
                radio_row(id, label, presence == own.presence)
                    .child(
                        div()
                            .flex_none()
                            .text_color(rgb(theme::MUTED))
                            .child(meaning),
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let status = cx
                            .global::<ProfileStore>()
                            .own
                            .as_ref()
                            .and_then(|own| own.status.as_deref().map(str::to_owned));
                        Self::send(ProfileCommand::SetPresence { presence, status }, cx);
                    }))
            }))
            .into_any_element()
    }

    fn render_time(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP * 2.0))
                    .min_h(px(FOOTER_HEIGHT))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child("Show my local time")
                            .child(hint("People see what time it is for you.")),
                    )
                    .child(switch("show-time", self.shows_time).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.shows_time = !this.shows_time;
                            cx.notify();
                        },
                    ))),
            )
            .when(self.shows_time, |this| this.child(self.time_zone.clone()))
            .into_any_element()
    }

    fn render_footer(
        &self,
        status: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let changed = !self.changes(cx).is_empty();
        let text = status.or_else(|| changed.then(|| "You have unsaved changes.".into()))?;
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .h(px(FOOTER_HEIGHT))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(text),
                )
                .when(changed, |this| {
                    this.child(
                        button("reset-profile", "Reset", ButtonKind::Quiet)
                            .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx))),
                    )
                    .child(
                        button("save-profile", "Save", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    )
                })
                .into_any_element(),
        )
    }
}

fn texts(own: &OwnProfile) -> [String; 4] {
    let text = |value: &Option<std::sync::Arc<str>>| {
        value.as_deref().map(str::to_owned).unwrap_or_default()
    };
    let zone = own.time_zone.as_deref().map(str::to_owned);
    [
        text(&own.name),
        text(&own.pronouns),
        text(&own.status),
        zone.or_else(time::system_zone).unwrap_or_default(),
    ]
}

fn hint(text: &'static str) -> AnyElement {
    div()
        .whitespace_normal()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(text)
        .into_any_element()
}

impl Render for ProfileEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(text) = self.editing
            && !self.input(text).focus_handle(cx).is_focused(window)
        {
            self.editing = None;
        }
        let store = cx.global::<ProfileStore>();
        let (support, status) = (store.support, store.status.clone());
        let content = match store.own.clone() {
            Some(own) => self.render_content(own, support, status, cx),
            None => hint("Loading your profile."),
        };
        dialog_layer("profile-editor-backdrop")
            .bg(rgba(SHADE))
            .p(px(DIALOG_MARGIN))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &CloseProfile, window, cx| this.close(window, cx)))
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .child(
                div()
                    .id("profile-editor")
                    .flex()
                    .flex_col()
                    .gap(px(PADDING))
                    .w(px(DIALOG_WIDTH))
                    .max_w_full()
                    .max_h_full()
                    .overflow_y_scroll()
                    .p(px(DIALOG_PADDING))
                    .rounded(px(theme::PANEL_RADIUS))
                    .bg(rgb(theme::BACKGROUND))
                    .border_1()
                    .border_color(rgb(theme::POPOVER_LINE))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(GAP))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(theme::TITLE_TEXT_SIZE))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::TEXT_BRIGHT))
                                            .child("Profile"),
                                    )
                                    .child(hint(
                                        "How other people see you. Your name and picture are public on your homeserver.",
                                    )),
                            )
                            .child(
                                icon_button("close-profile-editor", icons::CLOSE, "Close")
                                    .tab_index(0)
                                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                            ),
                    )
                    .child(content),
            )
            .children(self.cropping.as_ref().map(|(cropper, _)| cropper.clone()))
    }
}

impl ProfileEditor {
    fn render_content(
        &mut self,
        own: OwnProfile,
        support: ProfileSupport,
        status: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = if support.display_name {
            self.render_text(Text::Name, "edit-name", "Add a display name", cx)
        } else {
            div()
                .child(own.name.clone().map(SharedString::from).unwrap_or_default())
                .into_any_element()
        };
        let pronouns = support
            .pronouns
            .then(|| self.render_text(Text::Pronouns, "edit-pronouns", "Add pronouns", cx));
        let bubble = support.presence.then(|| {
            div()
                .min_w_0()
                .when(self.editing == Some(Text::Status), |this| this.flex_1())
                .mt(px(BANNER_OVERLAP + GAP))
                .px(px(BUBBLE_PADDING_X - EDGE))
                .py(px(BUBBLE_PADDING_Y))
                .rounded(px(theme::PANEL_RADIUS))
                .rounded_bl(px(theme::SMALL_RADIUS))
                .bg(rgb(theme::FIELD))
                .child(self.render_text(Text::Status, "edit-status", "What are you up to?", cx))
        });
        let time = support.time_zone.then(|| self.render_time(cx));
        let labelled = |label: &'static str, section: AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(section_label().child(label))
                .child(section)
                .into_any_element()
        };
        let presences = support
            .presence
            .then(|| labelled("Status", Self::render_presences(&own, cx)));
        let sections = [
            presences,
            time.map(|time| labelled("Local time", time)),
            self.render_footer(status, cx),
        ];
        let card = div()
            .flex()
            .flex_col()
            .w(px(card::WIDTH))
            .rounded(px(theme::PANEL_RADIUS))
            .bg(rgb(theme::SURFACE))
            .child(Self::render_banner(&own, support.banner, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(PADDING))
                    .p(px(PADDING))
                    .mt(px(-BANNER_OVERLAP))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(GAP))
                            .child(Self::render_avatar(&own, support.avatar, cx))
                            .children(bubble),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(GAP / 2.0))
                            .ml(px(-EDGE))
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px(NAME_SIZE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_BRIGHT))
                                    .child(name),
                            )
                            .children(pronouns.map(|pronouns| {
                                div()
                                    .w_full()
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .child(pronouns)
                            }))
                            .child(
                                div()
                                    .px(px(EDGE))
                                    .truncate()
                                    .text_size(px(theme::SMALL_TEXT_SIZE))
                                    .text_color(rgb(theme::MUTED))
                                    .child(SharedString::from(own.user_id.clone())),
                            ),
                    ),
            );
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(PADDING * 2.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(card)
                    .child(hint("Click anything on your profile to change it.")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(SETTINGS_MIN_WIDTH))
                    .gap(px(PADDING * 1.5))
                    .children(sections.into_iter().flatten()),
            )
            .into_any_element()
    }
}
