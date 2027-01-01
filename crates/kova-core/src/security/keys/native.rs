use std::path::PathBuf;

use matrix_sdk::{Client, encryption::RoomKeyImportError};

use super::{EXPORT_ACTION, IMPORT_ACTION, damaged};
use crate::Error;

pub(super) async fn export(client: &Client, path: PathBuf, passphrase: &str) -> Result<(), Error> {
    client
        .encryption()
        .export_room_keys(path, passphrase, |_| true)
        .await
        .map_err(|error| Error::matrix(EXPORT_ACTION)(&error))
}

pub(super) async fn import(
    client: &Client,
    path: PathBuf,
    passphrase: &str,
) -> Result<(usize, usize), Error> {
    client
        .encryption()
        .import_room_keys(path, passphrase)
        .await
        .map(|result| (result.imported_count, result.total_count))
        .map_err(|error| match error {
            RoomKeyImportError::Export(_) => damaged(),
            error => Error::matrix(IMPORT_ACTION)(&error),
        })
}
