use std::collections::HashMap;

choice! {
    in NotificationCommand {
        SetRooms { room_ids: Vec<String>, mode: Option<NotificationMode> },
        SetSpace { space_id: String, mode: Option<NotificationMode> },
        Mute { id: String, until_ms: Option<u64> },
        Unmute(value: String),
        SetDefault { direct: bool, mode: NotificationMode },
        SetRoomMentions(value: bool),
        AddKeyword(value: String),
        RemoveKeyword(value: String),
    }
}

choice! {
    both NotificationMode {
        AllMessages,
        MentionsAndKeywords,
        Mute,
    }
}

record! {
    out NotificationRules {
        rooms: HashMap<String, NotificationMode>,
        direct_default: NotificationMode,
        group_default: NotificationMode,
        room_mentions: bool,
        keywords: Vec<String>,
        spaces: HashMap<String, NotificationMode>,
        muted_until: HashMap<String, Option<u64>>,
    }
}
