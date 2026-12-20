record! {
    both Policies {
        lists: Vec<PolicyList>,
        rules: Vec<PolicyRule>,
    }
}

choice! {
    in PolicyCommand {
        Create { name: String },
        Subscribe(value: String),
        Unsubscribe(value: String),
        AddRule { list_id: String, kind: PolicyKind, entity: String, reason: String },
        RemoveRule(value: PolicyRule),
    }
}

choice! {
    both PolicyKind {
        User,
        Room,
        Homeserver,
    }
}

record! {
    both PolicyList {
        room_id: String,
        name: String,
        can_edit: bool,
    }
}

record! {
    both PolicyRule {
        list_id: String,
        key: String,
        kind: PolicyKind,
        entity: String,
        reason: Option<String>,
    }
}
