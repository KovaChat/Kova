use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use matrix_sdk::{Client, encryption::verification::QrVerificationData};
use rqrr::PreparedImage;
use tokio::sync::{mpsc::UnboundedSender, oneshot};

use crate::{Error, Event, calls, heic};

use super::{SecurityEvent, VerificationId, verification};

const ACTION: &str = "scan the code";
const MAX_SIDE: u32 = 1600;
const FRAME_INTERVAL: Duration = Duration::from_millis(100);
const NO_CODE: &str = "There is no verification code in that picture. Try a closer, sharper one.";

#[derive(Clone, Debug)]
pub struct ScanFrame {
    pub width: u32,
    pub height: u32,
    pub gray: Arc<[u8]>,
}

#[derive(Default)]
pub(crate) struct CameraScan(std::sync::Mutex<Option<Arc<AtomicBool>>>);

impl CameraScan {
    pub fn stop(&self) {
        if let Some(running) = self.0.lock().expect("scan lock is not poisoned").take() {
            running.store(false, Ordering::Release);
        }
    }

    pub async fn start(
        &self,
        client: &Client,
        id: &VerificationId,
        events: &UnboundedSender<Event>,
    ) -> Result<(), Error> {
        self.stop();
        let running = Arc::new(AtomicBool::new(true));
        *self.0.lock().expect("scan lock is not poisoned") = Some(running.clone());
        let (found, code) = oneshot::channel();
        let sender = events.clone();
        let watching = running.clone();
        let camera = tokio::task::spawn_blocking(move || {
            let mut found = Some(found);
            let mut last = None;
            calls::watch_camera(&watching, |width, height, stride, luma| {
                if last.is_some_and(|last: Instant| last.elapsed() < FRAME_INTERVAL) {
                    return true;
                }
                last = Some(Instant::now());
                let gray: Arc<[u8]> = luma
                    .chunks(stride)
                    .take(height as usize)
                    .flat_map(|row| &row[..width as usize])
                    .copied()
                    .collect();
                let payload = decode_qr_code(&gray, width, height);
                let frame = ScanFrame {
                    width,
                    height,
                    gray,
                };
                let _ = sender.send(Event::Security(SecurityEvent::ScanFrame(frame)));
                if let Some(payload) = payload
                    && let Some(found) = found.take()
                {
                    let _ = found.send(payload);
                    return false;
                }
                true
            })
        });
        let Ok(payload) = code.await else {
            return match camera.await {
                Ok(Err(error)) => Err(Error::text(ACTION, error)),
                _ => Ok(()),
            };
        };
        self.stop();
        apply(client, id, payload).await
    }
}

pub(super) async fn image(
    client: &Client,
    id: &VerificationId,
    bytes: Vec<u8>,
) -> Result<(), Error> {
    let payload = read_code(bytes).await.ok_or(Error::Refused {
        action: ACTION,
        reason: NO_CODE,
    })?;
    apply(client, id, payload).await
}

pub(crate) async fn read_code(picture: Vec<u8>) -> Option<Vec<u8>> {
    tokio::task::spawn_blocking(move || read_image(&picture))
        .await
        .ok()
        .flatten()
}

pub(super) async fn apply(
    client: &Client,
    id: &VerificationId,
    payload: Vec<u8>,
) -> Result<(), Error> {
    let data = QrVerificationData::from_bytes(payload).map_err(|_| Error::Refused {
        action: ACTION,
        reason: "That is not a verification code.",
    })?;
    verification::request(client, id)
        .await?
        .scan_qr_code(data)
        .await
        .map(drop)
        .map_err(|error| Error::matrix(ACTION)(&error))
}

fn read_image(bytes: &[u8]) -> Option<Vec<u8>> {
    let image = if heic::is_heic(bytes) {
        heic::decode_heic(bytes)?
    } else {
        image::load_from_memory(bytes).ok()?
    };
    let image = if image.width().max(image.height()) > MAX_SIDE {
        image.thumbnail(MAX_SIDE, MAX_SIDE)
    } else {
        image
    };
    let gray = image.into_luma8();
    decode_qr_code(gray.as_raw(), gray.width(), gray.height())
}

pub fn decode_qr_code(gray: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (width, height) = (width as usize, height as usize);
    if width == 0 || gray.len() < width * height {
        return None;
    }
    let mut prepared =
        PreparedImage::prepare_from_greyscale(width, height, |x, y| gray[y * width + x]);
    prepared.detect_grids().iter().find_map(|grid| {
        let mut payload = Vec::new();
        grid.decode_to(&mut payload).ok()?;
        Some(payload)
    })
}
