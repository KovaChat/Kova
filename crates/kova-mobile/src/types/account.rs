use super::*;

choice! {
    in AccountCommand {
        Load,
        ChangePassword { current: Option<String>, new: String, log_out_devices: bool },
        AddEmail(value: String),
        AddPhone { country: String, number: String },
        RemoveContact(value: Contact),
        SetInvitesBlocked(value: bool),
        Deactivate { password: Option<String>, erase: bool },
        OpenPage(value: AccountPage),
        LoadSupport,
    }
}

record! {
    out AccountDetails {
        contacts: Vec<Contact>,
        can_change_password: bool,
        can_change_contacts: bool,
        can_deactivate: bool,
        managed_in_browser: bool,
        invites_blocked: bool,
        server_software: Option<String>,
    }
}

choice! {
    out AccountEvent {
        Details(value: AccountDetails),
        PasswordChanged,
        Support(value: ServerSupport),
        Failed(value: Problem),
    }
}

choice! {
    in AccountPage {
        Profile,
        Sessions,
        ResetEncryption,
        Deactivate,
    }
}

record! {
    both Contact {
        kind: ContactKind,
        address: String,
        added_ms: u64,
    }
}

choice! {
    both ContactKind {
        Email,
        Phone,
    }
}

record! {
    out ServerContact {
        role: String,
        matrix_id: Option<String>,
        email: Option<String>,
    }
}

record! {
    out ServerSupport {
        contacts: Vec<ServerContact>,
        page: Option<String>,
    }
}
