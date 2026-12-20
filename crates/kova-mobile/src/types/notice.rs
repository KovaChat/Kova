use super::*;

record! {
    both Notice {
        sender_id: String,
        sender_name: String,
        subject_id: String,
        subject_name: String,
        timestamp_ms: u64,
        change: StateChange,
    }
}

record! {
    both RoleChange {
        user_id: String,
        level: i64,
    }
}

choice! {
    both StateChange {
        Joined,
        Left,
        Invited,
        Kicked,
        Banned,
        Unbanned,
        Renamed { from: Option<String>, to: Option<String> },
        AvatarChanged,
        RoomName(value: String),
        Topic(value: String),
        RoomAvatar,
        Encrypted,
        Pinned,
        Unpinned,
        PinsChanged,
        Created,
        Roles(value: Vec<RoleChange>),
        WhoCanJoin(value: Access),
        History(value: History),
        Address(value: Option<String>),
        Guests(value: bool),
        ServerAccess,
        Replaced,
        AskedToJoin,
        StoppedAsking,
        RequestDeclined,
    }
}
