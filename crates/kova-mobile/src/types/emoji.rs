use super::*;

record! {
    out EditReport {
        pack: PackRef,
        added: Vec<String>,
        renamed: Vec<NamePair>,
        failed: Vec<NamePair>,
        error: Option<String>,
    }
}

record! {
    both Emoji {
        key: String,
        shortcode: Option<String>,
        media: Option<MediaRef>,
    }
}

choice! {
    in EmojiCategory {
        Smileys,
        People,
        Nature,
        Food,
        Travel,
        Activities,
        Objects,
        Symbols,
        Flags,
    }
}

choice! {
    in EmojiCommand {
        LoadPacks(value: String),
        LoadImage(value: MediaRef),
        Used(value: Emoji),
        SetFavorite { emoji: Emoji, on: bool },
        SetQuickReactions(value: Vec<Emoji>),
        SetSkinTone(value: u8),
        EnablePack { pack: PackRef, on: bool },
        LoadLibrary(value: Option<String>),
        LoadFile(value: String),
        EditPack { pack: PackRef, edits: Vec<PackEdit> },
        CreatePack { room_id: String, name: String, image: Option<NamedImage> },
        CopyEmoji { from: PackRef, to: PackRef, shortcodes: Vec<String>, keep: bool },
    }
}

choice! {
    out EmojiEvent {
        Settings(value: EmojiSettings),
        Packs { room_id: String, packs: RoomPacks },
        PacksChanged,
        Image { key: String, bytes: Option<Vec<u8>> },
        Library { scope: Option<String>, library: PackLibrary },
        Progress { done: u32, total: u32 },
        Edited(value: EditReport),
    }
}

record! {
    both EmojiPack {
        id: String,
        name: Option<String>,
        avatar: Option<MediaRef>,
        emoji: Vec<Emoji>,
        pack: PackRef,
    }
}

record! {
    out EmojiSettings {
        favorites: Vec<Emoji>,
        recent: Vec<Emoji>,
        quick_reactions: Vec<Emoji>,
        skin_tone: u8,
    }
}

record! {
    both ExistingImage {
        url: String,
        usage: PackUsage,
        body: Option<String>,
        width: Option<u32>,
        height: Option<u32>,
        mimetype: Option<String>,
    }
}

record! {
    out ManagedPack {
        pack: PackRef,
        name: Option<String>,
        room_name: Option<String>,
        avatar: Option<MediaRef>,
        usage: PackUsage,
        entries: Vec<PackEntry>,
        editable: bool,
        enabled_globally: bool,
    }
}

choice! {
    in PackEdit {
        Rename(value: String),
        SetAvatar(value: String),
        SetUsage(value: PackUsage),
        RenameEmoji { from: String, to: String },
        SetBody { shortcode: String, body: String },
        ReplaceImage { shortcode: String, path: String },
        Remove(value: Vec<String>),
        Upload(value: Vec<EmojiUpload>),
        AddExisting { shortcode: String, image: ExistingImage },
        Delete,
    }
}

record! {
    out PackEntry {
        shortcode: String,
        emoji: Emoji,
        image: ExistingImage,
    }
}

record! {
    out PackLibrary {
        packs: Vec<ManagedPack>,
        rooms: Vec<PackRoom>,
        partial: bool,
    }
}

choice! {
    both PackRef {
        Personal,
        Room { room_id: String, state_key: String },
    }
}

record! {
    out PackRoom {
        room_id: String,
        name: String,
    }
}

choice! {
    both PackUsage {
        Emoticon,
        Sticker,
        Both,
    }
}

record! {
    out RoomPacks {
        packs: Vec<EmojiPack>,
        stickers: Vec<StickerPack>,
    }
}

choice! {
    out ShortcodeProblem {
        Empty,
        Invalid,
        Taken,
    }
}

record! {
    both Sticker {
        emoji: Emoji,
        body: String,
        width: Option<u32>,
        height: Option<u32>,
        mimetype: Option<String>,
    }
}

record! {
    out StickerPack {
        id: String,
        name: Option<String>,
        avatar: Option<MediaRef>,
        stickers: Vec<Sticker>,
    }
}
