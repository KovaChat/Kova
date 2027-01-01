mod attachments;
mod bar;
mod card;
mod commands;
mod compose;
mod composer_bar;
mod date;
mod details;
mod dialog;
mod dock;
mod draft;
mod embed;
mod empty;
mod encryption;
mod explore;
mod header;
mod hidden_media;
mod inbox;
mod invites;
mod join;
mod links;
mod location;
mod media;
mod media_cache;
mod members;
mod mention;
mod menu;
mod navigation;
mod page;
mod pane;
mod peek;
mod personal_data;
mod picker;
pub mod player;
mod poll;
mod popover;
mod profile;
mod quote;
mod rail;
mod reason;
mod rights;
mod rooms;
mod scan;
mod screen;
mod search;
mod selection;
mod server;
mod side;
mod sidebar;
mod slides;
mod spaces;
mod switcher;
mod thread;
mod timeline;
mod transfers;
mod updates;
mod user_panel;
mod verification;
mod view;
mod viewer;
mod voice;

use kova_platform::clock::Instant;
use std::{rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FollowMode, KeyBinding, ListAlignment, ListState,
    SharedString, Subscription, Task, Window, actions, prelude::*,
};
use jiff::tz::TimeZone;
use kova_core::{
    Channel, Client, Connection, Draft, ListFollower, MessageId, PreviewLink, RecoveryStatus,
    RoomPreview, RoomSummary, SpaceSummary,
};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    avatar::{Avatar, Avatars},
    call::CallView,
    emoji::{Completion, EmojiPicker, Picked, PickedSticker, PickerClosed},
    gifs::GifBrowser,
    input::{PastedFiles, Submitted, TextInput},
    motion::{Autoscroll, Glide},
    settings::Settings,
};
use compose::Compose;
use media_cache::MediaCache;
use navigation::Navigation;
use timeline::Row;

pub use join::change_for;
pub use media::size_label;
pub use media_cache::image_format;
pub use timeline::{GROUP, Start, format_time, side_time, time_label};

const CONTEXT: &str = "Chat";
const OVERDRAW: f32 = 800.0;
const SIDEBAR_OVERDRAW: f32 = 200.0;

actions!(
    chat,
    [
        NextRoom,
        PreviousRoom,
        NextSpace,
        PreviousSpace,
        CancelCompose,
        EditLast,
        ToggleMembers,
        OpenJoin,
        ToggleSwitcher,
        FocusSearch,
        JumpToDate,
        RecordVoice,
        MarkSpaceRead,
        CopySelection
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-down", NextRoom, Some(CONTEXT)),
        KeyBinding::new("alt-up", PreviousRoom, Some(CONTEXT)),
        KeyBinding::new("alt-shift-down", NextSpace, Some(CONTEXT)),
        KeyBinding::new("alt-shift-up", PreviousSpace, Some(CONTEXT)),
        KeyBinding::new("escape", CancelCompose, Some(CONTEXT)),
        KeyBinding::new("shift-escape", MarkSpaceRead, Some(CONTEXT)),
        KeyBinding::new("ctrl-u", ToggleMembers, Some(CONTEXT)),
        KeyBinding::new(crate::shortcuts::OPEN_JOIN.keys, OpenJoin, Some(CONTEXT)),
        KeyBinding::new("ctrl-k", ToggleSwitcher, Some(CONTEXT)),
        KeyBinding::new("ctrl-f", FocusSearch, Some(CONTEXT)),
        KeyBinding::new("ctrl-j", JumpToDate, Some(CONTEXT)),
        KeyBinding::new("ctrl-shift-r", RecordVoice, Some(CONTEXT)),
        KeyBinding::new("ctrl-up", EditLast, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", CopySelection, Some(CONTEXT)),
    ]);
    menu::bind_keys(cx);
    dock::bind_keys(cx);
    voice::bind_keys(cx);
    inbox::bind_keys(cx);
    slides::bind_keys(cx);
}

