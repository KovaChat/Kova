mod about;
#[cfg(not(target_family = "wasm"))]
macro_rules! keyring {
    () => {
        "keyring"
    };
}
#[cfg(target_family = "wasm")]
macro_rules! keyring {
    () => {
        "browser"
    };
}

mod account;
mod accounts;
mod admin;
mod advanced;
mod appearance;
mod block_lists;
mod bridge_login;
mod bridges;
pub mod controls;
mod emails;
mod emoji;
mod encryption;
mod gifs;
mod identity;
mod login_code;
mod media_previews;
mod notifications;
mod pages;
mod prompt;
mod recovery_key;
mod sessions;
mod support;
mod updates;
mod view;
mod voice;

use kova_platform::fs;
use std::path::PathBuf;

use gpui::{App, Global, KeyBinding, actions};
use kova_core::{CameraResolution, DEFAULT_VOLUME, MAX_VOLUME, UpdateChannel};
use serde::{Deserialize, Serialize};

use crate::theme;

pub use view::{Section, SettingsEvent, SettingsView};

#[cfg(not(target_family = "wasm"))]
const APP_DIRECTORY: &str = "kova";
const SETTINGS_FILE: &str = "settings.toml";
const PREVIOUS_FONT: &str = "JetBrainsMono Nerd Font";
const PREVIOUS_TEXT_SIZE: f32 = 13.0;
pub const MIN_TEXT_SIZE: f32 = 11.0;
pub const MAX_TEXT_SIZE: f32 = 20.0;
const DEFAULT_TEXT_SIZE: f32 = theme::TEXT_SIZE;

actions!(
    settings,
    [
        OpenSettings,
        CloseSettings,
        EditProfile,
        AddAccount,
        VoiceSettings,
        GifSettings,
        ZoomIn,
        ZoomOut,
        ResetZoom
    ]
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub text_size: f32,
    pub zoom: u16,
    pub font_family: String,
    pub notifications: bool,
    pub notification_sounds: bool,
    pub read_receipts: bool,
    pub typing_notices: bool,
    pub always_remove_location_data: bool,
    pub hide_address: bool,
    pub hide_address_in_calls: bool,
    pub integrated_gpu: bool,
    pub hardware_encoding: bool,
    pub clock_24h: bool,
    pub compact: bool,
    pub show_avatars: bool,
    pub round_avatars: bool,
    pub show_room_changes: bool,
    pub animate_gifs: bool,
    pub animations: bool,
    pub smooth_scrolling: bool,
    pub message_sounds: bool,
    pub invite_sounds: bool,
    pub call_sounds: bool,
    pub mute_sounds: bool,
    pub show_unjoined_channels: bool,
    pub hide_muted_rooms: bool,
    pub show_members: bool,
    pub link_previews: bool,
    pub encrypted_link_previews: bool,
    pub call_microphone: Option<String>,
    pub call_speaker: Option<String>,
    pub call_camera: Option<String>,
    pub call_camera_height: u32,
    pub call_input_volume: u32,
    pub call_output_volume: u32,
    pub call_noise_suppression: bool,
    pub emoji_pack: Option<(String, String)>,
    pub version_notices: bool,
    pub update_channel: UpdateChannel,
    pub hide_gif_import: bool,
    pub problem_reports: Option<bool>,
    pub dismissed_version: Option<String>,
    pub call_volumes: crate::call::SavedVolumes,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            text_size: DEFAULT_TEXT_SIZE,
            zoom: crate::zoom::DEFAULT,
            font_family: theme::TEXT_FONT.into(),
            notifications: true,
            notification_sounds: true,
            read_receipts: true,
            typing_notices: true,
            always_remove_location_data: false,
            hide_address: false,
            hide_address_in_calls: false,
            integrated_gpu: true,
            hardware_encoding: false,
            clock_24h: true,
            compact: false,
            show_avatars: true,
            round_avatars: false,
            show_room_changes: true,
            animate_gifs: true,
            animations: true,
            smooth_scrolling: true,
            message_sounds: true,
            invite_sounds: true,
            call_sounds: true,
            mute_sounds: true,
            show_unjoined_channels: true,
            hide_muted_rooms: false,
            show_members: true,
            link_previews: true,
            encrypted_link_previews: false,
            call_microphone: None,
            call_speaker: None,
            call_camera: None,
            call_camera_height: CameraResolution::default().height(),
            call_input_volume: DEFAULT_VOLUME,
            call_output_volume: DEFAULT_VOLUME,
            call_noise_suppression: true,
            emoji_pack: None,
            version_notices: true,
            update_channel: UpdateChannel::default(),
            hide_gif_import: false,
            problem_reports: None,
            dismissed_version: None,
            call_volumes: Default::default(),
        }
    }
}

