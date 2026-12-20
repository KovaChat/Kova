use super::*;

choice! {
    in QrLoginCommand {
        ShowCode,
        Scan(value: Vec<u8>),
        ScanImage(value: Vec<u8>),
        EnterCheckCode(value: u8),
        Continue,
        Cancel,
    }
}

choice! {
    out QrLoginEvent {
        Code(value: QrImage),
        EnterCheckCode,
        ShowCheckCode(value: String),
        Approve(value: String),
        UserCode(value: String),
        MovingKeys,
        Done,
        Failed(value: Problem),
    }
}
