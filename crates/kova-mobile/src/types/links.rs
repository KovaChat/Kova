choice! {
    out LinkTarget {
        Room { address: String },
        Message { address: String, event_id: String },
        User(value: String),
    }
}
