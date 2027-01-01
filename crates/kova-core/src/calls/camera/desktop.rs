use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use image::ImageFormat;
use kova_platform::task::{JoinHandle, spawn_blocking};
use livekit::webrtc::{
    native::yuv_helper,
    prelude::{I420Buffer, VideoBuffer},
};
use nokhwa::{
    Camera, NokhwaError,
    utils::{
        ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
        Resolution,
    },
};

use super::nv12_to_i420;
use crate::calls::{
    devices::{self, CameraResolution, MediaDevice},
    local_video::Capture,
};

const FRAME_RATE: u32 = 30;
const FORMATS: [FrameFormat; 3] = [FrameFormat::MJPEG, FrameFormat::NV12, FrameFormat::YUYV];
const CAMERA_PREFIX: &str = "camera:";
const BYTES_PER_PIXEL: usize = 4;
const OPAQUE: u8 = 0xff;

pub(crate) fn run(mut capture: Capture) {
    let choice = devices::choice();
    let mut camera = match open(choice.camera.as_deref(), choice.camera_resolution) {
        Ok(camera) => camera,
        Err(error) => return capture.failed(&error),
    };
    let resolution = camera.resolution();
    let (width, height) = (resolution.width(), resolution.height());
    let format = camera.frame_format();
    while capture.is_running() {
        let Ok(raw) = camera.frame_raw() else {
            break;
        };
        if let Some(buffer) = convert(format, &raw, width, height) {
            capture.send(buffer);
        }
    }
    let _ = camera.stop_stream();
}

pub(crate) fn watch(
    running: Arc<AtomicBool>,
    frame: impl FnMut(u32, u32, usize, &[u8]) -> bool + Send + 'static,
) -> JoinHandle<Result<(), NokhwaError>> {
    spawn_blocking(move || film(&running, frame))
}

fn film(
    running: &AtomicBool,
    mut frame: impl FnMut(u32, u32, usize, &[u8]) -> bool,
) -> Result<(), NokhwaError> {
    let choice = devices::choice();
    let mut camera = open(choice.camera.as_deref(), CameraResolution::P480)?;
    let resolution = camera.resolution();
    let (width, height) = (resolution.width(), resolution.height());
    let format = camera.frame_format();
    while running.load(Ordering::Acquire) {
        let raw = camera.frame_raw()?;
        if let Some(buffer) = convert(format, &raw, width, height) {
            let stride = buffer.strides().0 as usize;
            if !frame(buffer.width(), buffer.height(), stride, buffer.data().0) {
                break;
            }
        }
    }
    camera.stop_stream()
}

pub(crate) fn cameras() -> Vec<MediaDevice> {
    query()
        .into_iter()
        .map(|(_, device)| device)
        .fold(Vec::new(), |mut kept, device| {
            if kept.iter().all(|other: &MediaDevice| other.id != device.id) {
                kept.push(device);
            }
            kept
        })
}

fn query() -> Vec<(CameraIndex, MediaDevice)> {
    nokhwa::query(ApiBackend::Auto)
        .unwrap_or_default()
        .into_iter()
        .map(|camera| {
            let name = camera.human_name();
            let unique = Some(camera.misc()).filter(|unique| !unique.is_empty());
            let id = format!("{CAMERA_PREFIX}{}", unique.as_ref().unwrap_or(&name));
            let device = MediaDevice {
                id: id.into(),
                name: name.into(),
            };
            (camera.index().clone(), device)
        })
        .collect()
}

fn open(id: Option<&str>, resolution: CameraResolution) -> Result<Camera, NokhwaError> {
    let index = id
        .and_then(|id| query().into_iter().find(|(_, device)| &*device.id == id))
        .map_or(CameraIndex::Index(0), |(index, _)| index);
    let mut failed = None;
    for resolution in [resolution, CameraResolution::P480] {
        for format in FORMATS {
            match open_format(&index, resolution, format) {
                Ok(camera) => return Ok(camera),
                Err(error) => failed = Some(error),
            }
        }
    }
    Err(failed.expect("at least one format was tried"))
}

