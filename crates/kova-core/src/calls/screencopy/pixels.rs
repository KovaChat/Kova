use std::io;

use livekit::webrtc::native::yuv_helper::{abgr_to_i420, argb_to_i420};
use wayland_client::protocol::wl_shm::Format;

use super::Layout;
use crate::calls::screen::ToI420;

const CHANNEL_MASK: u32 = 0xff;
const OPAQUE: u32 = 0xff00_0000;
const BYTES_PER_PIXEL: u32 = 4;

pub(super) struct Pixels<'a> {
    pub bytes: &'a [u8],
    pub stride: u32,
    pub to_i420: ToI420,
}

pub(super) fn readable<'a>(
    layout: Layout,
    bytes: &'a mut [u8],
    expanded: &'a mut Vec<u8>,
) -> io::Result<Pixels<'a>> {
    let mut to_i420: ToI420 = argb_to_i420;
    match layout.format {
        Format::Argb8888 | Format::Xrgb8888 => {}
        Format::Abgr8888 | Format::Xbgr8888 => to_i420 = abgr_to_i420,
        Format::Argb2101010 | Format::Xrgb2101010 => {
            rewrite(bytes, |pixel| pack(pixel >> 22, pixel >> 12, pixel >> 2));
        }
        Format::Abgr2101010 | Format::Xbgr2101010 => {
            rewrite(bytes, |pixel| pack(pixel >> 2, pixel >> 12, pixel >> 22));
        }
        Format::Rgb888 | Format::Bgr888 => {
            if layout.format == Format::Bgr888 {
                to_i420 = abgr_to_i420;
            }
            expand(layout, bytes, expanded);
            return Ok(Pixels {
                bytes: expanded,
                stride: layout.width * BYTES_PER_PIXEL,
                to_i420,
            });
        }
        other => {
            return Err(io::Error::other(format!(
                "the screen uses the unknown pixel format {other:?}"
            )));
        }
    }
    Ok(Pixels {
        bytes,
        stride: layout.stride,
        to_i420,
    })
}

fn rewrite(bytes: &mut [u8], convert: impl Fn(u32) -> u32) {
    for pixel in bytes.as_chunks_mut::<4>().0 {
        *pixel = convert(u32::from_le_bytes(*pixel)).to_le_bytes();
    }
}

fn expand(layout: Layout, bytes: &[u8], expanded: &mut Vec<u8>) {
    expanded.clear();
    for row in bytes.chunks_exact(layout.stride as usize) {
        for [low, middle, high] in &row.as_chunks::<3>().0[..layout.width as usize] {
            expanded.extend_from_slice(&[*low, *middle, *high, u8::MAX]);
        }
    }
}

fn pack(red: u32, green: u32, blue: u32) -> u32 {
    OPAQUE | (red & CHANNEL_MASK) << 16 | (green & CHANNEL_MASK) << 8 | blue & CHANNEL_MASK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(format: Format, pixel: &[u8]) -> u8 {
        let layout = Layout {
            format,
            width: 2,
            height: 2,
            stride: pixel.len() as u32 * 2,
        };
        let (mut bytes, mut expanded) = (pixel.repeat(4), Vec::new());
        let pixels = readable(layout, &mut bytes, &mut expanded).unwrap();
        let (mut y, mut u, mut v) = ([0; 4], [0; 1], [0; 1]);
        (pixels.to_i420)(
            pixels.bytes,
            pixels.stride,
            &mut y,
            2,
            &mut u,
            1,
            &mut v,
            1,
            2,
            2,
        );
        y[0]
    }

    #[test]
    fn every_format_gives_the_same_brightness() {
        let (red, green, blue) = (0x12, 0x34, 0x56);
        let expected = luma(Format::Xrgb8888, &[blue, green, red, 0]);
        assert_eq!(luma(Format::Xbgr8888, &[red, green, blue, 0]), expected);
        assert_eq!(luma(Format::Rgb888, &[blue, green, red]), expected);
        assert_eq!(luma(Format::Bgr888, &[red, green, blue]), expected);
        let [red, green, blue] = [red, green, blue].map(|value| u32::from(value) << 2);
        let xrgb = red << 20 | green << 10 | blue;
        let xbgr = blue << 20 | green << 10 | red;
        assert_eq!(luma(Format::Xrgb2101010, &xrgb.to_le_bytes()), expected);
        assert_eq!(luma(Format::Xbgr2101010, &xbgr.to_le_bytes()), expected);
        assert_ne!(luma(Format::Xrgb8888, &[0x12, 0x34, 0x56, 0]), expected);
    }
}
