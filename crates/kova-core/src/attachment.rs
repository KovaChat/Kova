use std::io::Cursor;

use image::{DynamicImage, ImageFormat, imageops::FilterType};
use matrix_sdk::{
    attachment::{AttachmentInfo, BaseImageInfo, Thumbnail},
    ruma::UInt,
};

use crate::svg;

const THUMBNAIL_WIDTH: u32 = 800;
const THUMBNAIL_HEIGHT: u32 = 600;
const MAX_SVG_SIDE: u32 = 800;
const BLURHASH_SIZE: u32 = 64;
const BLURHASH_COMPONENTS: (u32, u32) = (4, 3);
const BLURHASH_PUNCH: f32 = 1.0;
const WEBP_ANIMATION_CHUNK: &[u8] = b"ANIM";
const WEBP_HEADER_SCAN: usize = 64;

#[derive(Default)]
pub(crate) struct ImageDetails {
    pub info: Option<AttachmentInfo>,
    pub thumbnail: Option<Thumbnail>,
}

pub(crate) fn image_details(bytes: &[u8], mime_type: &mime::Mime) -> ImageDetails {
    let animated = is_animated(mime_type, bytes);
    let heic = crate::heic::is_heic(bytes);
    let svg = svg::is_svg(bytes);
    let decoded = if svg {
        svg::decode(bytes, MAX_SVG_SIDE)
    } else if heic {
        crate::heic::decode_heic(bytes)
    } else {
        image::load_from_memory(bytes).ok()
    };
    let size = decoded
        .as_ref()
        .map(|image| (image.width(), image.height()))
        .or_else(|| {
            imagesize::blob_size(bytes)
                .ok()
                .map(|size| (size.width as u32, size.height as u32))
        });
    let blurhash = decoded.as_ref().and_then(blurhash);
    let thumbnail = decoded
        .filter(|image| animated || heic || svg || needs_thumbnail(image.width(), image.height()))
        .and_then(|image| thumbnail(&image));
    ImageDetails {
        info: size.map(|(width, height)| {
            AttachmentInfo::Image(BaseImageInfo {
                width: Some(UInt::from(width)),
                height: Some(UInt::from(height)),
                size: UInt::new(bytes.len() as u64),
                is_animated: Some(animated),
                blurhash,
            })
        }),
        thumbnail,
    }
}

pub(crate) fn blurhash(image: &DynamicImage) -> Option<String> {
    let small = image.thumbnail(BLURHASH_SIZE, BLURHASH_SIZE).into_rgba8();
    blurhash::encode(
        BLURHASH_COMPONENTS.0,
        BLURHASH_COMPONENTS.1,
        small.width(),
        small.height(),
        small.as_raw(),
    )
    .ok()
}

pub fn decode_blurhash(hash: &str, width: u32, height: u32) -> Option<Vec<u8>> {
    blurhash::decode(hash, width, height, BLURHASH_PUNCH).ok()
}

fn is_animated(mime_type: &mime::Mime, bytes: &[u8]) -> bool {
    match mime_type.essence_str() {
        "image/gif" => true,
        "image/webp" => bytes
            .get(..WEBP_HEADER_SCAN)
            .unwrap_or(bytes)
            .windows(WEBP_ANIMATION_CHUNK.len())
            .any(|window| window == WEBP_ANIMATION_CHUNK),
        _ => false,
    }
}

fn needs_thumbnail(width: u32, height: u32) -> bool {
    width > THUMBNAIL_WIDTH || height > THUMBNAIL_HEIGHT
}

fn thumbnail(image: &DynamicImage) -> Option<Thumbnail> {
    let small = if needs_thumbnail(image.width(), image.height()) {
        image.resize(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT, FilterType::Triangle)
    } else {
        image.clone()
    };
    let mut data = Vec::new();
    small
        .write_to(&mut Cursor::new(&mut data), ImageFormat::Png)
        .ok()?;
    Some(Thumbnail {
        size: UInt::new(data.len() as u64)?,
        width: UInt::from(small.width()),
        height: UInt::from(small.height()),
        content_type: mime::IMAGE_PNG,
        data,
    })
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut data = Vec::new();
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(width, height, Rgba([255, 0, 0, 255])))
            .write_to(&mut Cursor::new(&mut data), ImageFormat::Png)
            .unwrap();
        data
    }

    #[test]
    fn animated_images_get_a_still_thumbnail_and_full_info() {
        let bytes = png(40, 30);
        let config = image_details(&bytes, &mime::IMAGE_GIF);
        let Some(AttachmentInfo::Image(info)) = config.info else {
            panic!("image info")
        };
        assert_eq!(info.width, Some(UInt::from(40u32)));
        assert_eq!(info.height, Some(UInt::from(30u32)));
        assert_eq!(info.size, UInt::new(bytes.len() as u64));
        assert_eq!(info.is_animated, Some(true));
        let thumbnail = config.thumbnail.expect("thumbnail");
        assert_eq!(thumbnail.content_type, mime::IMAGE_PNG);
        assert_eq!(thumbnail.width, UInt::from(40u32));
    }

    #[test]
    fn blurhashes_decode_back_to_the_main_color() {
        let image = image::load_from_memory(&png(90, 60)).unwrap();
        let hash = blurhash(&image).unwrap();
        let pixels = decode_blurhash(&hash, 4, 3).unwrap();
        assert_eq!(pixels.len(), 4 * 3 * 4);
        assert!(pixels[0] > 200 && pixels[1] < 60 && pixels[3] == 255);
        assert_eq!(decode_blurhash("nope", 4, 3), None);
    }

    #[test]
    fn large_stills_are_scaled_down_and_small_stills_need_no_thumbnail() {
        let big = image_details(&png(1600, 900), &mime::IMAGE_PNG);
        let thumbnail = big.thumbnail.expect("thumbnail");
        assert_eq!(thumbnail.width, UInt::from(800u32));
        assert_eq!(thumbnail.height, UInt::from(450u32));
        assert!(
            image_details(&png(100, 100), &mime::IMAGE_PNG)
                .thumbnail
                .is_none()
        );
    }
}
