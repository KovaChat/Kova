use std::{path::Path, sync::Arc};

use imagesize::ImageType;
use matrix_sdk::Client;
use serde_json::{Value, json};

use crate::{
    emoji::{
        PackUsage,
        packs::{EMOTICON_USAGE, STICKER_USAGE},
        shortcode::MAX_IMAGE_BYTES,
    },
    media,
};

const KILOBYTE: u64 = 1024;
const MEGABYTE: u64 = KILOBYTE * KILOBYTE;

#[derive(Clone, Debug, Default)]
pub struct ExistingImage {
    pub url: Arc<str>,
    pub usage: PackUsage,
    pub body: Option<Arc<str>>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub mimetype: Option<Arc<str>>,
}

impl ExistingImage {
    pub(super) fn entry(&self) -> Value {
        let mut entry = json!({ "url": &*self.url });
        match self.usage {
            PackUsage::Emoticon => entry["usage"] = json!([EMOTICON_USAGE]),
            PackUsage::Sticker => entry["usage"] = json!([STICKER_USAGE]),
            PackUsage::Both => {}
        }
        if let Some(body) = &self.body {
            entry["body"] = json!(&**body);
        }
        let mut info = serde_json::Map::new();
        info.extend(self.width.map(|width| ("w".into(), width.into())));
        info.extend(self.height.map(|height| ("h".into(), height.into())));
        info.extend(
            self.mimetype
                .as_deref()
                .map(|mimetype| ("mimetype".into(), mimetype.into())),
        );
        if !info.is_empty() {
            entry["info"] = info.into();
        }
        entry
    }
}

pub(super) async fn upload(client: &Client, path: &Path) -> Result<Value, String> {
    let length = kova_platform::async_fs::metadata(path)
        .await
        .map_err(|error| error.to_string())?
        .len();
    if length > MAX_IMAGE_BYTES {
        return Err(format!(
            "{} is over the {} limit",
            size_label(length),
            size_label(MAX_IMAGE_BYTES)
        ));
    }
    let bytes = kova_platform::async_fs::read(path)
        .await
        .map_err(|error| error.to_string())?;
    let mime_type = match imagesize::image_type(&bytes) {
        Ok(ImageType::Png) => "image/png",
        Ok(ImageType::Gif) => "image/gif",
        Ok(ImageType::Webp) => "image/webp",
        Ok(ImageType::Jpeg) => "image/jpeg",
        _ => return Err("not a PNG, GIF, WebP or JPEG image".into()),
    };
    let size = imagesize::blob_size(&bytes).ok();
    let parsed: mime::Mime = mime_type.parse().expect("image types are valid");
    let stored = media::store(client, &parsed, bytes, "upload the picture")
        .await
        .map_err(|error| error.to_string())?;
    let mut info = json!({ "mimetype": mime_type, "size": stored.size });
    if let Some(size) = size {
        info["w"] = json!(size.width);
        info["h"] = json!(size.height);
    }
    Ok(json!({ "url": stored.url.to_string(), "info": info }))
}

fn size_label(bytes: u64) -> String {
    if bytes >= MEGABYTE {
        format!("{:.1} MB", bytes as f64 / MEGABYTE as f64)
    } else {
        format!("{} KB", bytes.div_ceil(KILOBYTE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_images_keep_their_use_and_size() {
        let sticker = ExistingImage {
            url: "mxc://x.org/frog".into(),
            usage: PackUsage::Sticker,
            body: Some("A frog".into()),
            width: Some(256),
            ..ExistingImage::default()
        };
        assert_eq!(
            sticker.entry(),
            json!({
                "url": "mxc://x.org/frog",
                "usage": ["sticker"],
                "body": "A frog",
                "info": { "w": 256 }
            })
        );
        let plain = ExistingImage {
            url: "mxc://x.org/frog".into(),
            ..ExistingImage::default()
        };
        assert_eq!(plain.entry(), json!({ "url": "mxc://x.org/frog" }));
    }

    #[test]
    fn sizes_read_as_kilobytes_or_megabytes() {
        assert_eq!(size_label(1), "1 KB");
        assert_eq!(size_label(MAX_IMAGE_BYTES), "1.0 MB");
        assert_eq!(size_label(3 * MEGABYTE + MEGABYTE / 2), "3.5 MB");
    }
}
