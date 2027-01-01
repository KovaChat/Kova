// On the web everything stays on the thread of the page, and `Arc` is there for the other platforms.
#![cfg_attr(target_family = "wasm", allow(clippy::arc_with_non_send_sync))]

mod account;
mod account_data;
mod admin;
mod albums;
mod attachment;
mod audio_message;
mod auth;
mod avatar;
mod awake;
mod bridges;
mod browser;
mod calls;
mod client;
mod clock;
mod composer;
mod device_login;
mod device_messages;
mod downloads;
mod drafts;
mod emails;
mod embeds;
mod emoji;
mod encryption;
mod engine;
mod error;
mod event;
mod explore;
mod feed;
mod folders;
mod forward;
mod gallery;
mod gifs;
mod heic;
mod identity;
mod idle;
mod ignored;
mod inbox;
mod link_preview;
mod linkify;
mod links;
mod list_change;
mod login;
mod login_methods;
mod media;
mod media_previews;
mod members;
mod membership;
mod mentions;
mod message_command;
mod message_state;
mod networks;
mod new_version;
mod nicknames;
mod notice;
mod notification_settings;
mod notifications;
mod one_line;
mod originals;
mod outbox;
mod own_account;
mod people;
mod personal_data;
mod pins;
mod playable;
mod policy;
mod polls;
mod privacy;
mod profile;
mod protection;
#[cfg(feature = "mobile")]
mod push;
mod qr_login;
mod quiet;
mod read_marker;
mod recipients;
mod reports;
mod revisions;
mod rich_text;
mod rights;
mod room;
mod room_state;
mod rooms;
mod search;
mod secrets;
mod security;
mod send_order;
mod server;
mod server_features;
mod session;
mod soundboard;
mod spaces;
mod steady;
mod storage;
mod svg;
mod sync;
mod thread_mentions;
mod threads;
mod timeline;
mod timeline_item;
mod transfers;
mod unread;
mod vault;
mod web;
mod word_changes;
mod working;

