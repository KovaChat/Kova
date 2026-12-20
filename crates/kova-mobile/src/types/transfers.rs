use super::PersonalDataChoice;

choice! {
    out TransferStage {
        Offered,
        Connecting,
        Running { done: u64 },
        Finished { path: String },
        Declined,
        Cancelled,
        Expired,
        Failed(value: String),
    }
}

record! {
    out Transfer {
        id: String,
        user_id: String,
        name: String,
        size: u64,
        incoming: bool,
        at_ms: u64,
        stage: TransferStage,
    }
}

choice! {
    in TransferCommand {
        Send { user_id: String, path: String, personal_data: Option<PersonalDataChoice> },
        Accept { id: String, path: String },
        End(value: String),
        Forget(value: String),
        CheckRelay,
    }
}
