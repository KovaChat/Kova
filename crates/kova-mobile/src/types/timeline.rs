use super::*;

choice! {
    in Reading {
        Newest,
        Until(value: MessageId),
        Paused,
    }
}
