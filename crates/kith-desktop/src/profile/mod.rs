mod banner;
pub mod card;
mod crop;
mod editor;
mod nickname;
mod overlay;
mod presence;
mod server;
mod shared_rooms;
mod time;

use std::{rc::Rc, sync::Arc};

use gpui::{
    App, BorrowAppContext, Entity, FocusHandle, Global, KeyBinding, Pixels, Point, SharedString,
    Window, actions,
};
use jiff::{Timestamp, tz::TimeZone};
use kith_core::{
    Client, OwnProfile, Presence, PresenceInfo, ProfileCommand, ProfileEvent, ProfileSupport,
};
use rustc_hash::FxHashMap;

use crate::{
    avatar::{Avatar, Avatars},
    errors,
    settings::Settings,
};

use card::{CardView, OpenCard};

pub use banner::loaded as banner_loaded;
pub use card::WIDTH as CARD_WIDTH;
pub use editor::{EditorClosed, ProfileEditor, close_editor, open_editor};
pub use nickname::edit as edit_nickname;
pub use overlay::render_overlay;
pub use presence::{PRESENCES, PresenceLine, is_online, status_dot, with_dot};
pub use server::open as open_server_profile;

const CONTEXT: &str = "Profile";

actions!(profile, [CloseProfile]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseProfile, Some(CONTEXT))]);
}

pub struct ProfileStore {
    client: Rc<Client>,
    user_id: Arc<str>,
    support: ProfileSupport,
    presence: FxHashMap<Arc<str>, PresenceInfo>,
    revision: u64,
    watched: Vec<Arc<str>>,
    card: Option<OpenCard>,
    server: Option<server::SpaceProfile>,
    nickname: Option<nickname::NicknameField>,
    own: Option<OwnProfile>,
    own_status: Option<PresenceLine>,
    editor: Option<Entity<editor::ProfileEditor>>,
    status: Option<SharedString>,
    focus: FocusHandle,
    avatars: Avatars,
    banners: banner::Banners,
}

impl Global for ProfileStore {}

impl ProfileStore {
    pub fn new(client: Rc<Client>, cx: &mut App) -> Self {
        Self {
            avatars: Avatars::new(client.clone()),
            banners: banner::Banners::default(),
            client,
            user_id: Arc::default(),
            support: ProfileSupport::default(),
            presence: FxHashMap::default(),
            revision: 0,
            watched: Vec::new(),
            card: None,
            server: None,
            nickname: None,
            own: None,
            own_status: None,
            editor: None,
            status: None,
            focus: cx.focus_handle(),
        }
    }

    pub fn presence(&self, user_id: &str) -> Option<Presence> {
        self.presence_map()?.get(user_id).map(|info| info.presence)
    }

