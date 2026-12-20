use std::path::PathBuf;

use matrix_sdk::{Client, encryption::RoomKeyImportError};

use crate::Error;

const EXPORT_ACTION: &str = "export the message keys";
const IMPORT_ACTION: &str = "import the message keys";

pub(super) async fn export(client: &Client, path: PathBuf, passphrase: &str) -> Result<(), Error> {
    if passphrase.trim().is_empty() {
        return Err(Error::Refused {
            action: EXPORT_ACTION,
            reason: "Choose a passphrase to protect the file.",
        });
    }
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
            RoomKeyImportError::Export(_) => Error::Refused {
                action: IMPORT_ACTION,
                reason: "The passphrase is wrong or the file is damaged.",
            },
            error => Error::matrix(IMPORT_ACTION)(&error),
        })
}
