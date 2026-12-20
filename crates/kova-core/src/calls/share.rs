use std::sync::Arc;

pub const BITRATE_720P: u64 = 2_500_000;
pub const BITRATE_1080P: u64 = 4_500_000;
pub const BITRATE_1440P: u64 = 7_000_000;
pub const BITRATE_SOURCE: u64 = 9_000_000;
const LOW_RATE_NUMERATOR: u64 = 3;
const LOW_RATE_DENOMINATOR: u64 = 5;
const HIGH_RATE_NUMERATOR: u64 = 3;
const HIGH_RATE_DENOMINATOR: u64 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShareResolution {
    P720,
    #[default]
    P1080,
    P1440,
    Source,
}

impl ShareResolution {
    pub const ALL: [Self; 4] = [Self::P720, Self::P1080, Self::P1440, Self::Source];

    pub fn label(self) -> &'static str {
        match self {
            Self::P720 => "720p",
            Self::P1080 => "1080p",
            Self::P1440 => "1440p",
            Self::Source => "Source",
        }
    }

    pub(crate) fn height(self) -> Option<u32> {
        match self {
            Self::P720 => Some(720),
            Self::P1080 => Some(1080),
            Self::P1440 => Some(1440),
            Self::Source => None,
        }
    }

    fn bitrate(self) -> u64 {
        match self {
            Self::P720 => BITRATE_720P,
            Self::P1080 => BITRATE_1080P,
            Self::P1440 => BITRATE_1440P,
            Self::Source => BITRATE_SOURCE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShareFrameRate {
    Fps15,
    #[default]
    Fps30,
    Fps60,
}

impl ShareFrameRate {
    pub const ALL: [Self; 3] = [Self::Fps15, Self::Fps30, Self::Fps60];

    pub fn frames_per_second(self) -> u32 {
        match self {
            Self::Fps15 => 15,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShareAudio {
    #[default]
    Off,
    System,
    App(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioApp {
    pub serial: u32,
    pub name: Arc<str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareSettings {
    pub source: Option<ShareSource>,
    pub resolution: ShareResolution,
    pub frame_rate: ShareFrameRate,
    pub audio: ShareAudio,
    pub hardware_encoding: bool,
}

impl ShareSettings {
    pub fn bitrate(&self) -> u64 {
        let base = self.resolution.bitrate();
        match self.frame_rate {
            ShareFrameRate::Fps15 => base * LOW_RATE_NUMERATOR / LOW_RATE_DENOMINATOR,
            ShareFrameRate::Fps30 => base,
            ShareFrameRate::Fps60 => base * HIGH_RATE_NUMERATOR / HIGH_RATE_DENOMINATOR,
        }
    }

    pub(crate) fn needs_restart(&self, other: &Self) -> bool {
        self.source != other.source || self.audio != other.audio
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareSource {
    pub id: u64,
    pub title: Arc<str>,
    pub window: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ShareOptions {
    pub portal: bool,
    pub sources: Vec<ShareSource>,
    pub audio_apps: Vec<AudioApp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenShare {
    pub source: Arc<str>,
    pub settings: ShareSettings,
}

pub(crate) fn scaled_size(width: u32, height: u32, target: Option<u32>) -> (u32, u32) {
    match target {
        Some(target) if target < height => {
            let scaled_width = (u64::from(width) * u64::from(target) / u64::from(height)) as u32;
            (scaled_width.max(2) & !1, target & !1)
        }
        _ => (width, height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitrate_follows_resolution_and_frame_rate() {
        let mut settings = ShareSettings::default();
        assert_eq!(settings.bitrate(), BITRATE_1080P);
        settings.frame_rate = ShareFrameRate::Fps60;
        assert_eq!(settings.bitrate(), BITRATE_1080P * 3 / 2);
        settings.resolution = ShareResolution::P720;
        settings.frame_rate = ShareFrameRate::Fps15;
        assert_eq!(settings.bitrate(), BITRATE_720P * 3 / 5);
    }

    #[test]
    fn frames_scale_down_to_the_preset_and_never_up() {
        assert_eq!(scaled_size(2560, 1440, Some(1080)), (1920, 1080));
        assert_eq!(scaled_size(1280, 800, Some(1080)), (1280, 800));
        assert_eq!(scaled_size(1281, 801, Some(720)), (1150, 720));
        assert_eq!(scaled_size(3840, 2160, None), (3840, 2160));
    }
}
