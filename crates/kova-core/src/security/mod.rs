mod devices;
mod keys;
mod login_code;
mod scan;
mod verification;
mod verifier;

use std::{path::PathBuf, sync::Arc};

use matrix_sdk::Client;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, auth::Authorizer, encryption, qr_login, recipients, working};

pub use devices::Device;
pub use login_code::LoginCode;
pub(crate) use scan::{CameraScan, read_code};
pub use scan::{ScanFrame, decode_qr_code};
pub use verification::{QrImage, SasEmoji, Verification, VerificationId, VerificationStage};

pub(crate) use verification::register;
pub(crate) use verifier::Verifier;

#[derive(Debug)]
pub enum SecurityCommand {
    ShowRecoveryKey,
    ChangeRecoveryKey,
    ResetEncryption {
        password: Option<String>,
    },
    LoadDevices,
    MakeLoginCode,
    RenameDevice {
        device_id: Arc<str>,
        name: String,
    },
    SignOut {
        device_id: Arc<str>,
        password: Option<String>,
    },
    VerifyOwnDevice(Option<Arc<str>>),
    VerifyUser(Arc<str>),
    ExportKeys {
        path: PathBuf,
        passphrase: String,
    },
    ImportKeys {
        path: PathBuf,
        passphrase: String,
    },
    SetKeyBackup(bool),
    SetVerifiedOnly(bool),
    Accept(VerificationId),
    UseEmoji(VerificationId),
    ScanImage {
        id: VerificationId,
        bytes: Vec<u8>,
    },
    ScanCode {
        id: VerificationId,
        code: Vec<u8>,
    },
    ScanWithCamera(VerificationId),
    StopCamera,
    Confirm(VerificationId),
    Mismatch(VerificationId),
    Cancel(VerificationId),
}

#[derive(Debug)]
pub enum SecurityEvent {
    SavedKey(Option<Arc<str>>),
    Devices(Vec<Device>),
    Keys {
        saved: bool,
        backup: bool,
        verified_only: bool,
    },
    QrLoginOffered(bool),
    LoginCode(LoginCode),
    ScanFrame(ScanFrame),
    KeysExported,
    KeysImported {
        imported: usize,
        total: usize,
    },
    SignedOut(Arc<str>),
    Verification(Verification),
    Failed(Error),
}

pub(crate) fn spawn(
    client: Client,
    auth: Authorizer,
    camera: Arc<CameraScan>,
    command: SecurityCommand,
    verifier: Verifier,
) {
    let working = working::start(&command, &verifier.events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let events = &verifier.events;
        let emit = |event: Event| {
            let _ = events.send(event);
        };
        let security = |event| emit(Event::Security(event));
        let result = match command {
            SecurityCommand::ShowRecoveryKey => {
                let key = encryption::saved_key(&client).await.map(Arc::from);
                security(SecurityEvent::SavedKey(key));
                Ok(())
            }
            SecurityCommand::ChangeRecoveryKey => encryption::change_key(&client)
                .await
                .map(|key| emit(Event::RecoveryKey(key))),
            SecurityCommand::ResetEncryption { password } => {
                encryption::reset(&client, &auth, password)
                    .await
                    .map(|key| emit(Event::RecoveryKey(key)))
            }
            SecurityCommand::LoadDevices => {
                send_keys(&client, events).await;
                security(SecurityEvent::QrLoginOffered(
                    qr_login::is_offered(&client).await,
                ));
                devices::load(&client)
                    .await
                    .map(|devices| security(SecurityEvent::Devices(devices)))
            }
            SecurityCommand::MakeLoginCode => login_code::make(&client, &auth)
                .await
                .map(|code| security(SecurityEvent::LoginCode(code))),
            SecurityCommand::SignOut {
                device_id,
                password,
            } => match devices::sign_out(&client, &auth, &device_id, password).await {
                Ok(Some(url)) => {
                    emit(Event::OpenLink(url));
                    Ok(())
                }
                Ok(None) => {
                    security(SecurityEvent::SignedOut(device_id));
                    devices::load(&client)
                        .await
                        .map(|devices| security(SecurityEvent::Devices(devices)))
                }
                Err(error) => Err(error),
            },
            SecurityCommand::RenameDevice { device_id, name } => {
                match devices::rename(&client, &device_id, name.trim()).await {
                    Ok(()) => devices::load(&client)
                        .await
                        .map(|devices| security(SecurityEvent::Devices(devices))),
                    Err(error) => Err(error),
                }
            }
            SecurityCommand::VerifyOwnDevice(device_id) => {
                verification::verify_own(&client, device_id.as_deref(), &verifier).await
            }
            SecurityCommand::VerifyUser(user_id) => {
                verification::verify_user(&client, &user_id, &verifier).await
            }
            SecurityCommand::ExportKeys { path, passphrase } => {
                keys::export(&client, path, &passphrase)
                    .await
                    .map(|()| security(SecurityEvent::KeysExported))
            }
            SecurityCommand::ImportKeys { path, passphrase } => {
                keys::import(&client, path, &passphrase)
                    .await
                    .map(|(imported, total)| {
                        security(SecurityEvent::KeysImported { imported, total });
                    })
            }
            SecurityCommand::SetKeyBackup(enabled) => {
                let result = encryption::set_backup(&client, enabled).await;
                send_keys(&client, events).await;
                result.map(|key| {
                    if let Some(key) = key {
                        emit(Event::RecoveryKey(key));
                    }
                })
            }
            SecurityCommand::SetVerifiedOnly(on) => {
                let result = recipients::set_verified_only(&client, on).await;
                if result.is_ok() {
                    verifier.reopen();
                }
                result
            }
            SecurityCommand::ScanCode { id, code } => scan::apply(&client, &id, code).await,
            SecurityCommand::ScanImage { id, bytes } => scan::image(&client, &id, bytes).await,
            SecurityCommand::ScanWithCamera(id) => camera.start(&client, &id, events).await,
            SecurityCommand::StopCamera => {
                camera.stop();
                Ok(())
            }
            SecurityCommand::UseEmoji(id) => verification::use_emoji(&client, &id).await,
            SecurityCommand::Accept(id) => verification::accept(&client, &id).await,
            SecurityCommand::Confirm(id) => verification::confirm(&client, &id, true).await,
            SecurityCommand::Mismatch(id) => verification::confirm(&client, &id, false).await,
            SecurityCommand::Cancel(id) => verification::cancel(&client, &id).await,
        };
        if let Err(error) = result {
            security(SecurityEvent::Failed(error));
        }
    });
}

async fn send_keys(client: &Client, events: &UnboundedSender<Event>) {
    let _ = events.send(Event::Security(SecurityEvent::Keys {
        saved: encryption::saved_key(client).await.is_some(),
        backup: client.encryption().backups().are_enabled().await,
        verified_only: recipients::verified_only(client).await,
    }));
}
