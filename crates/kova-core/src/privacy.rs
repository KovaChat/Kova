use std::sync::atomic::{AtomicBool, Ordering};

use matrix_sdk::{
    room::Receipts,
    ruma::{OwnedEventId, api::client::receipt::create_receipt::v3::ReceiptType},
};

static READ_RECEIPTS: AtomicBool = AtomicBool::new(true);
static TYPING: AtomicBool = AtomicBool::new(true);

pub(crate) fn set(read_receipts: bool, typing: bool) {
    READ_RECEIPTS.store(read_receipts, Ordering::Relaxed);
    TYPING.store(typing, Ordering::Relaxed);
}

pub(crate) fn read_receipts() -> bool {
    READ_RECEIPTS.load(Ordering::Relaxed)
}

pub(crate) fn receipt_type() -> ReceiptType {
    if read_receipts() {
        ReceiptType::Read
    } else {
        ReceiptType::ReadPrivate
    }
}

pub(crate) fn typing() -> bool {
    TYPING.load(Ordering::Relaxed)
}

pub(crate) fn receipts(event_id: OwnedEventId) -> Receipts {
    let receipts = Receipts::new().fully_read_marker(event_id.clone());
    if read_receipts() {
        receipts.public_read_receipt(event_id)
    } else {
        receipts.private_read_receipt(event_id)
    }
}
