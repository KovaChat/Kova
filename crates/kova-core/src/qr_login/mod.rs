mod grant;
mod join;

use std::{
    pin::pin,
    sync::{Arc, Mutex},
};

use futures_util::{Stream, StreamExt, future::Either};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client,
    authentication::oauth::qrcode::{
        CheckCodeSender, ContinuationMessageSender, GeneratedQrProgress, QrCodeData, QrProgress,
    },
    ruma::api::FeatureFlag,
};
use qrcode::{Color, QrCode};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, QrImage, device_login, security};

pub(crate) use join::{homeserver, run as join};

const SCAN_ACTION: &str = "read the code";

const FEATURE: &str = "org.matrix.msc4108";

pub(crate) async fn is_offered(client: &Client) -> bool {
    let codes = client
        .oauth()
        .server_metadata()
        .await
        .is_ok_and(|metadata| device_login::is_offered(&metadata));
    codes && (has_old_channel(client).await || has_new_channel(client).await)
}

async fn has_old_channel(client: &Client) -> bool {
    client
        .unstable_features()
        .await
        .is_ok_and(|features| features.contains(&FeatureFlag::from(FEATURE)))
}

async fn has_new_channel(client: &Client) -> bool {
    client
        .oauth()
        .msc_4388_rendezvous_server_supported()
        .await
        .unwrap_or(false)
}

#[derive(Debug)]
pub enum QrLoginCommand {
    ShowCode,
    Scan(Vec<u8>),
    ScanImage(Vec<u8>),
    EnterCheckCode(u8),
    Continue,
    Cancel,
}

#[derive(Debug)]
pub enum QrLoginEvent {
    Code(QrImage),
    EnterCheckCode,
    ShowCheckCode(Arc<str>),
    Approve(Arc<str>),
    UserCode(Arc<str>),
    MovingKeys,
    Done,
    Failed(Error),
}

#[derive(Default)]
struct Waiting {
    check_code: Option<CheckCodeSender>,
    approval: Option<ContinuationMessageSender>,
    task: Option<JoinHandle<()>>,
}

#[derive(Clone, Default)]
pub(crate) struct QrLogin(Arc<Mutex<Waiting>>);

impl QrLogin {
    pub fn handle(
        &self,
        client: Option<&Client>,
        command: QrLoginCommand,
        events: &UnboundedSender<Event>,
    ) {
        match command {
            QrLoginCommand::EnterCheckCode(code) => {
                if let Some(sender) = self.change(|waiting| waiting.check_code.take()) {
                    kova_platform::task::spawn(async move { sender.send(code).await });
                }
            }
            QrLoginCommand::Continue => {
                if let Some(sender) = self.change(|waiting| waiting.approval.take()) {
                    kova_platform::task::spawn(async move { sender.confirm().await });
                }
            }
            QrLoginCommand::Cancel => self.cancel(),
            QrLoginCommand::ShowCode => self.grant(client, None, events),
            QrLoginCommand::Scan(code) => self.grant(client, Some(code), events),
            QrLoginCommand::ScanImage(picture) => {
                let Some(client) = client.cloned() else {
                    return;
                };
                let (login, events) = (self.clone(), events.clone());
                kova_platform::task::spawn(async move {
                    match security::read_code(picture).await {
                        Some(code) => login.grant(Some(&client), Some(code), &events),
                        None => send(&events, QrLoginEvent::Failed(not_a_login_code())),
                    }
                });
            }
        }
    }

    fn change<T>(&self, change: impl FnOnce(&mut Waiting) -> T) -> T {
        change(&mut self.0.lock().expect("qr login lock is not poisoned"))
    }

    fn grant(
        &self,
        client: Option<&Client>,
        scanned: Option<Vec<u8>>,
        events: &UnboundedSender<Event>,
    ) {
        let Some(client) = client.cloned() else {
            return;
        };
        self.cancel();
        let (login, sender) = (self.clone(), events.clone());
        let task = kova_platform::task::spawn(async move {
            let event = match grant::run(&client, scanned, &login, &sender).await {
                Ok(()) => QrLoginEvent::Done,
                Err(error) => QrLoginEvent::Failed(error),
            };
            send(&sender, event);
        });
        self.change(|waiting| waiting.task = Some(task));
    }

    pub fn cancel(&self) {
        let waiting = self.change(std::mem::take);
        if let Some(task) = waiting.task {
            task.abort();
        }
    }

    fn generated(&self, progress: GeneratedQrProgress, events: &UnboundedSender<Event>) {
        match progress {
            GeneratedQrProgress::QrReady(code) => {
                if let Some(image) = image(&code) {
                    send(events, QrLoginEvent::Code(image));
                }
            }
            GeneratedQrProgress::QrScanned(sender) => {
                self.change(|waiting| waiting.check_code = Some(sender));
                send(events, QrLoginEvent::EnterCheckCode);
            }
        }
    }

    fn approve(
        &self,
        url: &str,
        sender: ContinuationMessageSender,
        events: &UnboundedSender<Event>,
    ) {
        self.change(|waiting| waiting.approval = Some(sender));
        send(events, QrLoginEvent::Approve(url.into()));
    }
}

fn scanned(progress: &QrProgress, events: &UnboundedSender<Event>) {
    let code = format!("{:02}", progress.check_code);
    send(events, QrLoginEvent::ShowCheckCode(code.into()));
}

fn send(events: &UnboundedSender<Event>, event: QrLoginEvent) {
    let _ = events.send(Event::QrLogin(event));
}

fn not_a_login_code() -> Error {
    Error::Refused {
        action: SCAN_ACTION,
        reason: "That is not a login code. Open the code for logging in on the other device and scan it again.",
    }
}

fn parse(code: &[u8]) -> Result<QrCodeData, Error> {
    QrCodeData::from_bytes(code).map_err(|_| not_a_login_code())
}

fn image(code: &QrCodeData) -> Option<QrImage> {
    let code = QrCode::new(code.to_bytes()).ok()?;
    Some(QrImage {
        width: code.width(),
        dark: code
            .to_colors()
            .into_iter()
            .map(|color| color == Color::Dark)
            .collect(),
    })
}

async fn watch<P, T>(
    progress: impl Stream<Item = P>,
    work: impl Future<Output = T>,
    mut report: impl FnMut(P),
) -> T {
    let mut progress = pin!(progress);
    let mut work = pin!(work);
    loop {
        match futures_util::future::select(progress.next(), &mut work).await {
            Either::Left((Some(step), _)) => report(step),
            Either::Left((None, work)) => return work.await,
            Either::Right((done, _)) => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIN_CODE: &[u8] = b"MATRIX\x02\x03\xd8\x86\x68\x6a\xb2\x19\x7b\x78\x0e\x30\x0a\x9d\x4a\x21\x47\x48\x07\x00\xd7\x92\x9f\x39\xab\x31\xb9\xe5\x14\x37\x02\x48\xed\x6b\x00\x15https://example.org/a";

    #[test]
    fn a_login_code_survives_being_drawn_and_other_codes_are_refused() {
        let code = parse(LOGIN_CODE).unwrap();
        let drawn = image(&code).unwrap();
        assert_eq!(drawn.dark.len(), drawn.width * drawn.width);
        assert_eq!(code.to_bytes(), LOGIN_CODE);
        assert!(parse(b"https://example.org").is_err());
    }
}
