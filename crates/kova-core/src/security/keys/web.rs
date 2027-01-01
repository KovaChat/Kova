//! The SDK reads and writes key files only where there is a real file system. Its parts work
//! everywhere, on a second machine that shares the store of the first.

use std::{collections::BTreeSet, fmt::Display, path::PathBuf};

use kova_platform::{fs, page};
use matrix_sdk::{Client, event_cache::DecryptionRetryRequest};
use matrix_sdk_base::crypto::{decrypt_room_key_export, encrypt_room_key_export};

use super::{EXPORT_ACTION, IMPORT_ACTION, damaged};
use crate::{Error, send_order::crypto_machine};

// The same as in the SDK.
const ROUNDS: u32 = 500_000;
const NOT_OPEN: &str = "the message keys are not open";

pub(super) async fn export(client: &Client, path: PathBuf, passphrase: &str) -> Result<(), Error> {
    let failed = |error: &dyn Display| Error::text(EXPORT_ACTION, error);
    let machine = crypto_machine(client)
        .await
        .ok_or_else(|| failed(&NOT_OPEN))?;
    let keys = machine
        .store()
        .export_room_keys(|_| true)
        .await
        .map_err(|error| failed(&error))?;
    let text =
        encrypt_room_key_export(&keys, passphrase, ROUNDS).map_err(|error| failed(&error))?;
    fs::write(&path, text)
        .and_then(|()| page::hand_over(&path))
        .map_err(Error::Storage)
}

pub(super) async fn import(
    client: &Client,
    path: PathBuf,
    passphrase: &str,
) -> Result<(usize, usize), Error> {
    let failed = |error: &dyn Display| Error::text(IMPORT_ACTION, error);
    let machine = crypto_machine(client)
        .await
        .ok_or_else(|| failed(&NOT_OPEN))?;
    let file = fs::File::open(path).map_err(Error::Storage)?;
    let keys = decrypt_room_key_export(file, passphrase).map_err(|_| damaged())?;
    let result = machine
        .store()
        .import_exported_room_keys(keys, |_, _| {})
        .await
        .map_err(|error| failed(&error))?;
    // The first machine doesn't hear of these keys, so its messages have to be tried again.
    if let Some(cache) = client.event_cache() {
        for (room_id, senders) in result.keys {
            cache.request_decryption(DecryptionRetryRequest {
                room_id,
                utd_session_ids: senders.into_values().flatten().collect(),
                refresh_info_session_ids: BTreeSet::new(),
            });
        }
    }
    Ok((result.imported_count, result.total_count))
}
