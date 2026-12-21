use std::collections::HashMap;

use super::*;

record! {
    out AccountInfo {
        id: String,
        user_id: String,
        homeserver: String,
        name: Option<String>,
        avatar: Option<MediaRef>,
    }
}

record! {
    out Audio {
        media: MediaRef,
        name: String,
        size: Option<u64>,
        duration_ms: Option<u64>,
        waveform: Option<Vec<u16>>,
        voice: bool,
        caption: Option<RichText>,
    }
}

record! {
    out Work {
        label: String,
        can_cancel: bool,
        since_ms: u64,
    }
}

choice! {
    out BlockKind {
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
}

record! {
    out Channel {
        id: String,
        name: String,
        kind: ChannelKind,
        is_voice: bool,
        parent: String,
        depth: u8,
    }
}

choice! {
    both ChannelKind {
        Category,
        Room,
    }
}

choice! {
    out Event {
        LoginRequired,
        StorageLocked { wrong_password: bool },
        StorageProtection(value: StorageProtection),
        LoggedIn { user_id: String },
        LoginFailed(value: Problem),
        BrowserLogin(value: String),
        OpenLink(value: String),
        Auth(value: AuthPrompt),
        PasswordReset(value: DoneAnswer),
        SessionEnded { user_id: String, can_log_in_again: bool },
        Connection(value: Connection),
        Account(value: AccountEvent),
        Room(value: RoomEvent),
        Admin(value: AdminEvent),
        Identity(value: IdentityEvent),
        LoginIcon { key: String, bytes: Option<Vec<u8>> },
        DeviceLogin { code: String, url: String, full_url: Option<String> },
        Message(value: MessageEvent),
        Media(value: MediaEvent),
        Inbox { id: u64, page: InboxAnswer },
        InboxChanged { id: u64, changes: Vec<InboxChange> },
        MediaPreviews(value: MediaPreviewSettings),
        ServerFeatures(value: ServerFeatures),
        Emails(value: EmailEvent),
        Bridges(value: BridgeEvent),
        Policies(value: Policies),
        ThreadMentions(value: HashMap<String, u32>),
        Missed(value: Vec<RoomCount>),
        LinkPreview { link: PreviewLink, preview: Option<LinkPreview> },
        LoginMethods(value: LoginMethods),
        LoggedOut,
        Accounts { accounts: Vec<AccountInfo>, active: Option<String> },
        RoomsLoaded,
        Rooms(value: Vec<RoomChange>),
        Draft { room_id: String, thread_id: Option<String>, draft: Draft },
        Forwarded { room_id: String },
        IgnoredUsers(value: Vec<String>),
        Spaces(value: Vec<SpaceSummary>),
        Channels { space_id: String, channels: Vec<Channel> },
        Joined { room_id: String, address: Option<String> },
        MembershipFailed { error: Problem, address: Option<String> },
        Recovered(value: Option<Problem>),
        Timeline { room_id: String, changes: Vec<TimelineChange> },
        MediaLoaded { key: String, thumbnail: bool, bytes: Option<Vec<u8>> },
        AvatarLoaded { key: String, size: u32, bytes: Option<Vec<u8>> },
        Profile { name: Option<String>, avatar: Option<MediaRef> },
        TimelineFocus { room_id: String, event_id: Option<String> },
        NewerLoaded { room_id: String, reached_end: bool },
        HistoryLoaded { room_id: String, reached_start: bool },
        UnreadStart { room_id: String, read_until_ms: u64, event_id: Option<String> },
        Pins { room_id: String, event_ids: Vec<String>, can_pin: bool },
        PinnedTimeline { room_id: String, changes: Vec<TimelineChange> },
        Members { room_id: String, listing: MemberListing },
        Typing { room_id: String, users: Vec<NamePair> },
        Excluded { room_id: String, users: Vec<NamePair> },
        Recovery(value: RecoveryStatus),
        RecoveryKey(value: String),
        Notification { direct: bool, room_id: String, sender_id: String, sender_name: String, room_name: String, body: String, avatar: Option<KeyedBytes>, thread_id: Option<String>, quiet: bool, invite: bool },
        NotificationRules(value: NotificationRules),
        Call(value: Option<CallState>),
        IncomingCall(value: Option<IncomingCall>),
        CallDeclined { user_id: String, name: String },
        CallElsewhere(value: Option<CallElsewhere>),
        Sounds(value: SoundEvent),
        Transfers(value: Vec<Transfer>),
        Transfer(value: Transfer),
        Relay(value: bool),
        Working(value: Option<Work>),
        ShareOptions(value: ShareOptions),
        CallDevices(value: MediaDevices),
        Gifs(value: GifEvent),
        Server(value: ServerEvent),
        Emoji(value: EmojiEvent),
        Security(value: SecurityEvent),
        QrLogin(value: QrLoginEvent),
        Profiles(value: ProfileEvent),
        Nicknames(value: HashMap<String, String>),
        People(value: Vec<Person>),
        Explore(value: ExploreEvent),
        Thread(value: ThreadEvent),
        Search { id: u64, page: SearchAnswer },
        Failed(value: Problem),
    }
}

record! {
    out File {
        media: MediaRef,
        name: String,
        size: Option<u64>,
        caption: Option<RichText>,
    }
}

record! {
    out Image {
        media: MediaRef,
        name: String,
        width: Option<u32>,
        height: Option<u32>,
        size: Option<u64>,
        animated: bool,
        blurhash: Option<String>,
        caption: Option<RichText>,
        sticker: bool,
    }
}

record! {
    both Member {
        user_id: String,
        name: String,
        avatar: Option<MediaRef>,
        power_level: i64,
        can_kick: bool,
        can_ban: bool,
    }
}

record! {
    out MemberListing {
        members: Vec<Member>,
        total: u64,
        can_redact: bool,
        can_mention_room: bool,
        can_kick_others: bool,
        can_ban_others: bool,
    }
}

record! {
    out Message {
        id: MessageId,
        sender_id: String,
        sender_name: String,
        sender_avatar: Option<MediaRef>,
        timestamp_ms: u64,
        body: MessageBody,
        edited: bool,
        own: bool,
        mentions_me: bool,
        state: SendState,
        failure: Option<String>,
        upload_percent: Option<u8>,
        warning: Option<MessageWarning>,
        editable: bool,
        notice: bool,
        forwarded: Option<Forwarded>,
        reply: Option<Reply>,
        reactions: Vec<Reaction>,
        thread: Option<ThreadSummary>,
        read_by: Vec<String>,
        link: Option<PreviewLink>,
        media: MediaVisibility,
        album: Option<AlbumPart>,
    }
}

choice! {
    out MessageBody {
        Text { plain: String, rich: RichText },
        Image(value: Image),
        Video(value: Video),
        Audio(value: Audio),
        File(value: File),
        Gallery(value: Gallery),
        Poll(value: Poll),
        Location { place: Option<MapPlace>, text: String },
        Undecryptable(value: UndecryptableReason),
        Redacted(value: Deletion),
        Unsupported,
    }
}

record! {
    both ParentSpace {
        id: String,
        via: Vec<String>,
    }
}

record! {
    out Reaction {
        key: String,
        count: u32,
        mine: bool,
        media: Option<MediaRef>,
        senders: Vec<String>,
    }
}

record! {
    out Reply {
        event_id: String,
        sender_id: Option<String>,
        sender_name: Option<String>,
        text: Option<String>,
    }
}

record! {
    both RoomSummary {
        id: String,
        name: String,
        is_direct: bool,
        is_space: bool,
        is_voice: bool,
        encrypted: bool,
        newcomers_read_history: bool,
        unread_messages: u32,
        unread_mentions: u32,
        unread_is_estimate: bool,
        invited: bool,
        invited_by: Option<String>,
        knocked: bool,
        marked_unread: bool,
        place: RoomPlace,
        replaced_by: Option<String>,
        replaces: Option<String>,
        server_notices: bool,
        avatar: Option<MediaRef>,
        call_members: Vec<CallMember>,
        direct_user: Option<String>,
        topic: String,
        address: Option<String>,
        joined_members: u64,
        parent_space: Option<ParentSpace>,
        rights: Option<RoomRights>,
    }
}

choice! {
    out SendState {
        Sending,
        Failed,
        Sent,
    }
}

record! {
    both SpaceSummary {
        id: String,
        name: String,
        avatar: Option<MediaRef>,
        rooms: Vec<String>,
    }
}

record! {
    out Span {
        text: String,
        style: SpanStyle,
        link: Option<String>,
        emoticon: Option<MediaRef>,
    }
}

record! {
    out SpanStyle {
        bold: bool,
        italic: bool,
        code: bool,
        strike: bool,
        underline: bool,
        spoiler: bool,
        superscript: bool,
        subscript: bool,
        math: bool,
        color: Option<u32>,
        background: Option<u32>,
    }
}

choice! {
    out TokenKind {
        Keyword,
        String,
        Comment,
        Number,
        Type,
        Function,
        Added,
        Removed,
    }
}

choice! {
    out TimelineItem {
        DayDivider { timestamp_ms: u64 },
        Message(value: Message),
        Notice(value: Notice),
        Hidden,
    }
}

record! {
    out Video {
        media: MediaRef,
        poster: Option<MediaRef>,
        name: String,
        width: Option<u32>,
        height: Option<u32>,
        size: Option<u64>,
        duration_ms: Option<u64>,
        blurhash: Option<String>,
        caption: Option<RichText>,
    }
}

choice! {
    out AlbumPart {
        First,
        Middle,
        Last,
    }
}

record! {
    out Gallery {
        items: Vec<GalleryItem>,
        caption: Option<RichText>,
    }
}

choice! {
    out GalleryItem {
        Image(value: Image),
        Video(value: Video),
        Audio(value: Audio),
        File(value: File),
    }
}