pub fn apply_problem_reports(client: &kova_core::Client, allowed: bool) {
    crate::reports::allow(allowed);
    crate::reports::send_waiting(client, allowed);
}

impl Global for Settings {}

impl Settings {
    pub fn plays_notification_sounds(&self) -> bool {
        self.notifications && self.notification_sounds
    }

    pub fn device_choice(&self) -> kova_core::DeviceChoice {
        kova_core::DeviceChoice {
            microphone: self.call_microphone.as_deref().map(Into::into),
            speaker: self.call_speaker.as_deref().map(Into::into),
            camera: self.call_camera.as_deref().map(Into::into),
            camera_resolution: CameraResolution::from_height(self.call_camera_height),
            input_volume: self.call_input_volume,
            output_volume: self.call_output_volume,
            noise_suppression: self.call_noise_suppression,
        }
    }

    pub fn load() -> Self {
        path()
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .map(Self::clamped)
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let failed = |error: &(dyn std::error::Error + 'static)| {
            kova_core::report_error("save the settings", error);
            error.to_string()
        };
        let path = path().ok_or_else(|| "no config directory".to_string())?;
        let text = toml::to_string(self).map_err(|error| failed(&error))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| failed(&error))?;
        }
        fs::write(path, text).map_err(|error| failed(&error))
    }

    fn clamped(mut self) -> Self {
        self.text_size = self.text_size.clamp(MIN_TEXT_SIZE, MAX_TEXT_SIZE);
        self.zoom = crate::zoom::clamp(self.zoom);
        if self.font_family == PREVIOUS_FONT {
            self.font_family = theme::TEXT_FONT.into();
            if self.text_size == PREVIOUS_TEXT_SIZE {
                self.text_size = DEFAULT_TEXT_SIZE;
            }
        }
        if self.font_family.trim().is_empty() {
            self.font_family = theme::TEXT_FONT.into();
        }
        self.call_input_volume = self.call_input_volume.min(MAX_VOLUME);
        self.call_output_volume = self.call_output_volume.min(MAX_VOLUME);
        self
    }
}

pub fn change(change: impl FnOnce(&mut Settings), cx: &mut App) -> Result<(), String> {
    let mut settings = cx.global::<Settings>().clone();
    change(&mut settings);
    let saved = settings.save();
    install(settings, cx);
    saved
}

pub fn zoom(change_zoom: fn(u16) -> u16, cx: &mut App) -> Result<(), String> {
    let saved = change(
        |settings| settings.zoom = crate::zoom::clamp(change_zoom(settings.zoom)),
        cx,
    );
    cx.refresh_windows();
    saved
}

pub fn install(settings: Settings, cx: &mut App) {
    crate::avatar::set_round(settings.round_avatars);
    crate::zoom::set(settings.zoom);
    cx.set_global(settings);
}

#[cfg(not(target_family = "wasm"))]
pub fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(APP_DIRECTORY).join(SETTINGS_FILE))
}

#[cfg(target_family = "wasm")]
pub fn path() -> Option<PathBuf> {
    Some(kova_core::data_directory().ok()?.join(SETTINGS_FILE))
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ResetZoom, None),
        KeyBinding::new("escape", CloseSettings, Some(view::CONTEXT)),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_take_defaults_and_sizes_are_clamped() {
        let settings: Settings =
            toml::from_str("text_size = 40.0\nnotifications = false\nnotify_all = true").unwrap();
        let settings = settings.clamped();
        assert_eq!(settings.text_size, MAX_TEXT_SIZE);
        assert!(!settings.notifications);
        assert!(settings.read_receipts);
        assert!(settings.animations && settings.smooth_scrolling && settings.mute_sounds);
        assert_eq!(settings.font_family, theme::TEXT_FONT);
    }

    #[test]
    fn the_previous_default_font_moves_to_the_bundled_one() {
        let settings: Settings =
            toml::from_str("text_size = 13.0\nfont_family = \"JetBrainsMono Nerd Font\"").unwrap();
        assert_eq!(settings.clamped(), Settings::default());
    }
}