    pub fn presence_map(&self) -> Option<&FxHashMap<Arc<str>, PresenceInfo>> {
        self.support.presence.then_some(&self.presence)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn own_status(&self) -> Option<&PresenceLine> {
        self.own_status.as_ref()
    }

    pub fn own(&self) -> Option<&OwnProfile> {
        self.own.as_ref()
    }

    pub fn banner(&self, media: &kith_core::MediaRef) -> Option<gpui::Img> {
        self.banners.render(media)
    }

    pub fn avatars(&self) -> &Avatars {
        &self.avatars
    }

    fn presence_line(&self, user_id: &str) -> Option<PresenceLine> {
        self.presence_map()?
            .get(user_id)
            .map(|info| PresenceLine::new(info, Timestamp::now()))
    }
}

pub fn handle(event: ProfileEvent, window: Option<&mut Window>, cx: &mut App) {
    let clock_24h = cx.global::<Settings>().clock_24h;
    match event {
        ProfileEvent::Support(support) => cx.update_global::<ProfileStore, _>(|store, _| {
            store.support = support;
            store.revision += 1;
        }),
        ProfileEvent::Card(loaded) => {
            cx.update_global::<ProfileStore, _>(|store, _| {
                if let Some(card) = &mut store.card
                    && card.user_id == loaded.user_id
                {
                    card.view = CardView::from_card(
                        &loaded,
                        card.server_id.is_some(),
                        &TimeZone::system(),
                        clock_24h,
                        Timestamp::now(),
                    );
                }
            });
            banner::sync(cx);
        }
        ProfileEvent::Presence(changes) => cx.update_global::<ProfileStore, _>(|store, _| {
            store.presence.extend(changes);
            store.revision += 1;
            if let Some(user_id) = store.card.as_ref().map(|card| card.user_id.clone()) {
                let line = store.presence_line(&user_id);
                if let Some(card) = &mut store.card {
                    card.presence = line;
                }
            }
        }),
        ProfileEvent::Own(own) => {
            let editor = cx.update_global::<ProfileStore, _>(|store, _| {
                store.own = Some(own.clone());
                store.editor.clone()
            });
            banner::sync(cx);
            if let (Some(editor), Some(window)) = (editor, window) {
                editor.update(cx, |editor, cx| editor.fill(&own, window, cx));
            }
        }
        ProfileEvent::OwnStatus { presence, status } => {
            cx.update_global::<ProfileStore, _>(|store, _| {
                store.own_status = Some(PresenceLine::own(presence, status.clone()));
                if let Some(own) = &mut store.own {
                    own.presence = presence;
                    own.status = status;
                }
            });
        }
        ProfileEvent::Saved => cx.update_global::<ProfileStore, _>(|store, _| {
            store.status = Some("Saved.".into());
            if store.server.as_ref().is_some_and(|dialog| dialog.busy) {
                store.server = None;
            }
        }),
        ProfileEvent::Failed(error) => cx.update_global::<ProfileStore, _>(|store, _| {
            store.status = Some(errors::sentence(&error));
            if let Some(dialog) = &mut store.server {
                dialog.busy = false;
            }
        }),
    }
}

pub fn avatar_loaded(
    key: &Arc<str>,
    size: u32,
    bytes: Option<&[u8]>,
    window: &mut Window,
    cx: &mut App,
) {
    let released = cx
        .global::<ProfileStore>()
        .avatars
        .loaded(key.clone(), size, bytes);
    for image in released {
        cx.drop_image(image, Some(window));
    }
}

pub fn load_own(cx: &mut App) {
    let store = cx.global::<ProfileStore>();
    if store.own.is_none() {
        store.client.profile(ProfileCommand::LoadOwn);
    }
}

pub fn forget_failed_images(cx: &mut App) {
    cx.global::<ProfileStore>().avatars.forget_failed();
    banner::sync(cx);
}

pub fn watch_presence(users: Vec<Arc<str>>, cx: &mut App) {
    if cx.global::<ProfileStore>().watched == users {
        return;
    }
    cx.update_global::<ProfileStore, _>(|store, _| {
        store.watched = users.clone();
        store.client.profile(ProfileCommand::WatchPresence(users));
    });
}

pub struct CardRequest {
    pub user_id: Arc<str>,
    pub name: SharedString,
    pub avatar: Avatar,
    pub room_id: Option<Arc<str>>,
    pub server_id: Option<Arc<str>>,
    pub position: Point<Pixels>,
}

pub fn open_card(request: CardRequest, window: &mut Window, cx: &mut App) {
    let focus = cx.update_global::<ProfileStore, _>(|store, _| {
        store.client.profile(ProfileCommand::LoadCard {
            user_id: request.user_id.clone(),
            room_id: request.room_id,
            server_id: request.server_id.clone(),
        });
        store.server = None;
        store.nickname = None;
        store.card = Some(OpenCard {
            presence: store.presence_line(&request.user_id),
            view: CardView::placeholder(&request.user_id, request.name, request.avatar),
            user_id: request.user_id,
            position: request.position,
            copied: false,
            server_id: request.server_id,
            mutual: None,
        });
        store.focus.clone()
    });
    window.focus(&focus, cx);
}

pub fn reset(user_id: Arc<str>, cx: &mut App) {
    cx.update_global::<ProfileStore, _>(|store, _| {
        store.user_id = user_id;
        store.support = ProfileSupport::default();
        store.presence.clear();
        store.revision += 1;
        store.watched.clear();
        store.card = None;
        store.server = None;
        store.nickname = None;
        store.own = None;
        store.own_status = None;
        store.editor = None;
        store.status = None;
    });
    banner::sync(cx);
}

pub fn release(cx: &mut App) {
    watch_presence(Vec::new(), cx);
    close(cx);
    cx.update_global::<ProfileStore, _>(|store, _| {
        store.editor = None;
        store.avatars = Avatars::new(store.client.clone());
    });
    banner::clear(cx);
}

pub fn close(cx: &mut App) -> bool {
    let open = cx.update_global::<ProfileStore, _>(|store, _| {
        let open = store.card.take().is_some()
            | store.server.take().is_some()
            | store.nickname.take().is_some();
        store.status = None;
        open
    });
    if open {
        banner::sync(cx);
    }
    open
}
