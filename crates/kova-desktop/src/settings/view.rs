use std::rc::Rc;

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, SharedString,
    Subscription, Window, div, prelude::*, rgb,
};
use kova_core::{
    AccountCommand, AccountDetails, AdminUser, Bridge, BridgeCommand, Client, EmailCommand,
    ExploreCommand, GifCommand, IdentityCommand, IdentityServer, MIN_TILE_SIZE, Person,
    RecoveryStatus, SecurityCommand, StorageProtection, TransferCommand,
};

use crate::{
    emoji::{EmojiManager, EmojiPicker, EmojiStore, Picked},
    input::{Submitted, TextInput},
    people,
    profile::ProfileStore,
    theme,
    ui::{
        PAGE_WIDTH, SliderTrack, is_compact, nav_group, nav_head, nav_row, page_back, page_close,
        page_content, page_nav,
    },
};

use super::{
    CloseSettings, Settings, block_lists::BlockListFields, bridge_login::BridgeLoginDialog,
    emails::Emails, login_code::ShownCode, prompt::Prompt, recovery_key::ShownKey,
    sessions::Session,
};

pub const CONTEXT: &str = "Settings";
const STATUS_GAP: f32 = 8.0;
const STATUS_PADDING_X: f32 = 12.0;
const STATUS_PADDING_Y: f32 = 8.0;
const CONTENT_BOTTOM: f32 = 40.0;
const VERSION_INSET: f32 = 22.0;
pub const VERSION: &str = concat!("Kova ", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Accounts,
    Bridges,
    Account,
    Privacy,
    Encryption,
    Sessions,
    Identity,
    BlockLists,
    Homeserver,
    Appearance,
    Notifications,
    Voice,
    Gifs,
    Emoji,
    Shortcuts,
    Advanced,
    Support,
    About,
}

