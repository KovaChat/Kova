use std::{ops::Range, sync::Arc};

use matrix_sdk_ui::timeline::TimelineEventItemId;
use serde::{Deserialize, Serialize};

use crate::{
    CallMember, CallState, Error, ListChange, LoginMethods, MediaRef, NicknameMap, Person,
    RecoveryStatus, ShareOptions,
};

#[derive(Debug)]
pub enum Event {
    LoginRequired,
    StorageLocked {
        wrong_password: bool,
    },
    StorageProtection(crate::StorageProtection),
    LoggedIn {
        user_id: Arc<str>,
    },
    LoginFailed(Error),
    BrowserLogin(Arc<str>),
    OpenLink(Arc<str>),
    Auth(crate::AuthPrompt),
    PasswordReset(Result<(), Error>),
    SessionEnded {
        user_id: Arc<str>,
        can_log_in_again: bool,
    },
    Connection(crate::Connection),
    Account(crate::AccountEvent),
    Room(crate::RoomEvent),
    Admin(crate::AdminEvent),
    Identity(crate::IdentityEvent),
    LoginIcon {
        key: Arc<str>,
        bytes: Option<Arc<[u8]>>,
    },
    DeviceLogin {
        code: Arc<str>,
        url: Arc<str>,
        full_url: Option<Arc<str>>,
    },
    Message(crate::MessageEvent),
    Media(crate::MediaEvent),
    Inbox {
        id: u64,
        page: Result<crate::InboxPage, Error>,
    },
    InboxChanged {
        id: u64,
        changes: Vec<crate::InboxChange>,
    },
    ServerFeatures(crate::ServerFeatures),
    Emails(crate::EmailEvent),
    Bridges(crate::BridgeEvent),
    MediaPreviews(Arc<crate::MediaPreviewSettings>),
    Policies(Arc<crate::Policies>),
    ThreadMentions(Arc<rustc_hash::FxHashMap<Arc<str>, u32>>),
    Missed(Vec<(Arc<str>, u32)>),
    LinkPreview {
        link: PreviewLink,
        preview: Option<Arc<crate::LinkPreview>>,
    },
    LoginMethods(LoginMethods),
    LoggedOut,
    Accounts {
        accounts: Vec<AccountInfo>,
        active: Option<Arc<str>>,
    },
    RoomsLoaded,
    Rooms(Vec<ListChange<RoomSummary>>),
    Draft {
        room_id: Arc<str>,
        thread_id: Option<Arc<str>>,
        draft: crate::Draft,
    },
    Forwarded {
        room_id: Arc<str>,
    },
    IgnoredUsers(Vec<Arc<str>>),
    Spaces(Vec<SpaceSummary>),
    Channels {
        space_id: Arc<str>,
        channels: Vec<Channel>,
    },
    Joined {
        room_id: Arc<str>,
        address: Option<Arc<str>>,
    },
    MembershipFailed {
        error: Error,
        address: Option<Arc<str>>,
    },
    Recovered(Option<Error>),
    Timeline {
        room_id: Arc<str>,
        changes: Vec<ListChange<TimelineItem>>,
    },
    MediaLoaded {
        key: Arc<str>,
        thumbnail: bool,
        bytes: Option<Arc<[u8]>>,
    },
    AvatarLoaded {
        key: Arc<str>,
        size: u32,
        bytes: Option<Arc<[u8]>>,
    },
    Profile {
        name: Option<Arc<str>>,
        avatar: Option<MediaRef>,
    },
    TimelineFocus {
        room_id: Arc<str>,
        event_id: Option<Arc<str>>,
    },
    NewerLoaded {
        room_id: Arc<str>,
        reached_end: bool,
    },
    HistoryLoaded {
        room_id: Arc<str>,
        reached_start: bool,
    },
    UnreadStart {
        room_id: Arc<str>,
        read_until_ms: u64,
        event_id: Option<Arc<str>>,
    },
    Pins {
        room_id: Arc<str>,
        event_ids: Vec<Arc<str>>,
        can_pin: bool,
    },
    PinnedTimeline {
        room_id: Arc<str>,
        changes: Vec<ListChange<TimelineItem>>,
    },
    Members {
        room_id: Arc<str>,
        listing: MemberListing,
    },
    Typing {
        room_id: Arc<str>,
        users: Vec<(Arc<str>, Arc<str>)>,
    },
    Excluded {
        room_id: Arc<str>,
        users: Vec<(Arc<str>, Arc<str>)>,
    },
    Recovery(RecoveryStatus),
    RecoveryKey(Arc<str>),
    Notification {
        direct: bool,
        room_id: Arc<str>,
        sender_id: Arc<str>,
        sender_name: Arc<str>,
        room_name: Arc<str>,
        body: Arc<str>,
        avatar: Option<(Arc<str>, Arc<[u8]>)>,
        thread_id: Option<Arc<str>>,
        quiet: bool,
        invite: bool,
    },
    NotificationRules(Arc<crate::NotificationRules>),
    Call(Option<CallState>),
    IncomingCall(Option<crate::IncomingCall>),
    CallDeclined {
        user_id: Arc<str>,
        name: Arc<str>,
    },
    CallElsewhere(Option<crate::CallElsewhere>),
    Sounds(crate::SoundEvent),
    Transfers(Vec<crate::Transfer>),
    Transfer(crate::Transfer),
    Relay(bool),
    Working(Option<crate::Work>),
    ShareOptions(ShareOptions),
    CallDevices(crate::MediaDevices),
    Gifs(crate::GifEvent),
    Server(crate::ServerEvent),
    Emoji(crate::EmojiEvent),
    Security(crate::SecurityEvent),
    QrLogin(crate::QrLoginEvent),
    Profiles(crate::ProfileEvent),
    Nicknames(Arc<NicknameMap>),
    People(Vec<Person>),
    Explore(crate::ExploreEvent),
    Thread(crate::ThreadEvent),
    Search {
        id: u64,
        page: Result<crate::SearchPage, Error>,
    },
    Failed(Error),
}

