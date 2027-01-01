use std::{pin::pin, sync::Arc, time::Duration};

use futures_util::{StreamExt, stream};
use matrix_sdk::{
    Client,
    encryption::{
        BackupDownloadStrategy, CrossSigningResetAuthType, CrossSigningResetHandle,
        EncryptionSettings,
        recovery::{RecoveryError, RecoveryState},
        secret_storage::SecretStorageError,
    },
    ruma::events::secret::request::SecretName,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Error, Event, account_data,
    auth::Authorizer,
    secrets::{self, SecretKind},
};

const RESET_ACTION: &str = "reset encryption";
const SECRET_ATTEMPTS: usize = 10;
const SECRET_WAIT: Duration = Duration::from_secs(1);
const BACKUP_PREFERENCE: &str = "m.key_backup";
const BACKUP_ACTION: &str = "change the key backup";
const BACKUP_EXISTS: &str =
    "Another device already made one. Verify this device or enter your recovery key to use it.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryStatus {
    Unknown,
    Enabled,
    Disabled,
    Unverified,
    Incomplete,
    Unfinished,
}

pub(crate) async fn forward(client: Client, events: UnboundedSender<Event>) {
    let encryption = client.encryption();
    encryption.wait_for_e2ee_initialization_tasks().await;
    complete_with_saved_key(&client).await;
    let recovery = encryption.recovery();
    let verified = encryption.verification_state().map(|_| ());
    let changes = recovery.state_stream().map(|_| ());
    let mut changes = pin!(stream::select(changes, verified));
    let mut sent = None;
    while changes.next().await.is_some() {
        if sent == Some(RecoveryStatus::Unverified) {
            wait_for_cross_signing(&client).await;
        }
        let status = status(
            recovery.state(),
            has_cross_signing(&client).await,
            has_identity(&client).await,
        );
        if sent == Some(status) {
            continue;
        }
        sent = Some(status);
        if events.send(Event::Recovery(status)).is_err() {
            return;
        }
    }
}

async fn wait_for_cross_signing(client: &Client) {
    for _ in 0..SECRET_ATTEMPTS {
        if has_cross_signing(client).await {
            return;
        }
        kova_platform::time::sleep(SECRET_WAIT).await;
    }
}

async fn has_identity(client: &Client) -> bool {
    let Some(own_id) = client.user_id() else {
        return false;
    };
    matches!(
        client.encryption().get_user_identity(own_id).await,
        Ok(Some(_))
    )
}

async fn complete_with_saved_key(client: &Client) {
    let Some(key) = saved_key(client).await else {
        return;
    };
    let encryption = client.encryption();
    let mut unusable = false;
    if encryption.recovery().state() == RecoveryState::Incomplete {
        unusable = encryption.recovery().recover(&key).await.is_err();
    }
    if !has_cross_signing(client).await {
        let _ = encryption.bootstrap_cross_signing_if_needed(None).await;
    }
    if !has_cross_signing(client).await {
        return;
    }
    let Ok(store) = encryption.secret_storage().open_secret_store(&key).await else {
        return;
    };
    if unusable
        || !matches!(
            store.get_secret(SecretName::CrossSigningMasterKey).await,
            Ok(Some(_))
        )
    {
        let _ = store.export_secrets().await;
    }
}

async fn has_cross_signing(client: &Client) -> bool {
    client
        .encryption()
        .cross_signing_status()
        .await
        .is_some_and(|status| status.is_complete())
}

pub(crate) async fn saved_key(client: &Client) -> Option<String> {
    let account = client.user_id()?.to_string();
    secrets::load(SecretKind::RecoveryKey, &account).await
}

async fn save_key(client: &Client, key: &str) {
    if let Some(account) = client.user_id().map(ToString::to_string) {
        secrets::store(SecretKind::RecoveryKey, &account, key).await;
    }
}

pub(crate) async fn recover(client: &Client, key: &str) -> Result<(), Error> {
    let key = key.trim();
    let recovered = client.encryption().recovery().recover(key).await;
    let backup_replaced = matches!(
        recovered,
        Err(RecoveryError::SecretStorage(
            SecretStorageError::InconsistentBackupDecryptionKey
                | SecretStorageError::MissingOrInvalidBackupDecryptionKey
        ))
    );
    if !backup_replaced || !has_cross_signing(client).await {
        recovered.map_err(|error| Error::matrix("unlock encrypted messages")(&error))?;
    }
    save_key(client, key).await;
    Ok(())
}

pub(crate) async fn set_backup(client: &Client, enabled: bool) -> Result<Option<Arc<str>>, Error> {
    let encryption = client.encryption();
    if !enabled {
        encryption
            .backups()
            .disable_and_delete()
            .await
            .map_err(|error| Error::matrix(BACKUP_ACTION)(&error))?;
        let choice = serde_json::json!({ "enabled": false });
        account_data::write(client, BACKUP_PREFERENCE, &choice, BACKUP_ACTION).await?;
        return Ok(None);
    }
    encryption
        .recovery()
        .enable_backup()
        .await
        .map_err(|error| match error {
            RecoveryError::BackupExistsOnServer => Error::Refused {
                action: BACKUP_ACTION,
                reason: BACKUP_EXISTS,
            },
            error => Error::matrix(BACKUP_ACTION)(&error),
        })?;
    if let Some(key) = saved_key(client).await
        && let Ok(store) = encryption.secret_storage().open_secret_store(&key).await
        && store.export_secrets().await.is_ok()
    {
        return Ok(None);
    }
    let key = encryption
        .recovery()
        .reset_key()
        .await
        .map_err(|error| Error::matrix(BACKUP_ACTION)(&error))?;
    save_key(client, &key).await;
    Ok(Some(Arc::from(key)))
}

