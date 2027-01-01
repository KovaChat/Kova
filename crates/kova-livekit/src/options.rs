use serde::{Serialize, Serializer};

use crate::track::TrackSource;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct VideoEncoding {
    #[serde(rename = "maxBitrate")]
    pub max_bitrate: u64,
    #[serde(rename = "maxFramerate")]
    pub max_framerate: f64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct VideoPreset {
    pub width: u32,
    pub height: u32,
    pub encoding: VideoEncoding,
}

impl VideoPreset {
    pub const fn new(width: u32, height: u32, max_bitrate: u64, max_framerate: f64) -> Self {
        Self {
            width,
            height,
            encoding: VideoEncoding {
                max_bitrate,
                max_framerate,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoCodec {
    VP8,
    H264,
}

/// The browser decides where it encodes, so this is only here to be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoEncoderBackend {
    Auto,
    Hardware,
    Software,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackPublishOptions {
    pub video_encoding: Option<VideoEncoding>,
    pub video_codec: VideoCodec,
    pub dtx: bool,
    pub simulcast_layers: Option<Vec<VideoPreset>>,
    #[serde(serialize_with = "source_name")]
    pub source: TrackSource,
    #[serde(skip)]
    pub video_encoder: VideoEncoderBackend,
}

fn source_name<S: Serializer>(source: &TrackSource, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(source.name())
}

impl Default for TrackPublishOptions {
    fn default() -> Self {
        Self {
            video_encoding: None,
            video_codec: VideoCodec::VP8,
            dtx: true,
            simulcast_layers: None,
            source: TrackSource::Unknown,
            video_encoder: VideoEncoderBackend::Auto,
        }
    }
}
