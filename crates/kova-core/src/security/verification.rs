use std::{pin::pin, sync::Arc, time::Duration};

use futures_util::{StreamExt, stream};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room,
    encryption::verification::{
        CancelInfo, QrVerification, QrVerificationState, SasState, SasVerification,
        Verification as SdkVerification, VerificationRequest, VerificationRequestState,
    },
    ruma::{
        DeviceId, OwnedUserId, UserId,
        events::{
            key::verification::{VerificationMethod, request::ToDeviceKeyVerificationRequestEvent},
            room::message::{MessageType, OriginalSyncRoomMessageEvent},
        },
    },
};
use tokio::sync::mpsc::UnboundedSender;

use super::Verifier;
use crate::one_line::line;
use crate::{Error, Event, clock::now_ms, security::SecurityEvent};

const REQUEST_LIFETIME_MS: u64 = 10 * 60 * 1000;
const REDELIVERY_WAIT: Duration = Duration::from_secs(30);
const RETRY_PREFIX: &str = "retry ";
const UNSUPPORTED_METHOD: &str = "the other device offered a method this app does not support";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationId {
    pub user_id: Arc<str>,
    pub flow_id: Arc<str>,
}

#[derive(Clone, Debug)]
pub struct Verification {
    pub id: VerificationId,
    pub own: bool,
    pub can_scan: bool,
    pub stage: VerificationStage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationStage {
    Incoming { device: Option<Arc<str>> },
    Waiting,
    Code(QrImage),
    Scan,
    CodeScanned,
    Emoji(Vec<SasEmoji>),
    Confirmed,
    Done,
    Cancelled(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrImage {
    pub width: usize,
    pub dark: Arc<[bool]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SasEmoji {
    pub symbol: &'static str,
    pub name: &'static str,
}

pub(crate) fn register(client: &Client, verifier: &Verifier) {
    let sender = verifier.clone();
    client.add_event_handler(
        move |event: ToDeviceKeyVerificationRequestEvent, client: Client| {
            let verifier = sender.clone();
            async move {
                let flow_id = event.content.transaction_id.as_str();
                incoming(&client, &event.sender, flow_id, verifier).await;
            }
        },
    );
    let sender = verifier.clone();
    client.add_event_handler(
        move |event: OriginalSyncRoomMessageEvent, room: Room, client: Client| {
            let verifier = sender.clone();
            async move {
                if !matches!(event.content.msgtype, MessageType::VerificationRequest(_))
                    || client.user_id() == Some(&*event.sender)
                {
                    return;
                }
                let flow_id = event.event_id.as_str();
                let sent_ms = u64::from(event.origin_server_ts.get());
                if !incoming(&client, &event.sender, flow_id, verifier.clone()).await
                    && now_ms().saturating_sub(sent_ms) < REQUEST_LIFETIME_MS
                    && verifier.is_new(&format!("{RETRY_PREFIX}{flow_id}"))
                {
                    kova_platform::task::spawn(receive_again(client, room, event.sender, verifier));
                }
            }
        },
    );
}

async fn receive_again(client: Client, room: Room, sender: OwnedUserId, verifier: Verifier) {
    if client
        .encryption()
        .request_user_identity(&sender)
        .await
        .is_ok()
    {
        let _watched = verifier.watch(&room);
        kova_platform::time::sleep(REDELIVERY_WAIT).await;
    }
}

async fn incoming(client: &Client, sender: &UserId, flow_id: &str, verifier: Verifier) -> bool {
    let Some(request) = client
        .encryption()
        .get_verification_request(sender, flow_id)
        .await
    else {
        return false;
    };
    if !request.we_started() && verifier.is_new(flow_id) {
        kova_platform::task::spawn(drive(client.clone(), request, verifier));
    }
    true
}

pub(crate) async fn verify_own(
    client: &Client,
    device_id: Option<&str>,
    verifier: &Verifier,
) -> Result<(), Error> {
    let action = "start verification";
    let user_id = client.user_id().expect("session is logged in");
    let encryption = client.encryption();
    let request = match device_id {
        Some(device_id) => encryption
            .get_device(user_id, <&DeviceId>::from(device_id))
            .await
            .map_err(|error| Error::matrix(action)(&error))?
            .ok_or_else(|| missing(action, "that session has no encryption keys"))?
            .request_verification_with_methods(methods())
            .await
            .map_err(|error| Error::matrix(action)(&error))?,
        None => encryption
            .get_user_identity(user_id)
            .await
            .map_err(|error| Error::matrix(action)(&error))?
            .ok_or_else(|| missing(action, "encryption is not set up for this account yet"))?
            .request_verification_with_methods(methods())
            .await
            .map_err(|error| Error::matrix(action)(&error))?,
    };
    kova_platform::task::spawn(drive(client.clone(), request, verifier.clone()));
    Ok(())
}

pub(crate) async fn verify_user(
    client: &Client,
    user_id: &str,
    verifier: &Verifier,
) -> Result<(), Error> {
    let action = "start verification";
    let user_id = UserId::parse(user_id).map_err(|error| Error::matrix(action)(&error))?;
    let request = client
        .encryption()
        .request_user_identity(&user_id)
        .await
        .map_err(|error| Error::matrix(action)(&error))?
        .ok_or_else(|| missing(action, "this person has not set up encryption"))?
        .request_verification_with_methods(methods())
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    kova_platform::task::spawn(drive(client.clone(), request, verifier.clone()));
    Ok(())
}

pub(crate) async fn accept(client: &Client, id: &VerificationId) -> Result<(), Error> {
    request(client, id)
        .await?
        .accept_with_methods(methods())
        .await
        .map_err(|error| Error::matrix("accept the verification")(&error))
}

pub(crate) async fn confirm(
    client: &Client,
    id: &VerificationId,
    matches: bool,
) -> Result<(), Error> {
    let action = "confirm the verification";
    if let Some(SdkVerification::QrV1(code)) = current(client, id).await {
        let result = if matches {
            code.confirm().await
        } else {
            code.cancel().await
        };
        return result.map_err(|error| Error::matrix(action)(&error));
    }
    let sas = sas(client, id)
        .await
        .ok_or_else(|| missing(action, "the verification has ended"))?;
    let result = if matches {
        sas.confirm().await
    } else {
        sas.mismatch().await
    };
    result.map_err(|error| Error::matrix(action)(&error))
}

pub(crate) async fn cancel(client: &Client, id: &VerificationId) -> Result<(), Error> {
    let action = "cancel the verification";
    let result = match current(client, id).await {
        Some(SdkVerification::SasV1(sas)) => sas.cancel().await,
        Some(SdkVerification::QrV1(code)) => code.cancel().await,
        _ => request(client, id).await?.cancel().await,
    };
    result.map_err(|error| Error::matrix(action)(&error))
}

pub(super) async fn request(
    client: &Client,
    id: &VerificationId,
) -> Result<VerificationRequest, Error> {
    let action = "find the verification";
    let user_id = UserId::parse(&*id.user_id).map_err(|error| Error::matrix(action)(&error))?;
    client
        .encryption()
        .get_verification_request(&user_id, &*id.flow_id)
        .await
        .ok_or_else(|| missing(action, "the verification has ended"))
}

async fn current(client: &Client, id: &VerificationId) -> Option<SdkVerification> {
    let user_id = UserId::parse(&*id.user_id).ok()?;
    client
        .encryption()
        .get_verification(&user_id, &id.flow_id)
        .await
}

async fn sas(client: &Client, id: &VerificationId) -> Option<SasVerification> {
    current(client, id).await?.sas()
}

pub(crate) async fn use_emoji(client: &Client, id: &VerificationId) -> Result<(), Error> {
    if sas(client, id).await.is_some() {
        return Ok(());
    }
    request(client, id)
        .await?
        .start_sas()
        .await
        .map(drop)
        .map_err(|error| Error::matrix("compare emoji")(&error))
}

fn methods() -> Vec<VerificationMethod> {
    vec![
        VerificationMethod::SasV1,
        VerificationMethod::QrCodeShowV1,
        VerificationMethod::QrCodeScanV1,
        VerificationMethod::ReciprocateV1,
    ]
}

fn can_scan(request: &VerificationRequest) -> bool {
    request
        .their_supported_methods()
        .is_some_and(|methods| methods.contains(&VerificationMethod::QrCodeShowV1))
}

async fn qr_image(request: &VerificationRequest) -> Option<QrImage> {
    let scans = request
        .their_supported_methods()?
        .contains(&VerificationMethod::QrCodeScanV1);
    if !scans {
        return None;
    }
    let code = request.generate_qr_code().await.ok()??.to_qr_code().ok()?;
    let width = code.width();
    Some(QrImage {
        width,
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color.select(true, false))
            .collect(),
    })
}

#[track_caller]
fn missing(action: &'static str, message: &str) -> Error {
    Error::text(action, message)
}

fn cancelled(info: &CancelInfo) -> VerificationStage {
    VerificationStage::Cancelled(Arc::from(info.reason()))
}

#[derive(Clone)]
struct Reporter {
    request: VerificationRequest,
    events: UnboundedSender<Event>,
}

impl Reporter {
    fn send(&self, stage: VerificationStage) -> bool {
        let update = Verification {
            id: VerificationId {
                user_id: Arc::from(self.request.other_user_id().as_str()),
                flow_id: Arc::from(self.request.flow_id()),
            },
            own: self.request.is_self_verification(),
            can_scan: can_scan(&self.request),
            stage,
        };
        self.events
            .send(Event::Security(SecurityEvent::Verification(update)))
            .is_ok()
    }
}

async fn drive(client: Client, request: VerificationRequest, verifier: Verifier) {
    let _watched = request
        .room_id()
        .and_then(|room_id| client.get_room(room_id))
        .map(|room| verifier.watch(&room));
    let events = verifier.events;
    let reporter = Reporter {
        request: request.clone(),
        events,
    };
    let changes = request.changes();
    let mut states = pin!(stream::iter([request.state()]).chain(changes));
    let mut running: Option<JoinHandle<()>> = None;
    loop {
        let finished = async {
            match &mut running {
                Some(running) => drop(running.await),
                None => std::future::pending().await,
            }
        };
        let state = tokio::select! {
            state = states.next() => match state {
                Some(state) => state,
                None => return,
            },
            () = finished => return,
        };
        let stage = match state {
            VerificationRequestState::Created { .. } => VerificationStage::Waiting,
            VerificationRequestState::Requested {
                other_device_data, ..
            } => VerificationStage::Incoming {
                device: other_device_data.display_name().and_then(line),
            },
            VerificationRequestState::Ready { .. } => {
                if !matches!(request.state(), VerificationRequestState::Ready { .. }) {
                    continue;
                }
                if let Some(image) = qr_image(&request).await {
                    VerificationStage::Code(image)
                } else if can_scan(&request) {
                    VerificationStage::Scan
                } else {
                    if request.we_started()
                        && let Err(error) = request.start_sas().await
                    {
                        reporter.send(VerificationStage::Cancelled(error.to_string().into()));
                        return;
                    }
                    VerificationStage::Waiting
                }
            }
            VerificationRequestState::Transitioned { verification } => {
                if let Some(replaced) = running.take() {
                    replaced.abort();
                }
                let reporter = reporter.clone();
                running = Some(match verification {
                    SdkVerification::SasV1(sas) => {
                        kova_platform::task::spawn(drive_sas(sas, reporter))
                    }
                    SdkVerification::QrV1(code) => {
                        kova_platform::task::spawn(drive_code(code, reporter))
                    }
                    _ => {
                        let _ = request.cancel().await;
                        reporter.send(VerificationStage::Cancelled(UNSUPPORTED_METHOD.into()));
                        return;
                    }
                });
                continue;
            }
            VerificationRequestState::Done if running.is_some() => continue,
            VerificationRequestState::Done => {
                reporter.send(VerificationStage::Done);
                return;
            }
            VerificationRequestState::Cancelled(info) => {
                if let Some(running) = running {
                    running.abort();
                }
                reporter.send(cancelled(&info));
                return;
            }
        };
        if !reporter.send(stage) {
            return;
        }
    }
}

async fn drive_code(code: QrVerification, reporter: Reporter) {
    let changes = code.changes();
    let mut states = pin!(stream::iter([code.state()]).chain(changes));
    while let Some(state) = states.next().await {
        let stage = match state {
            QrVerificationState::Started => continue,
            QrVerificationState::Scanned => VerificationStage::CodeScanned,
            QrVerificationState::Confirmed | QrVerificationState::Reciprocated => {
                VerificationStage::Confirmed
            }
            QrVerificationState::Done { .. } => {
                reporter.send(VerificationStage::Done);
                return;
            }
            QrVerificationState::Cancelled(info) => {
                reporter.send(cancelled(&info));
                return;
            }
        };
        if !reporter.send(stage) {
            return;
        }
    }
}

async fn drive_sas(sas: SasVerification, reporter: Reporter) {
    let changes = sas.changes();
    let mut states = pin!(stream::iter([sas.state()]).chain(changes));
    while let Some(state) = states.next().await {
        let stage = match state {
            SasState::Started { .. } => {
                if let Err(error) = sas.accept().await {
                    reporter.send(VerificationStage::Cancelled(error.to_string().into()));
                    return;
                }
                VerificationStage::Waiting
            }
            SasState::Created { .. } | SasState::Accepted { .. } => VerificationStage::Waiting,
            SasState::KeysExchanged { .. } => match sas.emoji() {
                Some(emoji) => VerificationStage::Emoji(
                    emoji
                        .iter()
                        .map(|emoji| SasEmoji {
                            symbol: emoji.symbol,
                            name: emoji.description,
                        })
                        .collect(),
                ),
                None => {
                    let _ = sas.cancel().await;
                    reporter.send(VerificationStage::Cancelled(UNSUPPORTED_METHOD.into()));
                    return;
                }
            },
            SasState::Confirmed => VerificationStage::Confirmed,
            SasState::Done { .. } => {
                reporter.send(VerificationStage::Done);
                return;
            }
            SasState::Cancelled(info) => {
                reporter.send(cancelled(&info));
                return;
            }
        };
        if !reporter.send(stage) {
            return;
        }
    }
}