pub(crate) async fn refresh_backup(client: &Client) -> bool {
    let Some(key) = saved_key(client).await else {
        return false;
    };
    match client
        .encryption()
        .secret_storage()
        .open_secret_store(&key)
        .await
    {
        Ok(store) => store.import_secrets().await.is_ok(),
        Err(_) => false,
    }
}

pub(crate) async fn enable(client: &Client) -> Result<Arc<str>, Error> {
    let key = client
        .encryption()
        .recovery()
        .enable()
        .await
        .map_err(|error| Error::matrix("set up recovery")(&error))?;
    save_key(client, &key).await;
    Ok(Arc::from(key))
}

pub(crate) async fn change_key(client: &Client) -> Result<Arc<str>, Error> {
    let action = "change the recovery key";
    let failed = |message: &str| Error::text(action, message);
    if !has_cross_signing(client).await {
        return Err(failed("unlock this device first"));
    }
    let encryption = client.encryption();
    let recovery = encryption.recovery();
    if !encryption.backups().are_enabled().await {
        if let Some(key) = saved_key(client).await {
            let _ = recovery.recover(&key).await;
        }
        if !encryption.backups().are_enabled().await {
            if encryption
                .backups()
                .fetch_exists_on_server()
                .await
                .map_err(|error| Error::matrix(action)(&error))?
            {
                return Err(failed(
                    "your key backup can only be unlocked from another device, so verify this device with it first",
                ));
            }
            recovery
                .enable_backup()
                .await
                .map_err(|error| Error::matrix(action)(&error))?;
        }
    }
    let key = recovery
        .reset_key()
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    save_key(client, &key).await;
    Ok(Arc::from(key))
}

pub(crate) async fn reset(
    client: &Client,
    authorizer: &Authorizer,
    password: Option<String>,
) -> Result<Arc<str>, Error> {
    let encryption = client.encryption();
    let handle = encryption
        .reset_cross_signing()
        .await
        .map_err(|error| Error::matrix(RESET_ACTION)(&error))?;
    if let Some(handle) = handle
        && let Err(error) = confirm_reset(client, authorizer, &handle, password).await
    {
        handle.cancel().await;
        return Err(error);
    }
    encryption
        .backups()
        .disable_and_delete()
        .await
        .map_err(|error| Error::matrix(RESET_ACTION)(&error))?;
    encryption
        .recovery()
        .disable()
        .await
        .map_err(|error| Error::matrix(RESET_ACTION)(&error))?;
    enable(client).await
}

async fn confirm_reset(
    client: &Client,
    authorizer: &Authorizer,
    handle: &CrossSigningResetHandle,
    mut password: Option<String>,
) -> Result<(), Error> {
    let mut info = match handle.auth_type() {
        CrossSigningResetAuthType::Uiaa(uiaa) => uiaa.auth_info().clone(),
        CrossSigningResetAuthType::OAuth(oauth) => {
            authorizer
                .approve_in_browser(RESET_ACTION, oauth.approval_url.as_str())
                .await?;
            return handle
                .auth(oauth.as_auth_data())
                .await
                .map(|_| ())
                .map_err(|error| Error::matrix(RESET_ACTION)(&error));
        }
    };
    loop {
        let auth = authorizer
            .stage(client, RESET_ACTION, &info, &mut password)
            .await?;
        let Err(error) = handle.auth(auth).await else {
            return Ok(());
        };
        match error.as_uiaa_response() {
            Some(next) => info = next.clone(),
            None => return Err(Error::matrix(RESET_ACTION)(&error)),
        }
    }
}

pub(crate) fn settings() -> EncryptionSettings {
    EncryptionSettings {
        backup_download_strategy: BackupDownloadStrategy::AfterDecryptionFailure,
        auto_enable_cross_signing: true,
        ..EncryptionSettings::default()
    }
}

fn status(state: RecoveryState, cross_signing: bool, identity: bool) -> RecoveryStatus {
    match state {
        RecoveryState::Enabled => RecoveryStatus::Enabled,
        RecoveryState::Disabled if identity && !cross_signing => RecoveryStatus::Unverified,
        RecoveryState::Disabled => RecoveryStatus::Disabled,
        RecoveryState::Incomplete if cross_signing => RecoveryStatus::Unfinished,
        RecoveryState::Incomplete => RecoveryStatus::Incomplete,
        _ => RecoveryStatus::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_device_without_cross_signing_keys_is_asked_to_unlock() {
        assert_eq!(
            status(RecoveryState::Incomplete, false, true),
            RecoveryStatus::Incomplete
        );
        assert_eq!(
            status(RecoveryState::Incomplete, true, true),
            RecoveryStatus::Unfinished
        );
        assert_eq!(
            status(RecoveryState::Enabled, true, true),
            RecoveryStatus::Enabled
        );
    }

    #[test]
    fn recovery_is_set_up_only_where_the_signing_keys_are() {
        let disabled =
            |cross_signing, identity| status(RecoveryState::Disabled, cross_signing, identity);
        assert_eq!(disabled(true, true), RecoveryStatus::Disabled);
        assert_eq!(disabled(false, false), RecoveryStatus::Disabled);
        assert_eq!(disabled(false, true), RecoveryStatus::Unverified);
    }
}