type NavItem = (Section, &'static str);

const NAV_GROUPS: [(&str, &[NavItem]); 2] = [
    (
        "Account",
        &[
            (Section::Accounts, "Accounts"),
            (Section::Bridges, "Other chat apps"),
            (Section::Account, "Login and contact"),
            (Section::Privacy, "Privacy"),
            (Section::Encryption, "Encryption"),
            (Section::Sessions, "Sessions"),
            (Section::Identity, "Being found"),
            (Section::BlockLists, "Block lists"),
            (Section::Homeserver, "Homeserver"),
        ],
    ),
    (
        "App",
        &[
            (Section::Appearance, "Appearance"),
            (Section::Notifications, "Notifications"),
            (Section::Voice, "Voice and video"),
            (Section::Gifs, "GIFs"),
            (Section::Emoji, "Emoji"),
            (Section::Shortcuts, "Keyboard shortcuts"),
            (Section::Advanced, "Advanced"),
            (Section::Support, "Support Kova"),
            (Section::About, "About"),
        ],
    ),
];

pub enum SettingsEvent {
    Close,
    AddAccount,
}

pub struct SettingsView {
    pub(super) client: Rc<Client>,
    pub(super) sessions: Option<Vec<Session>>,
    pub(super) recovery: RecoveryStatus,
    pub(super) keys: Option<(bool, bool)>,
    pub(super) verified_only: Option<bool>,
    pub(super) shown_key: ShownKey,
    pub qr_login_offered: bool,
    pub(super) login_code: Option<ShownCode>,
    pub(super) emails: Emails,
    pub(super) bridges: Option<Vec<Bridge>>,
    pub(super) bridge_login: Option<(Entity<BridgeLoginDialog>, Subscription)>,
    pub(super) section: Section,
    nav_open: bool,
    pub(super) klipy: Entity<TextInput>,
    pub(super) font: Entity<TextInput>,
    pub(super) keyword: Entity<TextInput>,
    pub status: Option<SharedString>,
    pub relay: Option<bool>,
    pub(super) tile_size: u16,
    pub(super) tile_slider: SliderTrack,
    pub(super) gif_import_open: bool,
    pub(super) account: Option<AccountDetails>,
    pub(super) facts: Vec<(&'static str, SharedString)>,
    pub protection: Option<StorageProtection>,
    pub(super) support: Vec<SharedString>,
    pub(super) admin: Option<AdminUser>,
    pub(super) admin_user: Entity<TextInput>,
    pub(super) identity: Option<IdentityServer>,
    pub(super) identity_server: Entity<TextInput>,
    pub(super) block_lists: BlockListFields,
    pub ignored: Vec<Person>,
    pub(super) prompt: Option<Prompt>,
    #[cfg(not(target_family = "wasm"))]
    pub(super) autostart: bool,
    pub(super) devices: Option<kova_core::MediaDevices>,
    focus_handle: FocusHandle,
    pub(super) picker: Entity<EmojiPicker>,
    pub(super) emoji_manager: Entity<EmojiManager>,
    _subscriptions: [Subscription; 11],
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl SettingsView {
    pub fn new(client: Rc<Client>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let font_family = cx.global::<Settings>().font_family.clone();
        let font = cx.new(|cx| TextInput::new(font_family, false, cx));
        let picker = cx.new(EmojiPicker::new);
        let keyword = cx.new(|cx| TextInput::new("Keyword", false, cx));
        let admin_user = cx.new(|cx| TextInput::new("@name:example.org", false, cx));
        let identity_server = cx.new(|cx| TextInput::new("identity.example.org", false, cx));
        let block_lists = BlockListFields::new(window, cx);
        let subscriptions = [
            cx.subscribe_in(&keyword, window, |this, _, _: &Submitted, window, cx| {
                this.add_keyword(window, cx)
            }),
            cx.subscribe(&admin_user, |this, _, _: &Submitted, cx| {
                this.look_up_account(cx)
            }),
            cx.subscribe(&identity_server, |this, _, _: &Submitted, cx| {
                this.enter_identity_server(cx)
            }),
            cx.subscribe(&picker, |this, _, picked: &Picked, cx| {
                this.add_quick_reaction(picked.emoji.clone(), cx)
            }),
            cx.observe_global::<EmojiStore>(|this, cx| {
                if crate::emoji::take_open_manager(cx) {
                    this.section = Section::Emoji;
                }
                cx.notify()
            }),
            cx.observe_global::<ProfileStore>(|_, cx| cx.notify()),
            cx.observe_global::<people::Accounts>(|_, cx| cx.notify()),
            cx.observe_global::<people::HomeserverAdmin>(|_, cx| cx.notify()),
            cx.observe_global::<crate::notifications::Rules>(|_, cx| cx.notify()),
            cx.observe_global::<crate::media_previews::Known>(|_, cx| cx.notify()),
            cx.observe_global::<crate::updates::Updates>(|_, cx| cx.notify()),
        ];
        crate::profile::load_own(cx);
        client.load_storage_protection();
        Self {
            client,
            sessions: None,
            recovery: RecoveryStatus::Unknown,
            keys: None,
            verified_only: None,
            shown_key: ShownKey::default(),
            qr_login_offered: false,
            login_code: None,
            emails: Emails::default(),
            bridges: None,
            bridge_login: None,
            section: if crate::emoji::take_open_manager(cx) {
                Section::Emoji
            } else {
                Section::Accounts
            },
            nav_open: true,
            klipy: cx.new(|cx| TextInput::new("Klipy API key", true, cx)),
            font,
            keyword,
            status: None,
            relay: None,
            tile_size: MIN_TILE_SIZE,
            tile_slider: SliderTrack::default(),
            gif_import_open: false,
            account: None,
            facts: super::about::facts(window, cx),
            protection: None,
            support: Vec::new(),
            admin: None,
            admin_user,
            identity: None,
            identity_server,
            block_lists,
            ignored: Vec::new(),
            prompt: None,
            #[cfg(not(target_family = "wasm"))]
            autostart: crate::autostart::is_enabled(),
            devices: None,
            focus_handle: cx.focus_handle(),
            picker,
            emoji_manager: cx.new(|cx| EmojiManager::new(None, cx)),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn update(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        let mut settings = cx.global::<Settings>().clone();
        let devices = settings.device_choice();
        change(&mut settings);
        if settings.device_choice() != devices {
            self.client.set_call_devices(settings.device_choice());
        }
        self.client
            .set_privacy(settings.read_receipts, settings.typing_notices);
        self.client.set_shows_notifications(settings.notifications);
        kova_core::set_rings(settings.call_sounds);
        kova_core::set_shows_room_changes(settings.show_room_changes);
        self.client
            .set_hides_address(settings.hide_address_in_calls, settings.hide_address);
        self.status = settings
            .save()
            .err()
            .map(|error| format!("Couldn't save settings: {error}").into());
        super::install(settings, cx);
        cx.refresh_windows();
        cx.notify();
    }

    pub fn select(&mut self, section: Section, cx: &mut Context<Self>) {
        if matches!(section, Section::Encryption | Section::Sessions) {
            self.client.security(SecurityCommand::LoadDevices);
        }
        if matches!(
            section,
            Section::Account | Section::Identity | Section::About
        ) {
            self.client.account(AccountCommand::Load);
        }
        if section == Section::Identity {
            self.client.identity(IdentityCommand::Load);
        }
        if section == Section::Bridges {
            self.client.bridges(BridgeCommand::Load);
        }
        if section == Section::Notifications {
            self.client.emails(EmailCommand::Load);
        }
        if section == Section::Privacy {
            self.client.explore(ExploreCommand::LoadIgnored);
            self.client.transfer(TransferCommand::CheckRelay);
        }
        if section == Section::Gifs {
            self.client.gifs(GifCommand::LoadLibrary);
        }
        if section == Section::Voice {
            self.client.load_call_devices();
        }
        self.section = section;
        self.shown_key = ShownKey::default();
        self.login_code = None;
        self.prompt = None;
        self.nav_open = false;
        self.status = None;
        cx.notify();
    }

    pub(super) fn shown_section(&self, cx: &App) -> Section {
        match self.section {
            Section::Homeserver if !people::is_homeserver_admin(cx) => Section::Accounts,
            section => section,
        }
    }

    fn render_nav(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut nav = page_nav("settings-nav", compact).child(nav_head("Settings".into()));
        let admin = people::is_homeserver_admin(cx);
        let shown = |(section, _): &&NavItem| match section {
            Section::Homeserver => admin,
            _ => true,
        };
        let current = self.shown_section(cx);
        for (group, sections) in NAV_GROUPS {
            nav = nav
                .child(nav_group(group))
                .children(sections.iter().filter(shown).map(|(section, label)| {
                    let section = *section;
                    nav_row(label, current == section)
                        .on_click(cx.listener(move |this, _, _, cx| this.select(section, cx)))
                        .child(*label)
                }));
        }
        nav.child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .px(px(VERSION_INSET))
                    .py(px(STATUS_PADDING_X))
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::DIM))
                    .child(VERSION),
            )
            .into_any_element()
    }

    fn render_status(&self) -> Option<Div> {
        let status = self.status.clone()?;
        Some(
            div()
                .flex()
                .flex_none()
                .gap(px(STATUS_GAP))
                .w(px(PAGE_WIDTH))
                .max_w_full()
                .mb(px(STATUS_PADDING_X))
                .px(px(STATUS_PADDING_X))
                .py(px(STATUS_PADDING_Y))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .child(div().flex_1().min_w_0().whitespace_normal().child(status)),
        )
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.render_section(cx);
        let compact = is_compact(window);
        let back = compact.then(|| {
            page_back("settings-back", "All settings").on_click(cx.listener(|this, _, _, cx| {
                this.nav_open = true;
                cx.notify();
            }))
        });
        let close = page_close("close-settings")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)));
        div()
            .id("settings")
            .occlude()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseSettings, window, cx| {
                let emoji = this.emoji_manager.clone();
                if this.section == Section::Emoji
                    && emoji.update(cx, |manager, cx| manager.close_layer(cx))
                {
                    let focus = this.focus_handle(cx);
                    window.focus(&focus, cx);
                } else if !this.close_bridge_login(window, cx) && !this.close_prompt(window, cx) {
                    cx.emit(SettingsEvent::Close)
                }
            }))
            .absolute()
            .inset_0()
            .flex()
            .bg(rgb(theme::BACKGROUND))
            .when(!compact || self.nav_open, |this| {
                this.child(self.render_nav(compact, cx))
            })
            .when(!compact || !self.nav_open, |this| {
                this.child(
                    page_content(page.title, page.description, back)
                        .children(self.render_status())
                        .child(
                            div()
                                .id(page.title)
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .when(!page.wide, |this| this.w(px(PAGE_WIDTH)))
                                        .max_w_full()
                                        .pb(px(CONTENT_BOTTOM))
                                        .children(page.content),
                                ),
                        ),
                )
            })
            .child(close)
            .child(self.picker.clone())
            .children(self.render_prompt(cx))
            .children(self.bridge_login.as_ref().map(|(dialog, _)| dialog.clone()))
    }
}