fn open_format(
    index: &CameraIndex,
    resolution: CameraResolution,
    format: FrameFormat,
) -> Result<Camera, NokhwaError> {
    let (width, height) = resolution.size();
    let wanted = CameraFormat::new(Resolution::new(width, height), format, FRAME_RATE);
    let formats = [format];
    let requested = RequestedFormat::with_formats(RequestedFormatType::Closest(wanted), &formats);
    let mut camera = Camera::new(index.clone(), requested)?;
    camera.open_stream()?;
    Ok(camera)
}

fn convert(format: FrameFormat, raw: &[u8], width: u32, height: u32) -> Option<I420Buffer> {
    let pixels = width as usize * height as usize;
    match format {
        FrameFormat::MJPEG => jpeg_to_i420(raw),
        FrameFormat::NV12 if raw.len() >= pixels * 3 / 2 => Some(nv12_to_i420(raw, width, height)),
        FrameFormat::YUYV if raw.len() >= pixels * 2 => {
            let mut buffer = I420Buffer::new(width, height);
            yuyv_to_i420(raw, width as usize, height as usize, &mut buffer);
            Some(buffer)
        }
        _ => None,
    }
}

fn jpeg_to_i420(raw: &[u8]) -> Option<I420Buffer> {
    let image = image::load_from_memory_with_format(raw, ImageFormat::Jpeg)
        .ok()?
        .into_rgb8();
    let (width, height) = image.dimensions();
    let mut argb = Vec::with_capacity(width as usize * height as usize * BYTES_PER_PIXEL);
    for [red, green, blue] in image.as_raw().as_chunks::<3>().0 {
        argb.extend_from_slice(&[*blue, *green, *red, OPAQUE]);
    }
    let mut buffer = I420Buffer::new(width, height);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    yuv_helper::argb_to_i420(
        &argb,
        width * BYTES_PER_PIXEL as u32,
        y,
        stride_y,
        u,
        stride_u,
        v,
        stride_v,
        width as i32,
        height as i32,
    );
    Some(buffer)
}

fn yuyv_to_i420(source: &[u8], width: usize, height: usize, target: &mut I420Buffer) {
    let (stride_y, stride_u, stride_v) = target.strides();
    let (stride_y, stride_u, stride_v) = (stride_y as usize, stride_u as usize, stride_v as usize);
    let (y, u, v) = target.data_mut();
    for row in 0..height {
        let line = &source[row * width * 2..(row + 1) * width * 2];
        for (pair, pixels) in line.as_chunks::<4>().0.iter().enumerate() {
            y[row * stride_y + pair * 2] = pixels[0];
            y[row * stride_y + pair * 2 + 1] = pixels[2];
            if row % 2 == 0 {
                u[row / 2 * stride_u + pair] = pixels[1];
                v[row / 2 * stride_v + pair] = pixels[3];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_pixel(buffer: &I420Buffer) -> (u8, u8, u8) {
        let (y, u, v) = buffer.data();
        (y[0], u[0], v[0])
    }

    #[test]
    fn yuyv_rows_become_i420_planes() {
        let source = [10, 100, 20, 200, 30, 101, 40, 201];
        let target = convert(FrameFormat::YUYV, &source, 2, 2).unwrap();
        let (y, _, _) = target.data();
        assert_eq!(&y[..2], &[10, 20]);
        assert_eq!(&y[target.strides().0 as usize..][..2], &[30, 40]);
        assert_eq!(first_pixel(&target), (10, 100, 200));
        assert!(convert(FrameFormat::YUYV, &source[..6], 2, 2).is_none());
    }

    #[test]
    fn nv12_splits_its_chroma() {
        let source = [10, 20, 30, 40, 100, 200];
        let target = convert(FrameFormat::NV12, &source, 2, 2).unwrap();
        assert_eq!(first_pixel(&target), (10, 100, 200));
    }

    #[test]
    fn jpeg_frames_keep_their_color() {
        let red = image::RgbImage::from_pixel(16, 16, image::Rgb([255, 0, 0]));
        let mut jpeg = Vec::new();
        red.write_to(&mut std::io::Cursor::new(&mut jpeg), ImageFormat::Jpeg)
            .unwrap();
        let target = convert(FrameFormat::MJPEG, &jpeg, 16, 16).unwrap();
        let (y, u, v) = first_pixel(&target);
        assert!(y.abs_diff(82) < 6 && u.abs_diff(90) < 6 && v.abs_diff(240) < 6);
        assert!(convert(FrameFormat::MJPEG, &jpeg[..20], 16, 16).is_none());
    }
}
