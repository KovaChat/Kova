use std::sync::Arc;

use cpal::{
    BufferSize, Device, StreamConfig,
    traits::{DeviceTrait, HostTrait},
};

use super::{Direction, MediaDevice, MediaDevices, choice};
use crate::{Error, calls::camera, one_line};

const MONITOR_SUFFIX: &str = ".monitor";
const LINUX_BUFFERS_PER_SECOND: u32 = 50;

pub(crate) fn chosen(direction: Direction) -> Option<Arc<str>> {
    match direction {
        Direction::Input => choice().microphone,
        Direction::Output => choice().speaker,
    }
}

pub(crate) fn find(direction: Direction, id: Option<&str>) -> Option<Device> {
    let host = cpal::default_host();
    id.and_then(|id| host.device_by_id(&id.parse().ok()?))
        .or_else(|| match direction {
            Direction::Input => host.default_input_device(),
            Direction::Output => host.default_output_device(),
        })
}

pub(crate) fn low_latency(mut config: StreamConfig) -> StreamConfig {
    if cfg!(target_os = "linux") {
        config.buffer_size = BufferSize::Fixed(config.sample_rate / LINUX_BUFFERS_PER_SECOND);
    }
    config
}

pub(crate) async fn list() -> Result<MediaDevices, Error> {
    kova_platform::task::spawn_blocking(find_all)
        .await
        .unwrap_or_else(|error| Err(Error::matrix("list audio devices")(&error)))
}

fn find_all() -> Result<MediaDevices, Error> {
    let mut found = MediaDevices {
        cameras: camera::cameras(),
        ..MediaDevices::default()
    };
    let devices = cpal::default_host()
        .devices()
        .map_err(|error| Error::matrix("list audio devices")(&error))?;
    for device in devices {
        let (Ok(id), Ok(description)) = (device.id(), device.description()) else {
            continue;
        };
        let entry = MediaDevice {
            id: id.to_string().into(),
            name: one_line(description.name()).into(),
        };
        if entry.id.ends_with(MONITOR_SUFFIX) {
            continue;
        }
        if device.supports_input() {
            found.microphones.push(entry.clone());
        }
        if device.supports_output() {
            found.speakers.push(entry);
        }
    }
    Ok(found)
}
