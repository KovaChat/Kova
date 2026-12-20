use super::*;

choice! {
    in MessageCommand {
        Retry(value: MessageId),
        Cancel(value: MessageId),
        LoadEdits(value: MessageId),
        LoadSource(value: MessageId),
        ShareLocation { place: MapPlace, text: String },
    }
}

choice! {
    out MessageEvent {
        Edits { id: MessageId, revisions: Vec<Revision> },
        EditsFailed(value: MessageId),
        Source { id: MessageId, json: String },
    }
}