pub struct ChatView {
    client: Rc<Client>,
    user_id: SharedString,
    rooms: Vec<RoomSummary>,
    rooms_follow: ListFollower,
    spaces: Vec<SpaceSummary>,
    raw_spaces: Vec<SpaceSummary>,
    adopted: navigation::Adopted,
    channels: Vec<Channel>,
    channels_loaded: bool,
    rooms_loaded: bool,
    place: navigation::RailPlace,
    navigation: Navigation,
    notification_rules: Arc<kova_core::NotificationRules>,
    policies: Arc<kova_core::Policies>,
    show_unjoined_channels: bool,
    hide_muted_rooms: bool,
    show_room_changes: bool,
    last_rooms: FxHashMap<navigation::RailPlace, Arc<str>>,
    open_on_load: bool,
    pending_open: Option<Arc<str>>,
    joining: Vec<Arc<str>>,
    joining_previews: FxHashMap<Arc<str>, Box<RoomPreview>>,
    explore: Option<explore::Explore>,
    space_names: navigation::SpaceNames,
    open_room: Option<RoomSummary>,
    rows: Vec<Row>,
    rows_follow: ListFollower,
    list_state: ListState,
    marks: timeline::Marks,
    focus: timeline::Focus,
    receipts: timeline::Receipts,
    selection: selection::Selection,
    pins: timeline::Pins,
    search: search::Search,
    thread: Option<thread::Thread>,
    thread_list: thread::ThreadList,
    zone: TimeZone,
    loading_history: bool,
    reached_start: bool,
    composer: Entity<TextInput>,
    compose: Compose,
    bar: Glide,
    autoscroll: Autoscroll,
    growing: timeline::Growing,
    media: MediaCache,
    pending: Vec<attachments::Pending>,
    pending_counter: u64,
    embeds: FxHashMap<PreviewLink, embed::EmbedState>,
    viewer: Option<viewer::Viewer>,
    player: Option<player::Player>,
    screen: screen::Screen,
    volume: player::Volume,
    recording: Option<voice::Recording>,
    composer_error: Option<SharedString>,
    roster: members::Roster,
    crowd: members::Crowd,
    side: side::Side,
    members_wanted: bool,
    page: Option<invites::Page>,
    inbox: inbox::Inbox,
    slides: Option<slides::Slides>,
    typing: Vec<Arc<str>>,
    excluded: Option<SharedString>,
    typing_sent: Option<Instant>,
    join_dialog: Option<join::JoinDialog>,
    refocus_composer: bool,
    send_after_probe: bool,
    parked_files: FxHashMap<Arc<str>, Vec<attachments::Pending>>,
    recovery: RecoveryStatus,
    encryption_prompted: bool,
    encryption_dialog: Option<encryption::EncryptionDialog>,
    verification: Option<verification::VerificationView>,
    transfers_shape: u64,
    offers: navigation::Offers,
    menu: Option<menu::ContextMenu>,
    pointed: Option<crate::emoji::CopySource>,
    add_menu: bool,
    connection: Connection,
    popover: Option<popover::Popover>,
    sidebar_list: ListState,
    sorting: Option<server::Sorting>,
    quote: Option<quote::PendingQuote>,
    saved_draft: Draft,
    revealed: FxHashMap<MessageId, FxHashSet<usize>>,
    unfolded: FxHashMap<MessageId, FxHashSet<usize>>,
    unhidden: FxHashSet<Arc<str>>,
    histories: Vec<timeline::History>,
    downloads: FxHashMap<Arc<str>, u8>,
    draft_saving: Option<Task<()>>,
    forwarding: Option<MessageId>,
    dock: Option<dock::Dock>,
    parked_docks: FxHashMap<Arc<str>, dock::Dock>,
    menu_focus: FocusHandle,
    idle_focus: FocusHandle,
    confirm: Option<menu::Confirm>,
    personal_question: Option<personal_data::PersonalQuestion>,
    reason: Option<reason::ReasonDialog>,
    date: Option<date::DateDialog>,
    details: Option<details::Details>,
    card: Option<card::RoomCard>,
    peek: Option<peek::Peek>,
    thread_mentions: Arc<FxHashMap<Arc<str>, u32>>,
    server: server::ServerState,
    pub call: Entity<CallView>,
    pub gifs: Entity<GifBrowser>,
    emoji_picker: Entity<EmojiPicker>,
    switcher: Entity<crate::switcher::Switcher>,
    picker_target: picker::PickerTarget,
    completion: Option<Completion<mention::Suggestion>>,
    mention: mention::MentionState,
    pub avatars: Rc<Avatars>,
    profile: Avatar,
    display_name: SharedString,
    panes: pane::Panes,
    _composer_subscription: Subscription,
}

