mod audio;
mod controls;
mod pipeline;
mod spot;
mod video;

use std::{cell::Cell, path::Path, rc::Rc, sync::Arc};

use gpui::{Context, Entity, SharedString, Task, Window, prelude::*};
use kova_core::{MediaCommand, MediaEvent, one_line};

use crate::multimedia::{Picture, Playback, Update};

use super::{ChatView, media, viewer::Caption};

pub use audio::{AudioInfo, render_audio, voice_bars};
pub use spot::{Clip, Spot};
pub use video::{VideoInfo, render_video};

const MILLIS_PER_SECOND: u64 = 1000;
const SECONDS_PER_MINUTE: u64 = 60;
const AUDIO_FRAME_SIZE: (u32, u32) = (1, 1);

pub struct Volume {
    level: f32,
    muted: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Self {
            level: 1.0,
            muted: false,
        }
    }
}

pub struct Player {
    spot: Spot,
    key: Arc<str>,
    inline_size: (u32, u32),
    frame_size: (u32, u32),
    path: Option<Rc<Path>>,
    playback: Option<Playback>,
    picture: Entity<Picture>,
    has_picture: bool,
    playing: bool,
    ended: bool,
    failed: bool,
    loading: SharedString,
    fullscreen: bool,
    overlay: Option<Rc<VideoInfo>>,
    caption: Option<Caption>,
    position_ms: u64,
    duration_ms: Option<u64>,
    time: SharedString,
    seek_track: Rc<Cell<(f32, f32)>>,
    volume_track: Rc<Cell<(f32, f32)>>,
    seen: Rc<Cell<bool>>,
    _updates: Option<Task<()>>,
    _release: Option<Task<()>>,
}

