use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use matrix_sdk::{
    Client,
    attachment::{
        AttachmentInfo, BaseAudioInfo, BaseFileInfo, BaseImageInfo, BaseVideoInfo, Thumbnail,
    },
    media::{MediaFormat, MediaRequestParameters, MediaThumbnailSettings},
    ruma::{
        OwnedMxcUri, TransactionId, UInt,
        events::{
            Mentions,
            room::{MediaSource, message::TextMessageEventContent},
        },
    },
};
use matrix_sdk_ui::timeline::{AttachmentConfig, AttachmentSource, Timeline};

use crate::{
    Crop, Error, PersonalDataChoice, albums::AlbumMark, personal_data, svg, timeline::UPLOAD_ACTION,
};

const THUMBNAIL_WIDTH: u32 = 800;
const THUMBNAIL_HEIGHT: u32 = 600;
const FULL_SIDE: u32 = 2048;
const LIMIT_PATIENCE: Duration = Duration::from_secs(5);
const OCTET_STREAM: &str = "application/octet-stream";
const EXTENSION_TYPES: [(&str, &str); 25] = [
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("heic", "image/heic"),
    ("heif", "image/heif"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("mov", "video/quicktime"),
    ("mp3", "audio/mpeg"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
    ("flac", "audio/flac"),
    ("aif", "audio/aiff"),
    ("aiff", "audio/aiff"),
    ("oga", "audio/ogg"),
    ("ogg", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("wav", "audio/wav"),
    ("pdf", "application/pdf"),
    ("txt", "text/plain"),
];

#[derive(Clone, Debug)]
pub struct MediaRef {
    pub key: Arc<str>,
    pub hidden: bool,
    pub web: bool,
    pub(crate) source: MediaSource,
}

impl PartialEq for MediaRef {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.web == other.web
    }
}

impl Eq for MediaRef {}

impl MediaRef {
    pub fn is_encrypted(&self) -> bool {
        matches!(self.source, MediaSource::Encrypted(_))
    }

    #[cfg(feature = "mobile")]
    pub fn encryption(&self) -> Option<String> {
        match &self.source {
            MediaSource::Plain(_) => None,
            MediaSource::Encrypted(file) => serde_json::to_string(file).ok(),
        }
    }

    #[cfg(feature = "mobile")]
    pub fn from_parts(key: &str, encryption: Option<&str>, hidden: bool, web: bool) -> Self {
        let source = encryption
            .and_then(|encryption| serde_json::from_str(encryption).ok())
            .map_or_else(|| MediaSource::Plain(key.into()), MediaSource::Encrypted);
        Self {
            hidden,
            web,
            ..Self::new(&source)
        }
    }

    pub(crate) fn check_shown(&self) -> Result<(), Error> {
        if self.hidden {
            return Err(Error::Refused {
                action: "show the picture",
                reason: "You chose not to show pictures in this room.",
            });
        }
        Ok(())
    }

    pub(crate) fn new(source: &MediaSource) -> Self {
        let key = match source {
            MediaSource::Plain(uri) => uri.as_str(),
            MediaSource::Encrypted(file) => file.url.as_str(),
        };
        Self {
            key: key.into(),
            hidden: false,
            web: false,
            source: source.clone(),
        }
    }

    pub(crate) fn from_web(url: &str) -> Self {
        Self {
            web: true,
            ..Self::new(&MediaSource::Plain(url.into()))
        }
    }
}

pub(crate) async fn load(
    client: &Client,
    media: &MediaRef,
    thumbnail: bool,
) -> Result<Vec<u8>, Error> {
    media.check_shown()?;
    if thumbnail {
        let format = MediaFormat::Thumbnail(MediaThumbnailSettings::new(
            UInt::from(THUMBNAIL_WIDTH),
            UInt::from(THUMBNAIL_HEIGHT),
        ));
        if let Ok(bytes) = fetch(client, media, format).await {
            return draw(bytes, THUMBNAIL_WIDTH).await;
        }
    }
    let bytes = fetch(client, media, MediaFormat::File).await?;
    draw(
        bytes,
        if thumbnail {
            THUMBNAIL_WIDTH
        } else {
            FULL_SIDE
        },
    )
    .await
}

async fn draw(bytes: Vec<u8>, size: u32) -> Result<Vec<u8>, Error> {
    if !svg::is_svg(&bytes) {
        return Ok(bytes);
    }
    svg::to_png(bytes, size).await.ok_or(Error::Refused {
        action: "show the picture",
        reason: "This drawing is broken or too large to show safely.",
    })
}

pub(crate) async fn fetch(
    client: &Client,
    media: &MediaRef,
    format: MediaFormat,
) -> Result<Vec<u8>, Error> {
    let request = MediaRequestParameters {
        source: media.source.clone(),
        format,
    };
    client
        .media()
        .get_media_content(&request, true)
        .await
        .map_err(|error| Error::matrix("download the file")(&error))
}

#[derive(Clone, Debug)]
pub enum UploadSource {
    Path(PathBuf),
    Data { bytes: Vec<u8>, name: String },
}

#[derive(Debug)]
pub struct PickedFile {
    pub source: UploadSource,
    pub details: Option<MediaDetails>,
}

#[derive(Debug)]
pub enum MediaDetails {
    Video {
        width: u32,
        height: u32,
        duration_ms: u64,
        thumbnail: Option<VideoThumbnail>,
    },
    Voice {
        duration_ms: u64,
        waveform: Vec<f32>,
    },
}

#[derive(Debug)]
pub struct VideoThumbnail {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub(crate) struct Stored {
    pub url: OwnedMxcUri,
    pub size: usize,
}

pub(crate) async fn store(
    client: &Client,
    mime_type: &mime::Mime,
    bytes: Vec<u8>,
    action: &'static str,
) -> Result<Stored, Error> {
    let bytes = personal_data::cleaned(bytes, action).await?;
    let size = bytes.len();
    let response = client
        .media()
        .upload(mime_type, bytes, None)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    Ok(Stored {
        url: response.content_uri,
        size,
    })
}

pub(crate) async fn store_picture(client: &Client, path: &Path) -> Result<OwnedMxcUri, Error> {
    let bytes = kova_platform::async_fs::read(path)
        .await
        .map_err(Error::Storage)?;
    let stored = store(client, &mime_type(path), bytes, "upload the picture").await?;
    Ok(stored.url)
}

pub(crate) async fn store_cropped(
    client: &Client,
    path: &Path,
    crop: Crop,
    side: u32,
) -> Result<OwnedMxcUri, Error> {
    let action = "upload the picture";
    let bytes = kova_platform::async_fs::read(path)
        .await
        .map_err(Error::Storage)?;
    let png = kova_platform::task::spawn_blocking(move || cropped_png(&bytes, crop, side))
        .await
        .map_err(|error| Error::text(action, error))?
        .ok_or(Error::Refused {
            action,
            reason: "That file isn't a picture. Choose one like a PNG or JPEG.",
        })?;
    Ok(store(client, &mime::IMAGE_PNG, png, action).await?.url)
}

pub fn decode_upright(bytes: &[u8]) -> Option<image::DynamicImage> {
    if crate::heic::is_heic(bytes) {
        return crate::heic::decode_heic(bytes);
    }
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = image::ImageDecoder::orientation(&mut decoder).ok();
    let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Some(image)
}

fn cropped_png(bytes: &[u8], crop: Crop, side: u32) -> Option<Vec<u8>> {
    let image = decode_upright(bytes)?;
    let (width, height) = (image.width() as f32, image.height() as f32);
    let part = |start: f32, length: f32, total: f32| {
        let length = (length.clamp(0.0, 1.0) * total).max(1.0);
        let start = (start.clamp(0.0, 1.0) * total).min(total - length);
        (start as u32, length as u32)
    };
    let (x, cut_width) = part(crop.x, crop.width, width);
    let (y, cut_height) = part(crop.y, crop.height, height);
    let mut cut = image.crop_imm(x, y, cut_width, cut_height);
    if cut.width() > side || cut.height() > side {
        cut = cut.resize(side, side, image::imageops::FilterType::Lanczos3);
    }
    let mut png = std::io::Cursor::new(Vec::new());
    cut.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

pub(crate) async fn upload(
    timeline: &Timeline,
    PickedFile { source, details }: PickedFile,
    choice: Option<PersonalDataChoice>,
    caption: Option<(TextMessageEventContent, Mentions)>,
    mark: Option<AlbumMark>,
) -> Result<(), Error> {
    let (mut bytes, filename) = personal_data::checked(source, UPLOAD_ACTION, choice).await?;
    let mime_type = mime_type(Path::new(&filename));
    let (caption, mentions) = caption.unzip();
    let mut config = AttachmentConfig {
        mentions,
        caption,
        ..AttachmentConfig::default()
    };
    if let Some(mark) = mark {
        let transaction_id = TransactionId::new();
        config.extra_content = mark.attach(transaction_id.clone());
        config.txn_id = Some(transaction_id);
    }
    if mime_type.type_() == mime::IMAGE {
        let image_type = mime_type.clone();
        let (same, details) = kova_platform::task::spawn_blocking(move || {
            let details = crate::attachment::image_details(&bytes, &image_type);
            (bytes, details)
        })
        .await
        .map_err(|error| Error::text(UPLOAD_ACTION, error))?;
        bytes = same;
        config.info = details.info;
        config.thumbnail = details.thumbnail;
    }
    let size = UInt::new(bytes.len() as u64);
    match details {
        Some(MediaDetails::Video {
            width,
            height,
            duration_ms,
            mut thumbnail,
        }) => {
            if let Some(thumbnail) = &mut thumbnail {
                let jpeg = std::mem::take(&mut thumbnail.jpeg);
                thumbnail.jpeg = personal_data::cleaned(jpeg, UPLOAD_ACTION).await?;
            }
            let blurhash = thumbnail
                .as_ref()
                .and_then(|thumbnail| image::load_from_memory(&thumbnail.jpeg).ok())
                .as_ref()
                .and_then(crate::attachment::blurhash);
            config.info = Some(AttachmentInfo::Video(BaseVideoInfo {
                duration: Some(Duration::from_millis(duration_ms)),
                width: Some(UInt::from(width)),
                height: Some(UInt::from(height)),
                size,
                blurhash,
            }));
            config.thumbnail = thumbnail.and_then(|thumbnail| {
                Some(Thumbnail {
                    size: UInt::new(thumbnail.jpeg.len() as u64)?,
                    width: UInt::from(thumbnail.width),
                    height: UInt::from(thumbnail.height),
                    content_type: mime::IMAGE_JPEG,
                    data: thumbnail.jpeg,
                })
            });
        }
        Some(MediaDetails::Voice {
            duration_ms,
            waveform,
        }) => {
            config.info = Some(AttachmentInfo::Voice(BaseAudioInfo {
                duration: Some(Duration::from_millis(duration_ms)),
                size,
                waveform: Some(waveform),
            }));
        }
        None if config.info.is_none() => config.info = Some(plain_info(&mime_type, size)),
        None => {}
    }
    if is_too_large(&timeline.room().client(), bytes.len()).await {
        config.thumbnail = None;
    }
    timeline
        .send_attachment(
            AttachmentSource::Data { bytes, filename },
            mime_type,
            config,
        )
        .use_send_queue()
        .await
        .map_err(|error| Error::matrix(UPLOAD_ACTION)(&error))
}

// The SDK uploads the thumbnail before it compares the file with the limit.
async fn is_too_large(client: &Client, size: usize) -> bool {
    let limit =
        kova_platform::time::timeout(LIMIT_PATIENCE, client.load_or_fetch_max_upload_size()).await;
    matches!(limit, Ok(Ok(limit)) if size as u64 > u64::from(limit))
}

fn plain_info(mime_type: &mime::Mime, size: Option<UInt>) -> AttachmentInfo {
    match mime_type.type_() {
        mime::IMAGE => AttachmentInfo::Image(BaseImageInfo {
            size,
            ..BaseImageInfo::default()
        }),
        mime::VIDEO => AttachmentInfo::Video(BaseVideoInfo {
            size,
            ..BaseVideoInfo::default()
        }),
        mime::AUDIO => AttachmentInfo::Audio(BaseAudioInfo {
            size,
            ..BaseAudioInfo::default()
        }),
        _ => AttachmentInfo::File(BaseFileInfo { size }),
    }
}

pub(crate) fn mime_type(path: &Path) -> mime::Mime {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    EXTENSION_TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map_or(OCTET_STREAM, |(_, mime_type)| mime_type)
        .parse()
        .expect("mime table holds valid types")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crop_cuts_the_chosen_part_and_stays_inside_the_picture() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(400, 200)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let size = |crop, side| {
            let bytes = cropped_png(png.get_ref(), crop, side).unwrap();
            let image = image::load_from_memory(&bytes).unwrap();
            (image.width(), image.height())
        };
        let half = Crop {
            x: 0.5,
            y: 0.0,
            width: 0.5,
            height: 1.0,
        };
        assert_eq!(size(half, 1024), (200, 200));
        let outside = Crop {
            x: 0.9,
            y: 0.9,
            width: 0.5,
            height: 0.5,
        };
        assert_eq!(size(outside, 1024), (200, 100));
        assert_eq!(size(half, 100), (100, 100));
        assert!(cropped_png(b"not a picture", half, 100).is_none());
    }

    #[test]
    fn extensions_map_to_mime_types_case_insensitively() {
        assert_eq!(mime_type(Path::new("cat.GIF")).essence_str(), "image/gif");
        assert_eq!(
            mime_type(Path::new("notes.txt")).essence_str(),
            "text/plain"
        );
        assert_eq!(
            mime_type(Path::new("archive.zst")).essence_str(),
            OCTET_STREAM
        );
        assert_eq!(mime_type(Path::new("README")).essence_str(), OCTET_STREAM);
        assert_eq!(
            mime_type(Path::new("IMG_1.HEIC")).essence_str(),
            "image/heic"
        );
        assert_eq!(
            mime_type(Path::new("voice-message.m4a")).essence_str(),
            "audio/mp4"
        );
    }
}
