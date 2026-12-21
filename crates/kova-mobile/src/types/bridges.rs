use super::*;

record! {
    out Bridge {
        network: String,
        name: String,
        warning: Option<String>,
        methods: Vec<BridgeMethod>,
        state: BridgeState,
    }
}

record! {
    out BridgeMethod {
        id: String,
        label: String,
    }
}

record! {
    out BridgeLogin {
        id: String,
        name: String,
        works: bool,
    }
}

record! {
    out BridgeChoice {
        value: String,
        label: String,
    }
}

choice! {
    out BridgeState {
        Checking,
        Disconnected,
        Connected(value: Vec<BridgeLogin>),
        NoAnswer,
    }
}

choice! {
    out BridgeStep {
        Working,
        Scan { image: QrImage, hint: String },
        ShowCode { code: String, hint: String },
        Ask { title: String, hint: String, choices: Vec<BridgeChoice>, secret: bool },
        Connected,
        Failed(value: String),
    }
}

choice! {
    in BridgeCommand {
        Load,
        Connect { network: String, method: String },
        Answer(value: String),
        Cancel,
        Disconnect { network: String, login_id: String },
    }
}

choice! {
    out BridgeEvent {
        Bridges(value: Vec<Bridge>),
        State { network: String, state: BridgeState },
        Step { network: String, step: BridgeStep },
        Failed(value: Problem),
    }
}
