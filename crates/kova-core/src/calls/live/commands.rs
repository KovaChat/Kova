use crate::{
    Event,
    calls::{CallCommand, screen},
};

use super::Live;

impl Live {
    pub(super) async fn apply(&mut self, command: CallCommand) {
        match command {
            CallCommand::Leave | CallCommand::MovedAway(_) => return,
            CallCommand::PreviewSound(samples) => return self.preview_sound(samples),
            CallCommand::PlaySound(sound) => self.play_sound(&sound).await,
            CallCommand::SetMuted(muted) if self.moving.is_some() => {
                self.choose_sound(muted, false);
                return;
            }
            CallCommand::SetDeafened(deafened) if self.moving.is_some() => {
                self.choose_sound(false, deafened);
                return;
            }
            CallCommand::SetMuted(muted) => {
                self.state.muted = muted || !self.joined.audio.has_input();
                self.apply_microphone();
            }
            CallCommand::SetDeafened(deafened) => {
                self.state.deafened = deafened;
                self.apply_volumes();
                self.apply_microphone();
                self.tell_deafened(Vec::new()).await;
            }
            CallCommand::SetCamera(on) => self.set_camera(on).await,
            CallCommand::SetScreenShare(settings) => self.set_screen_share(settings).await,
            CallCommand::LoadShareOptions => {
                let events = self.events.clone();
                kova_platform::task::spawn_blocking(move || {
                    let _ = events.send(Event::ShareOptions(screen::options()));
                });
                return;
            }
            CallCommand::FollowDevices => {
                let opened = self.joined.audio.follow_choice().await;
                self.follow_camera().await;
                self.audio_changed(opened);
                return;
            }
            CallCommand::FollowVolumes => {
                self.apply_volumes();
                return;
            }
            CallCommand::WatchStream { device, watch } => {
                if watch {
                    self.watched.insert(device.to_string());
                } else {
                    self.watched.remove(&*device);
                }
                self.apply_videos();
                self.apply_volumes();
            }
            CallCommand::ShowVideo(show) => {
                self.show_video = show;
                self.apply_videos();
                if let Some(camera) = &self.camera {
                    camera.preview.feed.set_paused(!show);
                }
                if let Some(sharing) = &self.screen {
                    sharing.preview.feed.set_paused(!show);
                }
                return;
            }
        }
        self.emit();
    }
}
