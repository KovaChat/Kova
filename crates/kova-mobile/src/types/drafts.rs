use super::*;

record! {
    both Draft {
        text: String,
        target: DraftTarget,
    }
}

choice! {
    both DraftTarget {
        New,
        Reply(value: MessageId),
        Edit(value: MessageId),
    }
}
