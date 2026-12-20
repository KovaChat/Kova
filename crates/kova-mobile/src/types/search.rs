use super::*;

record! {
    out SearchHit {
        room_id: String,
        event_id: String,
        sender_id: String,
        sender_name: String,
        sender_avatar: Option<MediaRef>,
        timestamp_ms: u64,
        text: String,
        kind: SearchHitKind,
    }
}

choice! {
    out SearchHitKind {
        Text,
        Image,
        File,
    }
}

record! {
    out SearchPage {
        hits: Vec<SearchHit>,
        more: bool,
        highlights: Vec<String>,
    }
}

record! {
    in SearchRequest {
        id: u64,
        terms: Vec<String>,
        rooms: Vec<String>,
        senders: Vec<String>,
        has_image: bool,
        has_file: bool,
        has_link: bool,
        before_ms: Option<u64>,
        after_ms: Option<u64>,
    }
}
