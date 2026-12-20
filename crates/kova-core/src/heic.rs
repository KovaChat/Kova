use std::io::Cursor;

use heif_oxide::Pixels;
use image::{DynamicImage, ImageBuffer, ImageFormat, RgbImage, RgbaImage};

const FILE_TYPE_BOX: &[u8] = b"ftyp";
const HEIC_BRANDS: [&[u8]; 8] = [
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1",
];

pub fn is_heic(bytes: &[u8]) -> bool {
    bytes.get(4..8) == Some(FILE_TYPE_BOX)
        && bytes
            .get(8..12)
            .is_some_and(|brand| HEIC_BRANDS.contains(&brand))
}

pub fn decode_heic(bytes: &[u8]) -> Option<DynamicImage> {
    let decoded = heif_oxide::decode_bytes(bytes).ok()?;
    let (width, height) = (decoded.width, decoded.height);
    match decoded.pixels {
        Pixels::Rgb8(samples) => {
            RgbImage::from_raw(width, height, samples).map(DynamicImage::ImageRgb8)
        }
        Pixels::Rgba8(samples) => {
            RgbaImage::from_raw(width, height, samples).map(DynamicImage::ImageRgba8)
        }
        Pixels::Rgb16(samples) => {
            ImageBuffer::from_raw(width, height, samples).map(DynamicImage::ImageRgb16)
        }
        Pixels::Rgba16(samples) => {
            ImageBuffer::from_raw(width, height, samples).map(DynamicImage::ImageRgba16)
        }
    }
}

pub(crate) fn to_png(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    decode_heic(bytes)?
        .thumbnail(size, size)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heic_files_are_sniffed_from_their_brand() {
        assert!(is_heic(b"\0\0\0\x18ftypheic\0\0\0\0"));
        assert!(is_heic(b"\0\0\0\x18ftypmif1\0\0\0\0"));
        assert!(!is_heic(b"\0\0\0\x18ftypisom\0\0\0\0"));
        assert!(!is_heic(b"\x89PNG"));
    }
}
