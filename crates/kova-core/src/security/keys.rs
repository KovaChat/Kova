#[cfg_attr(target_family = "wasm", path = "keys/web.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "keys/native.rs")]
mod file;

use std::path::PathBuf;

use matrix_sdk::Client;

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
    file::export(client, path, passphrase).await
}

pub(super) async fn import(
    client: &Client,
    path: PathBuf,
    passphrase: &str,
) -> Result<(usize, usize), Error> {
    file::import(client, path, passphrase).await
}

fn damaged() -> Error {
    Error::Refused {
        action: IMPORT_ACTION,
        reason: "The passphrase is wrong or the file is damaged.",
    }
}
