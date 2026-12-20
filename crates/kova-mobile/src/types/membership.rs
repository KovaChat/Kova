choice! {
    in MembershipChange {
        Join(value: String),
        Leave(value: String),
        Knock { address: String, reason: Option<String> },
        FollowUpgrade(value: String),
        JoinAddress(value: String),
        StartDirect(value: String),
        Kick { room_id: String, user_id: String },
        Ban { room_id: String, user_id: String },
        MarkRead(value: Vec<String>),
        MarkSpaceRead(value: String),
    }
}
