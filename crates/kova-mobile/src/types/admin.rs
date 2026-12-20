use super::*;

choice! {
    in AdminCommand {
        Load(value: String),
        SetLocked { user_id: String, locked: bool },
        SetSuspended { user_id: String, suspended: bool },
    }
}

record! {
    out AdminConnection {
        device_id: String,
        ip: Option<String>,
        last_seen_ms: Option<u64>,
        user_agent: Option<String>,
    }
}

choice! {
    out AdminEvent {
        Status(value: bool),
        User(value: AdminUser),
        Failed(value: Problem),
    }
}

record! {
    out AdminUser {
        user_id: String,
        locked: Option<bool>,
        suspended: Option<bool>,
        connections: Vec<AdminConnection>,
    }
}
