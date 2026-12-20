use super::*;

record! {
    out Addresses {
        main: Option<String>,
        other: Vec<String>,
        listed: bool,
        can_edit: bool,
    }
}

choice! {
    out JoinMode {
        Open,
        Invite,
        Knock,
        SpaceMembers,
        SpaceMembersOrKnock,
        Unknown,
    }
}

record! {
    out PeekPage {
        messages: Vec<Message>,
        older: Option<String>,
    }
}

record! {
    both Places {
        recent: Vec<String>,
        joining: Vec<String>,
    }
}

choice! {
    in ReportTarget {
        Message { room_id: String, event_id: String },
        Room(value: String),
        User(value: String),
    }
}

choice! {
    in RoomCommand {
        LoadPlaces,
        SavePlaces(value: Places),
        SetPlace { room_id: String, place: RoomPlace },
        SetMarkedUnread { room_id: String, unread: bool },
        Answer { room_id: String, thread_id: Option<String>, body: String },
        Forget(value: String),
        Preview(value: String),
        Peek { room_id: String, from: Option<String> },
        LoadVersions,
        Upgrade { room_id: String, version: String },
        LoadAddresses(value: String),
        AddAddress { room_id: String, name: String },
        RemoveAddress { room_id: String, address: String },
        SetMainAddress { room_id: String, address: Option<String> },
        SetListed { room_id: String, listed: bool },
        LoadServerAccess(value: String),
        SetServerAccess { room_id: String, access: ServerAccess },
        LoadPolicyServer(value: String),
        SetPolicyServer { room_id: String, server: Option<String> },
        FindDate { room_id: String, from_ms: u64, until_ms: u64 },
        MakeLink { room_id: String, event_id: Option<String> },
        Report { target: ReportTarget, reason: String },
    }
}

choice! {
    out RoomEvent {
        Places(value: Places),
        Preview { address: String, preview: PreviewAnswer },
        Peeked { room_id: String, page: PeekAnswer },
        Versions { default: String, available: Vec<RoomVersion> },
        Upgraded { room_id: String, replacement: String },
        Addresses { room_id: String, addresses: Addresses },
        ServerAccess { room_id: String, access: ServerAccess },
        PolicyServer { room_id: String, server: Option<String> },
        DateFound { room_id: String, found: DateAnswer },
        Link(value: String),
        Reported,
        Failed(value: Problem),
    }
}

choice! {
    both RoomPlace {
        Normal,
        Favourite,
        LowPriority,
    }
}

record! {
    out RoomPreview {
        id: String,
        address: Option<String>,
        name: String,
        topic: String,
        avatar: Option<MediaRef>,
        members: u64,
        is_space: bool,
        is_voice: bool,
        join: JoinMode,
        relation: RoomRelation,
        can_peek: bool,
    }
}

choice! {
    out RoomRelation {
        Unknown,
        Joined,
        Invited,
        Knocked,
        Left,
        Banned,
    }
}

record! {
    both RoomRights {
        send_messages: bool,
        send_stickers: bool,
        send_polls: bool,
        vote: bool,
        end_polls: bool,
        react: bool,
        redact_own: bool,
        redact_others: bool,
        pin: bool,
        mention_room: bool,
        call: bool,
        invite: bool,
        kick: bool,
        ban: bool,
        unban: bool,
        set_name: bool,
        set_topic: bool,
        set_avatar: bool,
        set_encryption: bool,
        set_access: bool,
        set_guests: bool,
        set_history: bool,
        set_addresses: bool,
        set_server_access: bool,
        set_policy_server: bool,
        set_power_levels: bool,
        set_custom_roles: bool,
        upgrade: bool,
        manage_rooms: bool,
        edit_emoji: bool,
        edit_sounds: bool,
    }
}

record! {
    out RoomVersion {
        id: String,
        stable: bool,
        extra_creators: bool,
    }
}

record! {
    both ServerAccess {
        allowed: Vec<String>,
        denied: Vec<String>,
        allow_ip_addresses: bool,
    }
}
