use std::sync::Arc;

use super::*;

choice! {
    in Collection {
        Favorites,
        Recent,
    }
}

record! {
    out Embed {
        url: String,
        site: Option<String>,
        title: Option<String>,
        description: Option<String>,
        image: Option<Vec<u8>>,
        image_url: Option<String>,
        width: u32,
        height: u32,
        media_only: bool,
        video: Option<Video>,
    }
}

record! {
    both EncryptedGif {
        media: MediaRef,
        synced: bool,
    }
}

record! {
    out Favorite {
        gif: Gif,
        order: u64,
        tags: Vec<u16>,
    }
}

record! {
    both Gif {
        url: String,
        src: String,
        width: u32,
        height: u32,
        klipy_slug: Option<String>,
        unavailable: bool,
        encrypted: Option<EncryptedGif>,
    }
}

choice! {
    in GifCommand {
        LoadLibrary,
        SetFavorite { gifs: Vec<Gif>, favorite: bool },
        CreateTag { name: String, gifs: Vec<Gif> },
        SetTag { tag: String, gifs: Vec<Gif>, enabled: bool },
        RenameTag { tag: String, name: String },
        DeleteTag(value: String),
        FavoriteMedia { media: MediaRef, width: u32, height: u32 },
        SetTagHidden { tag: String, hidden: bool },
        SetTileSize(value: u16),
        SetKlipyKey(value: Option<String>),
        LoadEmbed(value: PreviewLink),
        ClearRecent,
        DeleteAll,
        Send { gif: Gif, query: String, thread_id: Option<String> },
        Klipy { id: u64, query: String, page: u32, per_page: u32 },
        KlipyCategories,
        KlipySuggestions { id: u64, query: String },
        LoadPreview(value: String),
        Import(value: String),
    }
}

choice! {
    out GifEvent {
        Library(value: Arc<GifLibrary>),
        Klipy { id: u64, page: u32, result: KlipyAnswer },
        Categories(value: Vec<KlipyCategory>),
        Suggestions { id: u64, suggestions: Vec<String> },
        Preview { src: String, bytes: Option<Vec<u8>> },
        Embed { link: PreviewLink, embed: Option<Embed> },
        ImportProgress { done: u32, total: u32 },
        Imported(value: ImportAnswer),
    }
}

choice! {
    out ImportFailure {
        Unreachable,
        NotAnImage,
        Upload,
    }
}

record! {
    out ImportReport {
        imported: u32,
        skipped: u32,
        tags: u32,
        uploaded: u32,
        failures: Vec<FailureCount>,
    }
}

record! {
    out KlipyCategory {
        name: String,
        query: String,
    }
}

record! {
    out KlipyPage {
        gifs: Vec<Gif>,
        has_next: bool,
    }
}
