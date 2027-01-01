use std::sync::Arc;

use livekit::sound::{DeviceKind, devices};

use super::{Direction, MediaDevice, MediaDevices, choice};
use crate::{Error, one_line};

pub(crate) fn chosen(direction: Direction) -> Option<Arc<str>> {
    match direction {
        Direction::Input => choice().microphone,
        Direction::Output => choice().speaker,
    }
}

pub(crate) async fn list() -> Result<MediaDevices, Error> {
    let mut found = MediaDevices::default();
    for device in devices()
        .await
        .map_err(|error| Error::text("list audio devices", error))?
    {
        let kind = match device.kind {
            DeviceKind::Microphone => &mut found.microphones,
            DeviceKind::Speaker => &mut found.speakers,
            DeviceKind::Camera => &mut found.cameras,
        };
        kind.push(MediaDevice {
            id: device.id.into(),
            name: one_line(&device.name).into(),
        });
    }
    Ok(found)
}
