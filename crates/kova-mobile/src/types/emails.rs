use super::*;

record! {
    out EmailAddress {
        address: String,
        on: bool,
    }
}

choice! {
    in EmailCommand {
        Load,
        Set { address: String, on: bool },
    }
}

choice! {
    out EmailEvent {
        Addresses(value: Vec<EmailAddress>),
        Failed(value: Problem),
    }
}
