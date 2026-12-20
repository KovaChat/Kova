use super::*;

record! {
    out Device {
        id: String,
        name: String,
        last_seen_ms: Option<u64>,
        last_seen_ip: Option<String>,
        verified: bool,
        current: bool,
    }
}

record! {
    out QrImage {
        width: u32,
        dark: Vec<bool>,
    }
}

record! {
    out SasEmoji {
        symbol: String,
        name: String,
    }
}

record! {
    out ScanFrame {
        width: u32,
        height: u32,
        gray: Vec<u8>,
    }
}

record! {
    out LoginCode {
        code: String,
        expires_in_ms: u64,
    }
}

choice! {
    in SecurityCommand {
        ShowRecoveryKey,
        ChangeRecoveryKey,
        ResetEncryption { password: Option<String> },
        LoadDevices,
        MakeLoginCode,
        RenameDevice { device_id: String, name: String },
        SignOut { device_id: String, password: Option<String> },
        VerifyOwnDevice(value: Option<String>),
        VerifyUser(value: String),
        ExportKeys { path: String, passphrase: String },
        ImportKeys { path: String, passphrase: String },
        SetKeyBackup(value: bool),
        SetVerifiedOnly(value: bool),
        Accept(value: VerificationId),
        UseEmoji(value: VerificationId),
        ScanCode { id: VerificationId, code: Vec<u8> },
        ScanImage { id: VerificationId, bytes: Vec<u8> },
        ScanWithCamera(value: VerificationId),
        StopCamera,
        Confirm(value: VerificationId),
        Mismatch(value: VerificationId),
        Cancel(value: VerificationId),
    }
}

choice! {
    out SecurityEvent {
        SavedKey(value: Option<String>),
        Devices(value: Vec<Device>),
        Keys { saved: bool, backup: bool, verified_only: bool },
        QrLoginOffered(value: bool),
        LoginCode(value: LoginCode),
        ScanFrame(value: ScanFrame),
        KeysExported,
        KeysImported { imported: u32, total: u32 },
        SignedOut(value: String),
        Verification(value: Verification),
        Failed(value: Problem),
    }
}

record! {
    out Verification {
        id: VerificationId,
        own: bool,
        can_scan: bool,
        stage: VerificationStage,
    }
}

record! {
    both VerificationId {
        user_id: String,
        flow_id: String,
    }
}

choice! {
    out VerificationStage {
        Incoming { device: Option<String> },
        Waiting,
        Code(value: QrImage),
        Scan,
        CodeScanned,
        Emoji(value: Vec<SasEmoji>),
        Confirmed,
        Done,
        Cancelled(value: String),
    }
}
