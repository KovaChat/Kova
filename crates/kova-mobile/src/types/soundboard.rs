use super::*;

record! {
    both Sound {
        shortcode: String,
        name: String,
        url: String,
        emoji: Option<String>,
    }
}

record! {
    out SoundPack {
        room_id: String,
        state_key: String,
        name: String,
        sounds: Vec<Sound>,
        can_edit: bool,
        everywhere: bool,
    }
}

record! {
    out Soundboard {
        room_id: String,
        packs: Vec<SoundPack>,
        can_add: bool,
    }
}

record! {
    in SoundPlace {
        room_id: String,
        pack_room_id: String,
        state_key: String,
    }
}

record! {
    out SoundDraft {
        name: String,
        duration_ms: u64,
        peaks: Vec<f32>,
    }
}

choice! {
    out SoundEvent {
        Board(value: Soundboard),
        Opened(value: Option<SoundDraft>),
        Previewing(value: bool),
        Saved(value: bool),
    }
}

choice! {
    in SoundCommand {
        Load(value: String),
        Open(value: UploadSource),
        Close,
        Preview { start_ms: u64, end_ms: u64 },
        PreviewSound(value: Sound),
        StopPreview,
        Save { place: SoundPlace, name: String, emoji: Option<String>, start_ms: u64, end_ms: u64 },
        Edit { place: SoundPlace, shortcode: String, name: String, emoji: Option<String> },
        Remove { place: SoundPlace, shortcode: String },
        SetEverywhere { place: SoundPlace, on: bool },
    }
}
