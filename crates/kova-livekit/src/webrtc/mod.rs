pub mod data_channel;
pub mod peer_connection;
pub mod peer_connection_factory;
pub mod session_description;

pub use crate::RoomError as RtcError;

pub mod audio_track {
    #[derive(Clone, Debug)]
    pub struct RtcAudioTrack(pub(crate) crate::object::Object);
}

pub mod video_track {
    #[derive(Clone, Debug)]
    pub struct RtcVideoTrack(pub(crate) crate::object::Object);
}

pub mod media_stream_track {
    use super::{audio_track::RtcAudioTrack, video_track::RtcVideoTrack};

    #[derive(Clone, Debug)]
    pub enum MediaStreamTrack {
        Audio(RtcAudioTrack),
        Video(RtcVideoTrack),
    }
}

pub mod media_stream {
    #[derive(Clone, Debug)]
    pub struct MediaStream(pub(crate) String);

    impl MediaStream {
        pub fn id(&self) -> String {
            self.0.clone()
        }
    }
}

pub mod rtp_sender {
    #[derive(Clone, Debug)]
    pub struct RtpSender(pub(crate) crate::object::Object);
}

pub mod ice_candidate {
    use super::RtcError;

    #[derive(Clone, Debug)]
    pub struct IceCandidate {
        pub(crate) mid: String,
        pub(crate) line: i32,
        pub(crate) candidate: String,
    }

    impl IceCandidate {
        pub fn parse(mid: &str, line: i32, candidate: &str) -> Result<Self, RtcError> {
            Ok(Self {
                mid: mid.to_owned(),
                line,
                candidate: candidate.to_owned(),
            })
        }

        pub fn candidate(&self) -> String {
            self.candidate.clone()
        }

        pub fn sdp_mid(&self) -> String {
            self.mid.clone()
        }

        pub fn sdp_mline_index(&self) -> i32 {
            self.line
        }
    }
}

pub mod native {
    pub mod frame_cryptor {
        use serde::Deserialize;

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub enum EncryptionState {
            New,
            Ok,
            EncryptionFailed,
            DecryptionFailed,
            MissingKey,
            KeyRatcheted,
            InternalError,
        }
    }
}

pub mod audio_source {
    use native::NativeAudioSource;

    #[derive(Clone, Debug)]
    pub enum RtcAudioSource {
        Native(NativeAudioSource),
    }

    pub mod native {
        use crate::{RoomError, js, object::Object};

        #[derive(Clone, Debug)]
        pub struct NativeAudioSource(pub(crate) Object);

        impl NativeAudioSource {
            pub fn new() -> Self {
                Self(Object::new(js::create_audio_source()))
            }

            /// Takes the sound that came with the shared screen. Says whether there was any.
            pub async fn open_screen_sound(&self) -> Result<bool, RoomError> {
                Ok(js::open_screen_sound(self.0.id()).await?.is_truthy())
            }

            pub fn stop(&self) {
                js::stop_source(self.0.id());
            }
        }

        impl Default for NativeAudioSource {
            fn default() -> Self {
                Self::new()
            }
        }
    }
}

pub mod video_source {
    use native::NativeVideoSource;

    #[derive(Clone, Debug)]
    pub enum RtcVideoSource {
        Native(NativeVideoSource),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct VideoResolution {
        pub width: u32,
        pub height: u32,
    }

    pub mod native {
        use super::VideoResolution;
        use crate::{RoomError, js, object::Object};

        #[derive(Clone, Debug)]
        pub struct NativeVideoSource(pub(crate) Object);

        impl NativeVideoSource {
            pub fn new(_: VideoResolution, _: bool) -> Self {
                Self(Object::new(js::create_video_source()))
            }

            pub async fn open_camera(
                &self,
                device: Option<&str>,
                (width, height): (u32, u32),
            ) -> Result<(), RoomError> {
                js::open_camera(self.0.id(), device.map(str::to_owned), width, height).await?;
                Ok(())
            }

            /// The browser asks what to share. A height of zero keeps the size of the screen.
            pub async fn open_screen(
                &self,
                height: u32,
                frame_rate: u32,
                sound: bool,
                whole_system: bool,
            ) -> Result<(), RoomError> {
                js::open_screen(self.0.id(), height, frame_rate, sound, whole_system).await?;
                Ok(())
            }

            pub async fn resize_screen(
                &self,
                height: u32,
                frame_rate: u32,
            ) -> Result<(), RoomError> {
                js::resize_screen(self.0.id(), height, frame_rate).await?;
                Ok(())
            }

            pub async fn ended(&self) {
                let _ = js::source_ended(self.0.id()).await;
            }

            /// Says whether a publication waited for it, and so fails with the reason.
            pub fn fail(&self, reason: &str) -> bool {
                js::fail_source(self.0.id(), reason)
            }

            pub fn stop(&self) {
                js::stop_source(self.0.id());
            }
        }
    }
}

pub mod video_stream {
    pub mod native {
        use crate::{js, object::Object, sound::size, webrtc::video_track::RtcVideoTrack};

        #[derive(Debug)]
        pub struct NativeVideoStream(Object);

        impl NativeVideoStream {
            pub fn new(track: RtcVideoTrack) -> Self {
                Self(Object::new(js::create_frames(track.0.id())))
            }

            /// Waits for a new picture and returns its size, or nothing after the last one.
            pub async fn next(&mut self) -> Option<(u32, u32)> {
                size(&js::next_frame(self.0.id()).await.ok()?)
            }

            /// Draws the newest picture in the given size, as RGBA.
            pub fn draw(&self, width: u32, height: u32, pixels: &mut [u8]) {
                js::draw_frame(self.0.id(), width, height, pixels);
            }
        }
    }
}

pub mod prelude {
    pub use super::video_source::{RtcVideoSource, VideoResolution};
}
