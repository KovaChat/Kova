use super::*;

choice! {
    in MediaCommand {
        Open(value: MediaRef),
        Play(value: MediaRef),
        Close(value: String),
        Save { media: MediaRef, path: String },
    }
}

choice! {
    out MediaEvent {
        Progress { key: String, received: u64, total: Option<u64> },
        Opened { key: String, path: String },
        Playable { key: String, path: String },
        Saved { key: String, path: String },
        Failed { key: String, error: Problem },
    }
}
