use super::*;

choice! {
    both Access {
        Public,
        InviteOnly,
        ServerMembers,
        Knock,
        KnockOrServerMembers,
    }
}

record! {
    both CustomRole {
        name: String,
        level: i64,
    }
}

record! {
    out EventLevels {
        events: Vec<EventLevel>,
        messages: i64,
        state: i64,
        members: i64,
        own_level: i64,
        can_edit: bool,
    }
}

choice! {
    both History {
        Anyone,
        Members,
        SinceInvited,
        SinceJoined,
    }
}

record! {
    out LeftOut {
        room_id: String,
        name: String,
        reason: LeftOutReason,
    }
}

choice! {
    out LeftOutReason {
        NoPermission,
        LevelAboveYours,
        TargetOutranksYou,
        YourOwnLevel,
        AlsoInSpace(value: String),
        Failed(value: Problem),
    }
}

choice! {
    in LevelSlot {
        Event(value: String),
        Messages,
        State,
        Members,
    }
}

choice! {
    both Membership {
        Joined,
        Invited,
        Banned,
        Knocking,
    }
}

choice! {
    in Moderation {
        Kick,
        Ban,
        Unban,
    }
}

choice! {
    both Permission {
        SendMessages,
        MentionEveryone,
        PinMessages,
        RedactOthers,
        Invite,
        Kick,
        Ban,
        ChangeSettings,
        ManageChannels,
        ManageRoles,
        JoinCalls,
    }
}

choice! {
    in Place {
        Up,
        Down,
        At(value: String),
        Into(value: String),
    }
}

choice! {
    out Role {
        Admin,
        Moderator,
        Member,
        Custom(value: i64),
    }
}

record! {
    both Roles {
        permissions: Vec<PermissionLevel>,
        custom: Vec<CustomRole>,
        own_level: i64,
        change_levels: i64,
        kick: i64,
        ban: i64,
    }
}

record! {
    out RoomSettings {
        name: String,
        topic: String,
        avatar: Option<MediaRef>,
        access: Access,
        allowed_spaces: Vec<String>,
        encrypted: bool,
        history: History,
        is_space: bool,
        can_edit: bool,
        can_manage_channels: bool,
        can_invite: bool,
        weak_levels: Vec<String>,
        closed_calls: Vec<String>,
        guests: bool,
        version: String,
        newest_version: Option<String>,
        can_upgrade: bool,
    }
}

choice! {
    in ServerCommand {
        CreateServer { name: String, avatar: Option<String>, public: bool },
        CreateRoom { name: String, topic: String, encrypted: bool, voice: bool, version: Option<String>, creators: Vec<String> },
        CreateChannel { space_id: String, parent: Option<String>, name: String, topic: String, kind: ChannelKind, encrypted: bool, voice: bool, version: Option<String>, creators: Vec<String> },
        LoadEventLevels(value: String),
        SetEventLevel { room_id: String, slot: LevelSlot, level: Option<i64> },
        LoadSettings(value: String),
        SetTopic { room_id: String, topic: String },
        SaveSettings { room_id: String, update: SettingsUpdate },
        Invite { room_id: String, user_ids: Vec<String> },
        MoveChannel { space_id: String, room_id: String, place: Place },
        MoveServer { space_id: String, place: Place },
        RepairLevels(value: Vec<String>),
        AllowCalls(value: Vec<String>),
        LoadRoles { room_id: String, server_id: Option<String> },
        LoadSpaceRoles(value: String),
        ApplyToSpace { space_id: String, change: SpaceChange },
        LoadMemberList(value: String),
        FindMembers { id: u64, room_id: String, search: String, also: Vec<String>, offset: u32, limit: u32 },
        CheckMembers { room_id: String, users: Vec<String> },
        LoadPeople { room_id: String, membership: Membership },
        SaveCustomRoles { server_id: String, roles: Vec<CustomRole> },
        SetLevel { room_id: String, user_id: String, level: i64 },
        SetPermission { room_id: String, permission: Permission, level: i64 },
        Moderate { room_id: String, user_id: String, moderation: Moderation, reason: Option<String> },
        DeleteChannel { space_id: String, room_id: String, leave: bool },
        LeaveServer { space_id: String, leave_channels: bool },
    }
}

choice! {
    out ServerEvent {
        Done { created: Option<String> },
        Failed(value: Problem),
        Settings { room_id: String, settings: RoomSettings },
        EventLevels { room_id: String, levels: EventLevels },
        Roles { room_id: String, roles: Roles },
        SpaceRoles { space_id: String, permissions: Vec<SpacePermission> },
        SpaceApplied { space_id: String, report: SpaceReport },
        Members { room_id: String, members: Vec<ServerMember>, joined: u32, first: bool, done: bool },
        MemberPage { id: u64, room_id: String, total: u32, members: Vec<ServerMember> },
        Checked { room_id: String, members: Vec<ServerMember> },
        People { room_id: String, membership: Membership, people: Vec<ServerMember> },
        Invited { room_id: String, results: Vec<RoomOutcome> },
    }
}

record! {
    out ServerMember {
        user_id: String,
        name: String,
        avatar: Option<MediaRef>,
        power_level: i64,
        membership: Membership,
        reason: Option<String>,
        changed_by: Option<String>,
    }
}

record! {
    in SettingsUpdate {
        name: String,
        topic: String,
        avatar: AvatarChange,
        access: Access,
        allowed_spaces: Vec<String>,
        encrypted: bool,
        history: History,
        guests: Option<bool>,
    }
}

choice! {
    both SpaceChange {
        Permission { permission: Permission, level: i64 },
        Person { user_id: String, level: i64 },
    }
}

record! {
    out SpacePermission {
        permission: Permission,
        level: Option<i64>,
        levels: Vec<LevelCount>,
    }
}

record! {
    out SpaceReport {
        change: SpaceChange,
        changed: u32,
        unchanged: u32,
        left_out: Vec<LeftOut>,
        now: Option<SpacePermission>,
    }
}
