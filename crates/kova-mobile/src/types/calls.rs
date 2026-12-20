use std::sync::Arc;

use super::*;

record! {
    out AudioApp {
        serial: u32,
        name: String,
    }
}

choice! {
    out CallConnection {
        Connecting,
        Connected,
        Reconnecting,
    }
}

record! {
    out CallElsewhere {
        room_id: String,
        device: String,
    }
}

record! {
    both CallMember {
        user_id: String,
        name: String,
        avatar: Option<MediaRef>,
    }
}

record! {
    out CallParticipant {
        device: String,
        user_id: String,
        name: String,
        avatar: Option<MediaRef>,
        speaking: bool,
        muted: bool,
        deafened: bool,
        camera: bool,
        screen_share: bool,
        encryption: MediaEncryption,
        key_index: Option<u8>,
        own: bool,
        sound: Option<String>,
    }
}

record! {
    out CallState {
        room_id: String,
        connection: CallConnection,
        connected_at: Option<u64>,
        muted: bool,
        deafened: bool,
        moving: bool,
        sounds: bool,
        camera: bool,
        screen_share: Option<ScreenShare>,
        key_index: Option<u8>,
        participants: Vec<CallParticipant>,
        videos: Vec<Arc<VideoFeed>>,
    }
}

choice! {
    in CameraResolution {
        P480,
        P720,
        P1080,
    }
}

record! {
    in PersonVolume {
        muted: bool,
        voice: u32,
        stream: u32,
        soundboard: u32,
    }
}

record! {
    in DeviceChoice {
        microphone: Option<String>,
        speaker: Option<String>,
        camera: Option<String>,
        camera_resolution: CameraResolution,
        input_volume: u32,
        output_volume: u32,
        noise_suppression: bool,
    }
}

record! {
    out IncomingCall {
        room_id: String,
        user_id: String,
        name: String,
        avatar: Option<MediaRef>,
        video: bool,
        silent: bool,
    }
}

record! {
    out MediaDevice {
        id: String,
        name: String,
    }
}

record! {
    out MediaDevices {
        microphones: Vec<MediaDevice>,
        speakers: Vec<MediaDevice>,
        cameras: Vec<MediaDevice>,
    }
}

choice! {
    out MediaEncryption {
        Off,
        Waiting,
        Working,
        Failed,
    }
}

record! {
    out ScreenShare {
        source: String,
        settings: ShareSettings,
    }
}

choice! {
    both ShareAudio {
        Off,
        System,
        App(value: u32),
    }
}

choice! {
    both ShareFrameRate {
        Fps15,
        Fps30,
        Fps60,
    }
}

record! {
    out ShareOptions {
        portal: bool,
        sources: Vec<ShareSource>,
        audio_apps: Vec<AudioApp>,
    }
}

choice! {
    both ShareResolution {
        P720,
        P1080,
        P1440,
        Source,
    }
}

record! {
    both ShareSettings {
        source: Option<ShareSource>,
        resolution: ShareResolution,
        frame_rate: ShareFrameRate,
        audio: ShareAudio,
        hardware_encoding: bool,
    }
}

record! {
    both ShareSource {
        id: u64,
        title: String,
        window: bool,
    }
}
