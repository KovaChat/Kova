choice! {
    in AuthAnswer {
        Text(value: String),
        Continue,
        Cancel,
    }
}

record! {
    out AuthPrompt {
        id: u64,
        action: String,
        stage: AuthStage,
        problem: Option<String>,
    }
}

choice! {
    out AuthStage {
        Password,
        RegistrationToken,
        Terms(value: Vec<Policy>),
        Email,
        EmailSent(value: String),
        PhoneCode(value: String),
        Browser(value: String),
    }
}

record! {
    out Policy {
        name: String,
        url: String,
    }
}