pub use account::{
    AccountCommand, AccountDetails, AccountEvent, AccountPage, Contact, ContactKind, ServerContact,
    ServerSupport,
};
pub use admin::{AdminCommand, AdminConnection, AdminEvent, AdminUser};
pub use albums::AlbumPart;
pub use attachment::decode_blurhash;
pub use auth::{AuthAnswer, AuthPrompt, AuthStage, Policy};
pub use bridges::{
    Bridge, BridgeChoice, BridgeCommand, BridgeEvent, BridgeLogin, BridgeMethod, BridgeState,
    BridgeStep, has_bridges,
};
#[cfg(any(target_os = "android", target_os = "ios"))]
pub use calls::phone;
pub use calls::{
    AudioApp, BITRATE_720P, BITRATE_1080P, BITRATE_1440P, BITRATE_SOURCE, CallConnection,
    CallElsewhere, CallMember, CallParticipant, CallState, CameraResolution, DEFAULT_VOLUME,
    DeviceChoice, IncomingCall, MAX_VOLUME, MediaDevice, MediaDevices, MediaEncryption,
    PersonVolume, ScreenShare, ShareAudio, ShareFrameRate, ShareOptions, ShareResolution,
    ShareSettings, ShareSource, VideoFeed, VideoFrame,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use calls::{Chime, set_rings};
pub use client::Client;
pub use composer::{
    CommandAction, Composed, SUGGESTION_LIMIT, SlashCommand, Suggestion, command_query,
    finished_shortcode, matching_commands, mention_query, parse_command, shortcode_query,
    suggest_people, suggest_rooms,
};
pub use downloads::{MediaCommand, MediaEvent};
pub use drafts::{Draft, DraftTarget};
pub use emails::{EmailAddress, EmailCommand, EmailEvent};
pub use emoji::{
    EditReport, Emoji, EmojiCategory, EmojiCommand, EmojiEvent, EmojiPack, EmojiSettings,
    ExistingImage, MAX_IMAGE_BYTES, MAX_QUICK_REACTIONS, ManagedPack, PackEdit, PackEntry,
    PackLibrary, PackRef, PackRoom, PackUsage, RoomPacks, SKIN_TONES, ShortcodeProblem, Sticker,
    StickerPack, expand_shortcodes, is_image_file, is_jumbo, search as search_emoji,
    shortcode_from_file_name, shortcode_problem, tone_sample, unicode_shortcode, unique_shortcode,
};
pub use encryption::RecoveryStatus;
pub use error::Error;
pub use event::{
    AccountInfo, Audio, Block, BlockKind, Channel, ChannelKind, Event, File, Fold, Image, Member,
    MemberListing, Message, MessageBody, MessageId, ParentSpace, PreviewLink, Reaction, Reply,
    RichText, RoomSummary, SendState, SpaceSummary, Span, SpanStyle, TimelineItem, Token,
    TokenKind, Video,
};
pub use explore::{DirectoryPage, DirectoryQuery, ExploreCommand, ExploreEvent, PublicRoom};
pub use folders::data_directory;
#[cfg(feature = "mobile")]
pub use folders::set as set_folders;
pub use forward::Forwarded;
pub use gallery::{Gallery, GalleryItem};
pub use gifs::{
    Collection, Embed, EncryptedGif, Favorite, Gif, GifCommand, GifError, GifEvent, GifLibrary,
    ImportFailure, ImportReport, KlipyCategory, KlipyPage, MAX_TILE_SIZE, MIN_TILE_SIZE,
};
pub use heic::{decode_heic, is_heic};
pub use identity::{IdentityCommand, IdentityEvent, IdentityServer, phone_number};
pub use inbox::{InboxChange, InboxEntry, InboxPage, InboxReason, InboxRequest};
pub use link_preview::LinkPreview;
pub use links::{LinkTarget, parse_link};
pub use list_change::{Applied, ListChange, ListFollower, ListKind};
pub use login_methods::{LoginMethods, LoginProvider};
pub use media::decode_upright;
pub use media::{MediaDetails, MediaRef, PickedFile, UploadSource, VideoThumbnail};
pub use media_previews::{
    MediaPreviewCommand, MediaPreviewSettings, MediaPreviews, MediaVisibility, RoomMediaPreviews,
};
pub use membership::MembershipChange;
pub use mentions::Mention;
pub use message_command::{MessageCommand, MessageEvent};
pub use message_state::{Deletion, MessageWarning, Place as MapPlace, UndecryptableReason};
pub use networks::{Network, NetworkField};
pub use new_version::{NewVersion, UpdateChannel};
pub use nicknames::NicknameMap;
pub use notice::{Notice, RoleChange, StateChange, Verb};
pub use notification_settings::{NotificationCommand, NotificationMode, NotificationRules};
pub use one_line::one_line;
pub use people::Person;
pub use personal_data::{PersonalData, PersonalDataChoice, personal_data};
pub use policy::{Policies, PolicyCommand, PolicyKind, PolicyList, PolicyRule};
pub use polls::{MAX_POLL_ANSWERS, MIN_POLL_ANSWERS, Poll, PollAnswer, PollCommand};
pub use profile::{
    AvatarChange, Crop, MutualRoom, OwnProfile, PictureSlot, Presence, PresenceInfo,
    ProfileCommand, ProfileEvent, ProfileSupport, UserCard,
};
pub use qr_login::{QrLoginCommand, QrLoginEvent};
pub use recipients::excluded_sentence;
pub use reports::{
    Crash, Handled, report_crash, report_error, set_crash_reports, set_system_details,
    watch_for_crashes,
};
pub use revisions::Revision;
pub use rich_text::without_small_marks;
pub use rights::RoomRights;
pub use room::{
    Addresses, JoinMode, PeekPage, Places, ReportTarget, RoomCommand, RoomEvent, RoomPlace,
    RoomPreview, RoomRelation, RoomVersion, ServerAccess,
};
pub use search::{SearchHit, SearchHitKind, SearchPage, SearchRequest};
#[cfg(feature = "mobile")]
pub use secrets::{SecretStore, set_store as set_secret_store};
pub use security::{
    Device, LoginCode, QrImage, SasEmoji, ScanFrame, SecurityCommand, SecurityEvent, Verification,
    VerificationId, VerificationStage, decode_qr_code,
};
pub use server::{
    Access, CustomRole, EventLevels, History, LeftOut, LeftOutReason, LevelSlot, Membership,
    Moderation, Permission, Place, Role, Roles, RoomSettings, ServerCommand, ServerEvent,
    ServerMember, SettingsUpdate, SpaceChange, SpacePermission, SpaceReport,
};
pub use server_features::ServerFeatures;
pub use soundboard::{
    MAX_SOUND_SECONDS, Sound, SoundCommand, SoundDraft, SoundEvent, SoundPack, SoundPlace,
    Soundboard,
};
pub use storage::StorageProtection;
pub use sync::Connection;
pub use threads::{ThreadCommand, ThreadEntry, ThreadEvent, ThreadPreview, ThreadSummary};
pub use timeline::{Reading, set_shows_room_changes};
pub use transfers::{Transfer, TransferCommand, TransferStage};
pub use working::Work;

pub const COMMIT: &str = env!("KOVA_COMMIT");
