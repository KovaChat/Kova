use std::sync::Arc;

use tokio::sync::oneshot;

use crate::{
    AccountCommand, AuthAnswer, GifCommand, MediaDetails, MediaRef, MembershipChange, MessageId,
    UploadSource, calls::CallCommand, login::LoginMethod,
};

pub(crate) enum Command {
    Login {
        homeserver: String,
        method: LoginMethod,
    },
    LoginAgain(LoginMethod),
    CancelLogin,
    QrLogin(crate::QrLoginCommand),
    ResetPassword {
        homeserver: String,
        email: String,
        new_password: String,
        log_out_devices: bool,
    },
    AnswerAuth {
        id: u64,
        answer: AuthAnswer,
    },
    Account(AccountCommand),
    Room(crate::RoomCommand),
    Admin(crate::AdminCommand),
    Identity(crate::IdentityCommand),
    LoadLoginIcon {
        homeserver: String,
        icon: MediaRef,
    },
    Discover(String),
    Logout {
        everywhere: bool,
    },
    SwitchAccount(Arc<str>),
    UnlockStorage(String),
    ForgetLockedStorage,
    ProtectStorage(Option<String>),
    LoadStorageProtection,
    SetKlipyKey(Option<String>),
    SetPrivacy {
        read_receipts: bool,
        typing: bool,
    },
    OpenRoom(Arc<str>),
    CloseRoom,
    #[cfg(feature = "mobile")]
    Reconnect,
    #[cfg(feature = "mobile")]
    RegisterPush(String),
    #[cfg(feature = "mobile")]
    Pushed {
        room_id: String,
        event_id: String,
        done: oneshot::Sender<bool>,
    },
    OpenAt {
        room_id: Arc<str>,
        event_id: Arc<str>,
    },
    LoadNewer,
    SaveDraft {
        room_id: Arc<str>,
        thread_id: Option<Arc<str>>,
        draft: crate::Draft,
    },
    SetIgnored {
        user_id: Arc<str>,
        ignored: bool,
    },
    LoadChannels(Arc<str>),
    LoadMembers(Arc<str>),
    Recover(String),
    EnableRecovery,
    Typing(bool),
    Membership(MembershipChange),
    LoadOlder,
    Send {
        body: String,
        reply_to: Option<MessageId>,
        mentions: Vec<crate::Mention>,
    },
    SendEmote(String),
    SendSticker(crate::Sticker),
    Edit {
        id: MessageId,
        body: String,
        mentions: Vec<crate::Mention>,
    },
    Redact {
        id: MessageId,
        reason: Option<String>,
    },
    Message(crate::MessageCommand),
    Forward {
        id: MessageId,
        room_id: Arc<str>,
    },
    Poll(crate::PollCommand),
    Pin {
        id: MessageId,
        pinned: bool,
    },
    ShowPins(bool),
    React {
        id: MessageId,
        emoji: crate::Emoji,
    },
    LoadMedia {
        media: MediaRef,
        thumbnail: bool,
    },
    LoadAvatar {
        media: MediaRef,
        size: u32,
    },
    Media(crate::MediaCommand),
    Read(crate::Reading),
    Inbox(crate::InboxRequest),
    CloseInbox,
    ListBroken(crate::ListKind),
    Emails(crate::EmailCommand),
    Bridges(crate::BridgeCommand),
    MediaPreviews(crate::MediaPreviewCommand),
    PreviewLink(crate::PreviewLink),
    Policy(crate::PolicyCommand),
    Upload {
        source: UploadSource,
        personal_data: Option<crate::PersonalDataChoice>,
        caption: Option<String>,
        mentions: Vec<crate::Mention>,
        details: Option<MediaDetails>,
    },
    UploadFiles {
        files: Vec<crate::PickedFile>,
        personal_data: Option<crate::PersonalDataChoice>,
    },
    JoinCall(Arc<str>, crate::calls::Arrival),
    AnswerCall,
    DeclineCall,
    Call(CallCommand),
    Sounds(crate::SoundCommand),
    Transfer(crate::TransferCommand),
    LoadCallDevices,
    SetCallDevices(crate::DeviceChoice),
    SetPersonVolumes(Vec<(Arc<str>, crate::PersonVolume)>),
    Gifs(GifCommand),
    Emoji(crate::EmojiCommand),
    Server(crate::ServerCommand),
    Security(crate::SecurityCommand),
    Profile(crate::ProfileCommand),
    SetNickname {
        user_id: Arc<str>,
        nickname: Option<String>,
    },
    LoadPeople,
    Notifications(crate::NotificationCommand),
    Search(Option<crate::SearchRequest>),
    SearchMore,
    Explore(crate::ExploreCommand),
    Thread(crate::ThreadCommand),
    Shutdown(oneshot::Sender<()>),
}