impl Player {
    pub fn is_in_thread(&self) -> bool {
        self.spot.in_thread()
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn progress(&self) -> f32 {
        match self.duration_ms {
            Some(duration) if duration > 0 => {
                (self.position_ms as f32 / duration as f32).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    fn update_time(&mut self) {
        let time = time_label(self.position_ms, self.duration_ms);
        if time != self.time {
            self.time = time;
        }
    }

    fn is_active(&self) -> bool {
        self.playing && !self.failed && self.playback.is_some()
    }

    fn needs_tick(&self) -> bool {
        self.is_active() && !self.has_picture
    }
}

impl ChatView {
    fn active_player(&self, spot: &Spot) -> Option<&Player> {
        self.player.as_ref().filter(|player| player.spot == *spot)
    }

    pub fn toggle_playback(&mut self, clip: &Clip, window: &Window, cx: &mut Context<Self>) {
        if let Some(player) = self
            .player
            .as_mut()
            .filter(|player| player.spot == clip.spot && !player.failed)
        {
            if player.path.is_none() {
                return;
            }
            let replayed = std::mem::take(&mut player.ended);
            if replayed {
                player.position_ms = 0;
            }
            player.playing = !player.playing;
            if let Some(playback) = &player.playback {
                if replayed {
                    playback.seek(0);
                }
                playback.set_playing(player.playing);
            } else {
                self.start_pipeline(cx);
            }
            self.release_when_idle(cx);
            cx.notify();
            return;
        }
        let same_file = self
            .player
            .take_if(|player| player.key == clip.media.key && !player.failed);
        self.stop_player();
        let scale = window.scale_factor();
        let inline_size = clip.size.map_or(AUDIO_FRAME_SIZE, |size| {
            let (width, height) = media::fit(Some(size), media::max_width(0));
            ((width * scale) as u32, (height * scale) as u32)
        });
        self.player = Some(Player {
            spot: clip.spot.clone(),
            key: clip.media.key.clone(),
            inline_size,
            frame_size: inline_size,
            path: same_file.as_ref().and_then(|player| player.path.clone()),
            playback: None,
            picture: cx.new(|cx| Picture::new(crate::theme::RADIUS, cx)),
            has_picture: false,
            playing: true,
            ended: false,
            failed: false,
            loading: same_file
                .as_ref()
                .map(|player| player.loading.clone())
                .unwrap_or_default(),
            fullscreen: false,
            overlay: None,
            caption: None,
            position_ms: 0,
            duration_ms: clip.duration_ms,
            time: time_label(0, clip.duration_ms),
            seek_track: Rc::default(),
            volume_track: Rc::default(),
            seen: Rc::new(Cell::new(true)),
            _updates: None,
            _release: None,
        });
        if same_file.is_none() {
            self.client.media(MediaCommand::Open(clip.media.clone()));
        }
        drop(same_file);
        self.start_pipeline(cx);
        cx.notify();
    }

    pub fn stop_player(&mut self) {
        let Some(player) = self.player.take() else {
            return;
        };
        let key = player.key.clone();
        drop(player);
        self.client.media(MediaCommand::Close(key));
    }

    pub fn media_event(
        &mut self,
        event: MediaEvent,
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        match event {
            MediaEvent::Opened { key, path } => self.player_opened(&key, &path, cx),
            MediaEvent::Progress {
                key,
                received,
                total: Some(total),
            } => {
                let percent = (received * 100 / total.max(1)).min(100) as u8;
                if let Some(shown) = self.downloads.get_mut(&key)
                    && *shown != percent
                {
                    *shown = percent;
                    cx.notify();
                }
                if let Some(player) = self.player.as_mut().filter(|player| player.key == key) {
                    let label = format!("Loading {percent}%").into();
                    if player.loading != label {
                        player.loading = label;
                        cx.notify();
                    }
                }
            }
            MediaEvent::Failed { key, error } => {
                self.downloads.remove(&key);
                match self.player.as_mut().filter(|player| player.key == key) {
                    Some(player) => player.failed = true,
                    None => self.composer_error = Some(crate::errors::sentence(&error)),
                }
                cx.notify();
            }
            MediaEvent::Saved { key, path } => {
                crate::files::saved(&path, cx);
                self.downloads.remove(&key);
                cx.notify();
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                return Some(format!("Saved {}", one_line(&name)).into());
            }
            MediaEvent::Progress { .. } | MediaEvent::Playable { .. } => {}
        }
        None
    }

    fn player_opened(&mut self, key: &str, path: &Path, cx: &mut Context<Self>) {
        let Some(player) = self
            .player
            .as_mut()
            .filter(|player| &*player.key == key && player.path.is_none())
        else {
            return;
        };
        player.path = Some(path.into());
        self.start_pipeline(cx);
    }

    fn player_update(&mut self, update: Update, cx: &mut Context<Self>) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        let first_frame = update.frame.is_some() && !player.has_picture;
        if let Some(frame) = update.frame {
            if let Some(position) = frame.position_ms {
                player.position_ms = position;
            }
            player.has_picture = true;
            player.picture.update(cx, |picture, cx| {
                picture.show(frame.width, frame.height, frame.bgra, cx)
            });
        } else if let Some(position) = player.playback.as_ref().and_then(Playback::position_ms) {
            player.position_ms = position;
        }
        if let Some(duration) = player.playback.as_ref().and_then(Playback::duration_ms) {
            player.duration_ms = Some(duration);
        }
        if update.ended {
            player.ended = true;
            player.playing = false;
            if let Some(playback) = &player.playback {
                playback.set_playing(false);
            }
            if let Some(duration) = player.duration_ms {
                player.position_ms = duration;
            }
        }
        player.failed |= update.failed;
        let time = player.time.clone();
        player.update_time();
        if first_frame || update.ended || update.failed || time != player.time {
            cx.notify();
        }
        if update.ended {
            self.release_when_idle(cx);
        }
    }

    fn seek_player(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        let Some(duration) = player.duration_ms.filter(|_| player.path.is_some()) else {
            return;
        };
        let Some(fraction) = track_fraction(player.seek_track.get(), x) else {
            return;
        };
        player.position_ms = (duration as f32 * fraction) as u64;
        player.update_time();
        player.playing |= std::mem::take(&mut player.ended);
        if let Some(playback) = &player.playback {
            playback.seek(player.position_ms);
            playback.set_playing(player.playing);
        } else if player.playing {
            self.start_pipeline(cx);
        }
        self.release_when_idle(cx);
        cx.notify();
    }

    fn set_volume_at(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let Some(level) = track_fraction(player.volume_track.get(), x) else {
            return;
        };
        self.volume = Volume {
            level,
            muted: false,
        };
        if let Some(playback) = &player.playback {
            playback.set_volume(level);
            playback.set_muted(false);
        }
        cx.notify();
    }

    fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.volume.muted = !self.volume.muted;
        if let Some(playback) = self
            .player
            .as_ref()
            .and_then(|player| player.playback.as_ref())
        {
            playback.set_muted(self.volume.muted);
        }
        cx.notify();
    }

    fn toggle_fullscreen(
        &mut self,
        video: &Rc<VideoInfo>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let caption = self
            .player
            .as_ref()
            .filter(|player| !player.fullscreen)
            .and_then(|player| self.caption(&player.spot));
        let Some(player) = self.player.as_mut() else {
            return;
        };
        player.fullscreen = !player.fullscreen;
        player.overlay = player.fullscreen.then(|| video.clone());
        player.caption = caption;
        player.frame_size = {
            if player.fullscreen {
                let screen = window
                    .display(cx)
                    .map_or_else(|| window.viewport_size(), |display| display.bounds().size);
                let scale = window.scale_factor();
                (
                    (f32::from(screen.width) * scale) as u32,
                    (f32::from(screen.height) * scale) as u32,
                )
            } else {
                player.inline_size
            }
        };
        if let Some(playback) = &player.playback {
            playback.set_max_size(player.frame_size);
            if !player.playing {
                playback.seek(player.position_ms);
            }
        }
        cx.notify();
    }

    pub fn is_playing_fullscreen(&self) -> bool {
        self.player.as_ref().is_some_and(Player::is_fullscreen)
    }

    pub fn play_fullscreen(
        &mut self,
        video: &Rc<VideoInfo>,
        spot: Spot,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_player();
        self.toggle_playback(&video.clip(spot), window, cx);
        self.toggle_fullscreen(video, window, cx);
    }

    pub fn close_fullscreen(&mut self, cx: &mut Context<Self>) -> bool {
        match self.player.as_mut() {
            Some(player) if player.fullscreen => {
                player.fullscreen = false;
                player.frame_size = player.inline_size;
                if let Some(playback) = &player.playback {
                    playback.set_max_size(player.inline_size);
                }
                cx.notify();
                true
            }
            _ => false,
        }
    }
}

fn track_fraction((left, width): (f32, f32), x: f32) -> Option<f32> {
    (width > 0.0).then(|| ((x - left) / width).clamp(0.0, 1.0))
}

pub fn duration_label(duration_ms: Option<u64>) -> SharedString {
    duration_ms.map_or_else(SharedString::default, |duration| clock(duration).into())
}

fn time_label(position_ms: u64, duration_ms: Option<u64>) -> SharedString {
    match duration_ms {
        Some(duration) => format!("{} / {}", clock(position_ms), clock(duration)).into(),
        None => clock(position_ms).into(),
    }
}

fn clock(milliseconds: u64) -> String {
    let seconds = milliseconds / MILLIS_PER_SECOND;
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_shows_minutes_and_padded_seconds() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(65_400), "1:05");
        assert_eq!(time_label(3_000, Some(125_000)).as_ref(), "0:03 / 2:05");
    }

    #[test]
    fn track_fraction_clamps_to_the_track() {
        assert_eq!(track_fraction((10.0, 100.0), 60.0), Some(0.5));
        assert_eq!(track_fraction((10.0, 100.0), 500.0), Some(1.0));
        assert_eq!(track_fraction((10.0, 0.0), 20.0), None);
    }
}
