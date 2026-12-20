use super::*;

choice! {
    in ThreadCommand {
        Open(value: String),
        Close,
        LoadOlder,
        Send { body: String, reply_to: Option<MessageId>, mentions: Vec<Mention> },
        SendSticker(value: Sticker),
        Upload { source: UploadSource, personal_data: Option<PersonalDataChoice>, caption: Option<String>, mentions: Vec<Mention>, details: Option<MediaDetails> },
        UploadFiles { files: Vec<PickedFile>, personal_data: Option<PersonalDataChoice> },
        Poll(value: PollCommand),
        ShareLocation { place: MapPlace, text: String },
        ShowList(value: bool),
        LoadMoreThreads,
    }
}

record! {
    out ThreadEntry {
        root_id: String,
        root: ThreadPreview,
        replies: u32,
        latest: Option<ThreadPreview>,
        unread: bool,
    }
}

choice! {
    out ThreadEvent {
        Timeline { root_id: String, changes: Vec<TimelineChange> },
        HistoryLoaded { root_id: String, reached_start: bool },
        Listed { room_id: String, threads: Vec<ThreadEntry>, more: bool },
    }
}

record! {
    out ThreadPreview {
        sender_id: String,
        sender_name: String,
        sender_avatar: Option<MediaRef>,
        text: String,
        timestamp_ms: u64,
    }
}

record! {
    out ThreadSummary {
        replies: u32,
        latest: Option<ThreadPreview>,
    }
}