#[derive(Clone, Debug, Default)]
pub struct MemberListing {
    pub members: Vec<Member>,
    pub total: u64,
    pub can_redact: bool,
    pub can_mention_room: bool,
    pub can_kick_others: bool,
    pub can_ban_others: bool,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub power_level: i64,
    pub can_kick: bool,
    pub can_ban: bool,
}

#[derive(Clone, Debug)]
pub struct RoomSummary {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub is_direct: bool,
    pub is_space: bool,
    pub is_voice: bool,
    pub encrypted: bool,
    pub newcomers_read_history: bool,
    pub unread_messages: u32,
    pub unread_mentions: u32,
    pub unread_is_estimate: bool,
    pub invited: bool,
    pub invited_by: Option<Arc<str>>,
    pub knocked: bool,
    pub marked_unread: bool,
    pub place: crate::RoomPlace,
    pub replaced_by: Option<Arc<str>>,
    pub replaces: Option<Arc<str>>,
    pub server_notices: bool,
    pub avatar: Option<MediaRef>,
    pub call_members: Vec<CallMember>,
    pub direct_user: Option<Arc<str>>,
    pub topic: Arc<str>,
    pub address: Option<Arc<str>>,
    pub joined_members: u64,
    pub parent_space: Option<ParentSpace>,
    pub rights: Option<crate::RoomRights>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentSpace {
    pub id: Arc<str>,
    pub via: Vec<Arc<str>>,
}

#[derive(Clone, Debug)]
pub struct SpaceSummary {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub rooms: Vec<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub kind: ChannelKind,
    pub is_voice: bool,
    pub parent: Arc<str>,
    pub depth: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelKind {
    Category,
    Room,
}

#[derive(Clone, Debug)]
pub enum TimelineItem {
    DayDivider { timestamp_ms: u64 },
    Message(Box<Message>),
    Notice(Box<crate::Notice>),
    Hidden,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: MessageId,
    pub sender_id: Arc<str>,
    pub sender_name: Arc<str>,
    pub sender_avatar: Option<MediaRef>,
    pub timestamp_ms: u64,
    pub body: MessageBody,
    pub edited: bool,
    pub own: bool,
    pub mentions_me: bool,
    pub state: SendState,
    pub failure: Option<Arc<str>>,
    pub upload_percent: Option<u8>,
    pub warning: Option<crate::MessageWarning>,
    pub editable: bool,
    pub notice: bool,
    pub forwarded: Option<crate::Forwarded>,
    pub reply: Option<Reply>,
    pub reactions: Vec<Reaction>,
    pub thread: Option<crate::ThreadSummary>,
    pub read_by: Vec<Arc<str>>,
    pub links: Vec<PreviewLink>,
    pub media: crate::MediaVisibility,
    pub album: Option<crate::AlbumPart>,
    pub(crate) album_mark: Option<crate::albums::AlbumMark>,
}

impl Message {
    pub(crate) fn has_emoticons(&self) -> bool {
        let text = match &self.body {
            MessageBody::Text { rich, .. } => Some(rich),
            MessageBody::Image(image) => image.caption.as_ref(),
            MessageBody::Video(video) => video.caption.as_ref(),
            MessageBody::Audio(audio) => audio.caption.as_ref(),
            MessageBody::File(file) => file.caption.as_ref(),
            MessageBody::Gallery(gallery) => gallery.caption.as_ref(),
            _ => None,
        };
        text.is_some_and(|rich| {
            let mut spans = rich.blocks.iter().flat_map(|block| &block.spans);
            spans.any(|span| span.emoticon.is_some())
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PreviewLink {
    pub url: Arc<str>,
    pub pictures: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MessageId(pub(crate) TimelineEventItemId);

impl MessageId {
    pub fn event_id(&self) -> Option<&str> {
        match &self.0 {
            TimelineEventItemId::EventId(id) => Some(id.as_str()),
            TimelineEventItemId::TransactionId(_) => None,
        }
    }

    #[cfg(feature = "mobile")]
    pub fn value(&self) -> &str {
        match &self.0 {
            TimelineEventItemId::EventId(id) => id.as_str(),
            TimelineEventItemId::TransactionId(id) => id.as_str(),
        }
    }

    #[cfg(feature = "mobile")]
    pub fn from_value(value: &str, sent: bool) -> Self {
        match matrix_sdk::ruma::EventId::parse(value) {
            Ok(id) if sent => Self(TimelineEventItemId::EventId(id)),
            _ => Self(TimelineEventItemId::TransactionId(value.into())),
        }
    }
}

#[derive(Clone, Debug)]
pub enum MessageBody {
    Text {
        plain: Arc<str>,
        rich: Arc<RichText>,
    },
    Image(Image),
    Video(Video),
    Audio(Audio),
    File(File),
    Gallery(crate::Gallery),
    Poll(crate::Poll),
    Location {
        place: Option<crate::MapPlace>,
        text: Arc<str>,
    },
    Undecryptable(crate::UndecryptableReason),
    Redacted(crate::Deletion),
    Unsupported,
}

#[derive(Clone, Debug)]
pub struct Image {
    pub media: MediaRef,
    pub name: Arc<str>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: Option<u64>,
    pub animated: bool,
    pub blurhash: Option<Arc<str>>,
    pub caption: Option<Arc<RichText>>,
    pub sticker: bool,
}

#[derive(Clone, Debug)]
pub struct Video {
    pub media: MediaRef,
    pub poster: Option<MediaRef>,
    pub name: Arc<str>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: Option<u64>,
    pub duration_ms: Option<u64>,
    pub blurhash: Option<Arc<str>>,
    pub caption: Option<Arc<RichText>>,
}

#[derive(Clone, Debug)]
pub struct Audio {
    pub media: MediaRef,
    pub name: Arc<str>,
    pub size: Option<u64>,
    pub duration_ms: Option<u64>,
    pub waveform: Option<Arc<[u16]>>,
    pub voice: bool,
    pub caption: Option<Arc<RichText>>,
}

#[derive(Clone, Debug)]
pub struct File {
    pub media: MediaRef,
    pub name: Arc<str>,
    pub size: Option<u64>,
    pub caption: Option<Arc<RichText>>,
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub event_id: Arc<str>,
    pub sender_id: Option<Arc<str>>,
    pub sender_name: Option<Arc<str>>,
    pub text: Option<Arc<str>>,
}

#[derive(Clone, Debug)]
pub struct Reaction {
    pub key: Arc<str>,
    pub count: u32,
    pub mine: bool,
    pub media: Option<MediaRef>,
    pub senders: Arc<[Arc<str>]>,
}

#[derive(Clone, Debug, Default)]
pub struct RichText {
    pub blocks: Vec<Block>,
    pub previews: Vec<Arc<str>>,
}

#[derive(Clone, Debug, Default)]
pub struct Block {
    pub kind: BlockKind,
    pub spans: Vec<Span>,
    pub indent: u8,
    pub number: Option<u32>,
    pub done: Option<bool>,
    pub level: u8,
    pub language: Option<Arc<str>>,
    pub tokens: Vec<Token>,
    pub fold: Option<Fold>,
    pub quotes: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Function,
    Added,
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fold {
    pub end: usize,
    pub hidden_lines: usize,
}

impl Fold {
    pub fn label(&self) -> String {
        match self.hidden_lines {
            0 => "Show more".to_owned(),
            1 => "Show 1 more line".to_owned(),
            lines => format!("Show {lines} more lines"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlockKind {
    #[default]
    Paragraph,
    Heading,
    Quote,
    Code,
    ListItem,
    TableHeader,
    TableRow,
    Rule,
    Small,
}

#[derive(Clone, Debug)]
pub struct Span {
    pub text: Arc<str>,
    pub style: SpanStyle,
    pub link: Option<Arc<str>>,
    pub emoticon: Option<MediaRef>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub underline: bool,
    pub spoiler: bool,
    pub superscript: bool,
    pub subscript: bool,
    pub math: bool,
    pub color: Option<u32>,
    pub background: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendState {
    Sending,
    Failed,
    Sent,
}

#[derive(Clone, Debug)]
pub struct AccountInfo {
    pub id: Arc<str>,
    pub user_id: Arc<str>,
    pub homeserver: Arc<str>,
    pub name: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
}