impl ChatView {
    pub fn new(
        client: Rc<Client>,
        user_id: Arc<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list_state = ListState::new(0, ListAlignment::Bottom, px(OVERDRAW));
        list_state.set_follow_mode(FollowMode::Tail);
        let view = cx.weak_entity();
        list_state.set_scroll_handler(move |event, _, cx| {
            let _ = view.update(cx, |view, _| {
                view.list_scrolled(event);
                if event.visible_range.start == 0 {
                    view.load_older();
                }
            });
        });
        let composer = cx.new(|cx| TextInput::multi_line("Pick a room to start chatting", cx));
        let composer_subscription = cx.subscribe_in(
            &composer,
            window,
            |this, composer, _: &Submitted, window, cx| {
                this.send(composer, window, cx);
            },
        );
        cx.observe_in(&composer, window, |this, composer, window, cx| {
            this.composer_changed(&composer, window, cx)
        })
        .detach();
        let emoji_picker = cx.new(EmojiPicker::new);
        cx.subscribe_in(
            &emoji_picker,
            window,
            |this, _, picked: &Picked, window, cx| this.emoji_picked(picked, window, cx),
        )
        .detach();
        cx.subscribe(&emoji_picker, |this, _, _: &PickerClosed, cx| {
            this.picker_closed(cx)
        })
        .detach();
        cx.subscribe(&emoji_picker, |this, _, picked: &PickedSticker, _| {
            this.sticker_picked(picked)
        })
        .detach();
        let avatars = Rc::new(Avatars::new(client.clone()));
        let call = cx.new(|cx| CallView::new(client.clone(), avatars.clone(), cx));
        cx.observe(&call, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(
            &call,
            window,
            |this, _, shown: &crate::call::ShowCall, window, cx| {
                this.open_anywhere(shown.0.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &call,
            window,
            |this, _, menu: &crate::call::OpenVoiceMenu, window, cx| {
                this.open_voice_menu(
                    menu.user_id.clone(),
                    menu.name.clone(),
                    menu.position,
                    window,
                    cx,
                )
            },
        )
        .detach();
        cx.subscribe(&call, |this, _, _: &crate::call::ToggleSounds, cx| {
            this.toggle_sounds(cx)
        })
        .detach();
        let soundboard = call.read(cx).soundboard.clone();
        cx.observe(&soundboard, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(
            &soundboard,
            window,
            |this, _, menu: &crate::call::OpenSoundMenu, window, cx| {
                this.open_sound_menu(menu, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &soundboard,
            window,
            |this, _, menu: &crate::call::OpenPackMenu, window, cx| {
                this.open_pack_menu(menu, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &soundboard,
            window,
            |this, _, picker: &crate::call::PickSoundEmoji, window, cx| {
                this.open_sound_picker(picker.0, window, cx)
            },
        )
        .detach();
        cx.observe_global::<crate::transfers::Transfers>(|this, cx| this.transfers_changed(cx))
            .detach();
        cx.observe_global::<crate::call::volumes::Volumes>(|_, cx| cx.notify())
            .detach();
        let gifs = cx.new(|cx| GifBrowser::new(client.clone(), composer.clone(), cx));
        cx.subscribe(&gifs, |_, _, _: &crate::gifs::LibraryChanged, cx| {
            cx.notify()
        })
        .detach();
        cx.subscribe(&gifs, |this, _, chosen: &crate::gifs::ChosenGif, cx| {
            this.send_gif(chosen, cx)
        })
        .detach();
        cx.subscribe_in(&composer, window, |this, _, files: &PastedFiles, _, cx| {
            this.paste_files(files, cx)
        })
        .detach();
        cx.observe_global::<Settings>(|this, cx| this.settings_changed(cx))
            .detach();
        cx.observe_global::<crate::profile::ProfileStore>(|this, cx| this.presence_changed(cx))
            .detach();
        cx.observe_global::<crate::people::Accounts>(|_, cx| cx.notify())
            .detach();
        cx.observe_global::<crate::updates::Updates>(|_, cx| cx.notify())
            .detach();
        cx.observe_global::<crate::notifications::Rules>(|this, cx| {
            this.notification_rules = crate::notifications::rules(cx);
            this.rebuild_navigation();
            cx.notify();
        })
        .detach();
        cx.observe_global::<crate::block_lists::BlockLists>(|this, cx| {
            this.policies = crate::block_lists::policies(cx);
            this.rebuild_navigation();
            this.list_state.remeasure();
            cx.notify();
        })
        .detach();
        let notification_rules = crate::notifications::rules(cx);
        cx.observe_global::<crate::people::Nicknames>(|this, cx| {
            if timeline::refresh_nicknames(&mut this.rows, &crate::people::map(cx)) {
                this.refresh_role_names(0..this.rows.len(), cx);
                this.list_state.remeasure();
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                crate::ui::skip_missed_frames(window, cx);
            }
            this.window_activated(window);
        })
        .detach();
        let switcher = switcher::create(window, cx);
        client.room(kova_core::RoomCommand::LoadPlaces);
        let search = search::Search::new(window, cx);
        let focus = composer.focus_handle(cx);
        window.focus(&focus, cx);
        Self {
            avatars,
            profile: Avatar::new(&user_id, None),
            display_name: user_id.clone().into(),
            client,
            user_id: user_id.into(),
            rooms: Vec::new(),
            rooms_follow: ListFollower::default(),
            spaces: Vec::new(),
            raw_spaces: Vec::new(),
            adopted: Vec::new(),
            channels: Vec::new(),
            channels_loaded: true,
            rooms_loaded: false,
            place: navigation::RailPlace::default(),
            navigation: Navigation::build(
                &[],
                &[],
                &[],
                &navigation::RailPlace::Direct,
                true,
                &notification_rules,
                &navigation::SpaceNames::default(),
            ),
            notification_rules,
            policies: crate::block_lists::policies(cx),
            show_unjoined_channels: cx.global::<Settings>().show_unjoined_channels,
            hide_muted_rooms: cx.global::<Settings>().hide_muted_rooms,
            show_room_changes: cx.global::<Settings>().show_room_changes,
            last_rooms: FxHashMap::default(),
            open_on_load: false,
            pending_open: None,
            joining: Vec::new(),
            joining_previews: FxHashMap::default(),
            explore: None,
            space_names: navigation::SpaceNames::default(),
            open_room: None,
            rows: Vec::new(),
            rows_follow: ListFollower::default(),
            marks: timeline::Marks::default(),
            focus: timeline::Focus::default(),
            receipts: timeline::Receipts::default(),
            selection: selection::Selection::default(),
            pins: timeline::Pins::default(),
            search,
            thread: None,
            thread_list: thread::ThreadList::default(),
            list_state,
            zone: TimeZone::system(),
            loading_history: false,
            reached_start: false,
            composer,
            compose: Compose::New,
            bar: Glide::resting(0.0),
            autoscroll: Autoscroll::default(),
            growing: timeline::Growing::default(),
            media: MediaCache::default(),
            pending: Vec::new(),
            parked_files: FxHashMap::default(),
            pending_counter: 0,
            embeds: FxHashMap::default(),
            viewer: None,
            player: None,
            screen: screen::Screen::default(),
            volume: player::Volume::default(),
            recording: None,
            composer_error: None,
            roster: members::Roster::new(cx),
            crowd: members::Crowd::default(),
            side: side::Side::default(),
            members_wanted: cx.global::<Settings>().show_members,
            page: None,
            inbox: inbox::Inbox::new(cx),
            slides: None,
            typing: Vec::new(),
            excluded: None,
            typing_sent: None,
            join_dialog: None,
            refocus_composer: false,
            send_after_probe: false,
            recovery: RecoveryStatus::Unknown,
            encryption_prompted: false,
            encryption_dialog: None,
            verification: None,
            transfers_shape: 0,
            offers: navigation::Offers::default(),
            menu: None,
            pointed: None,
            add_menu: false,
            connection: Connection::Online,
            popover: None,
            sidebar_list: ListState::new(0, ListAlignment::Top, px(SIDEBAR_OVERDRAW)),
            sorting: None,
            quote: None,
            saved_draft: Draft::default(),
            revealed: FxHashMap::default(),
            unfolded: FxHashMap::default(),
            unhidden: FxHashSet::default(),
            histories: Vec::new(),
            forwarding: None,
            dock: None,
            parked_docks: FxHashMap::default(),
            menu_focus: cx.focus_handle(),
            idle_focus: cx.focus_handle(),
            confirm: None,
            personal_question: None,
            date: None,
            reason: None,
            details: None,
            card: None,
            peek: None,
            thread_mentions: Arc::default(),
            downloads: FxHashMap::default(),
            draft_saving: None,
            server: server::ServerState::default(),
            call,
            gifs,
            emoji_picker,
            switcher,
            picker_target: picker::PickerTarget::default(),
            completion: None,
            mention: mention::MentionState::default(),
            panes: pane::Panes::new(cx),
            _composer_subscription: composer_subscription,
        }
    }
}
