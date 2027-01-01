use std::{collections::HashMap, fmt, sync::Arc};

use kova_platform::task::JoinSet;
use matrix_sdk::{Client, reqwest};
use serde::Deserialize;
use tokio::sync::mpsc::UnboundedSender;

use crate::Event;

use super::{
    Gif, GifError, GifEvent,
    klipy::{Klipy, slug_from_url},
    library::GifLibrary,
    media::{is_discord_attachment, is_mxc, preview_url, rehost, stable_link},
};

const CONCURRENT_DOWNLOADS: usize = 4;
const VIDEO_EXTENSIONS: [&str; 2] = [".mp4", ".webm"];

#[derive(Debug, Deserialize)]
pub(super) struct Export {
    #[serde(default)]
    favorites: Vec<ExportGif>,
    #[serde(default)]
    tags: ExportTags,
    #[serde(default)]
    recent: Vec<ExportGif>,
}

#[derive(Debug, Deserialize)]
struct ExportGif {
    url: String,
    #[serde(default)]
    src: String,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    order: Option<f64>,
    #[serde(default, rename = "gifSrc")]
    gif_src: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ExportTags {
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    gifs: HashMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFailure {
    Unreachable,
    NotAnImage,
    Upload,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub tags: usize,
    pub uploaded: usize,
    pub failures: Vec<(ImportFailure, usize)>,
}

#[derive(Debug)]
pub(super) struct Resolved {
    pub url: Arc<str>,
    pub src: Result<Arc<str>, ImportFailure>,
    pub size: Option<(u32, u32)>,
}

impl fmt::Display for ImportFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unreachable => "link expired or unreachable",
            Self::NotAnImage => "not an image",
            Self::Upload => "upload to your homeserver failed",
        })
    }
}

impl ImportReport {
    pub fn failed(&self) -> usize {
        self.failures.iter().map(|(_, count)| count).sum()
    }

    fn fail(&mut self, failure: ImportFailure) {
        match self
            .failures
            .iter_mut()
            .find(|(known, _)| *known == failure)
        {
            Some((_, count)) => *count += 1,
            None => self.failures.push((failure, 1)),
        }
    }
}

impl ExportGif {
    fn gif(&self) -> Option<Gif> {
        let link = self.url.trim();
        if link.is_empty() {
            return None;
        }
        let url = stable_link(link);
        let src = [self.gif_src.as_deref(), Some(self.src.as_str())]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|src| !src.is_empty())
            .unwrap_or(link);
        Some(Gif {
            url: url.into(),
            src: preview_url(src).into(),
            width: self.width.max(0.0) as u32,
            height: self.height.max(0.0) as u32,
            klipy_slug: slug_from_url(url).map(Into::into),
            unavailable: false,
            encrypted: None,
        })
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Export, GifError> {
    serde_json::from_slice(bytes).map_err(|error| {
        crate::report_error("import GIFs", &error);
        GifError::Import(error.to_string())
    })
}

pub(super) fn merge(library: &mut GifLibrary, export: Export) -> ImportReport {
    let mut report = ImportReport::default();
    for favorite in &export.favorites {
        let Some(gif) = favorite.gif() else {
            continue;
        };
        if library.favorite(&gif.url).is_some() {
            report.skipped += 1;
            refresh(library, &gif);
        } else {
            library.insert_favorite(gif, favorite.order.map(|order| order.max(0.0) as u64));
            report.imported += 1;
        }
    }
    let tags_before = library.tags.len();
    for name in &export.tags.tags {
        library.create_tag(name);
    }
    for (url, names) in &export.tags.gifs {
        let Some(favorite) = library.favorite(stable_link(url.trim())) else {
            continue;
        };
        let gif = [favorite.gif.clone()];
        for name in names {
            if let Some(tag) = library.create_tag(name) {
                library.set_tag(tag, &gif, true);
            }
        }
    }
    report.tags = library.tags.len() - tags_before;
    for recent in &export.recent {
        let Some(gif) = recent.gif() else {
            continue;
        };
        refresh(library, &gif);
        if library.append_recent(gif) {
            report.imported += 1;
        } else {
            report.skipped += 1;
        }
    }
    report
}

pub(super) fn pending(library: &GifLibrary) -> Vec<Gif> {
    let mut seen = rustc_hash::FxHashSet::default();
    library
        .favorites()
        .iter()
        .map(|favorite| &favorite.gif)
        .chain(&library.recent)
        .filter(|gif| !gif.unavailable && !is_mxc(&gif.src))
        .filter(|gif| needs_rehost(gif) || needs_klipy(gif))
        .filter(|gif| seen.insert(gif.url.clone()))
        .cloned()
        .collect()
}

pub(super) async fn resolve(
    client: Client,
    http: reqwest::Client,
    klipy: Klipy,
    pending: Vec<Gif>,
    events: UnboundedSender<Event>,
) -> Vec<Resolved> {
    let (rehosts, klipys): (Vec<Gif>, Vec<Gif>) = pending.into_iter().partition(needs_rehost);
    let mut resolved = resolve_klipy(&klipy, klipys).await;
    let total = rehosts.len();
    let mut queue = rehosts.into_iter();
    let mut tasks = JoinSet::new();
    let mut done = 0;
    loop {
        while tasks.len() < CONCURRENT_DOWNLOADS
            && let Some(gif) = queue.next()
        {
            let (client, http) = (client.clone(), http.clone());
            tasks.spawn(async move {
                let src = rehost(&client, &http, &gif).await;
                Resolved {
                    url: gif.url,
                    src: src.map(|uri| uri.as_str().into()),
                    size: None,
                }
            });
        }
        let Some(result) = tasks.join_next().await else {
            break;
        };
        done += 1;
        let _ = events.send(Event::Gifs(GifEvent::ImportProgress { done, total }));
        if let Ok(result) = result {
            resolved.push(result);
        }
    }
    resolved
}

pub(super) fn apply(library: &mut GifLibrary, resolved: Vec<Resolved>, report: &mut ImportReport) {
    for item in resolved {
        match (&item.src, item.size) {
            (Ok(_), None) => report.uploaded += 1,
            (Err(failure), _) => report.fail(*failure),
            _ => {}
        }
        library.update_gif(&item.url, |gif| match &item.src {
            Ok(src) => {
                gif.src = src.clone();
                if let Some((width, height)) = item.size {
                    gif.width = width;
                    gif.height = height;
                }
            }
            Err(_) => gif.unavailable = true,
        });
    }
}

fn refresh(library: &mut GifLibrary, fresh: &Gif) {
    if !needs_rehost(fresh) {
        return;
    }
    library.update_gif(&fresh.url, |gif| {
        if !is_mxc(&gif.src) {
            gif.src = fresh.src.clone();
            gif.unavailable = false;
        }
    });
}

async fn resolve_klipy(klipy: &Klipy, gifs: Vec<Gif>) -> Vec<Resolved> {
    let slugs: Vec<Arc<str>> = gifs
        .iter()
        .filter_map(|gif| gif.klipy_slug.clone())
        .collect();
    if slugs.is_empty() || !klipy.has_key() {
        return Vec::new();
    }
    let Ok(found) = klipy.items(&slugs).await else {
        return Vec::new();
    };
    found
        .into_iter()
        .filter_map(|item| {
            let original = gifs.iter().find(|gif| gif.klipy_slug == item.klipy_slug)?;
            Some(Resolved {
                url: original.url.clone(),
                src: Ok(item.src),
                size: Some((item.width, item.height)),
            })
        })
        .collect()
}

fn needs_rehost(gif: &Gif) -> bool {
    is_discord_attachment(&gif.url) || is_discord_attachment(&gif.src)
}

fn needs_klipy(gif: &Gif) -> bool {
    let path = gif
        .src
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    gif.klipy_slug.is_some()
        && VIDEO_EXTENSIONS
            .iter()
            .any(|extension| path.ends_with(extension))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gifs::library::gif;

    const EXPORT: &str = r#"{
        "version": 1,
        "favorites": [
            {"url": "https://tenor.com/view/a", "src": "https://media.tenor.com/aaaaaaaaaaaAAAPo/a.mp4", "width": 498, "height": 280, "order": 2, "format": 2},
            {"url": "https://cdn.discordapp.com/attachments/1/2/b.gif", "src": "https://media.discordapp.net/attachments/1/2/b.gif", "width": 300, "height": 300, "order": 1, "format": 1},
            {"url": "https://klipy.com/gifs/dance-1", "src": "https://static.klipy.com/x.mp4", "width": 220, "height": 124, "order": 3, "format": 2}
        ],
        "tags": {"tags": ["Cats", "dogs"], "gifs": {"https://tenor.com/view/a": ["cats", "New"], "https://unknown": ["dogs"]}},
        "recent": [{"url": "https://tenor.com/view/c", "src": "https://media.tenor.com/c.mp4", "width": 10, "height": 10, "id": "9", "gifSrc": "https://media.tenor.com/c.gif"}]
    }"#;

    #[test]
    fn imports_merge_tags_case_insensitively_and_skip_known_gifs() {
        let mut library = GifLibrary::default();
        library.create_tag("cats");
        library.set_favorite(&gif("https://tenor.com/view/a"), true);
        let report = merge(
            &mut library,
            parse(EXPORT.as_bytes()).expect("export parses"),
        );
        assert_eq!(report.imported, 3);
        assert_eq!(report.skipped, 1);
        assert_eq!(report.tags, 2);
        assert_eq!(
            library.tags,
            [Arc::from("cats"), Arc::from("dogs"), Arc::from("New")]
        );
        assert_eq!(library.tags_of("https://tenor.com/view/a"), [0, 2]);
        assert_eq!(&*library.recent[0].src, "https://media.tenor.com/c.gif");
        let klipy = library
            .favorite("https://klipy.com/gifs/dance-1")
            .expect("klipy gif imported");
        assert_eq!(klipy.gif.klipy_slug.as_deref(), Some("dance-1"));
    }

    #[test]
    fn discord_attachments_and_klipy_videos_are_pending_and_failures_stay_marked() {
        let mut library = GifLibrary::default();
        merge(
            &mut library,
            parse(EXPORT.as_bytes()).expect("export parses"),
        );
        assert_eq!(
            &*library
                .favorite("https://tenor.com/view/a")
                .expect("tenor gif kept")
                .gif
                .src,
            "https://media.tenor.com/aaaaaaaaaaaAAAAM/a.gif"
        );
        let urls: Vec<Arc<str>> = pending(&library).into_iter().map(|gif| gif.url).collect();
        assert_eq!(
            urls,
            [
                Arc::from("https://cdn.discordapp.com/attachments/1/2/b.gif"),
                Arc::from("https://klipy.com/gifs/dance-1")
            ]
        );
        let mut report = ImportReport::default();
        let failed = Resolved {
            url: "https://cdn.discordapp.com/attachments/1/2/b.gif".into(),
            src: Err(ImportFailure::Unreachable),
            size: None,
        };
        apply(&mut library, vec![failed], &mut report);
        assert_eq!(report.failed(), 1);
        assert_eq!(report.failures, [(ImportFailure::Unreachable, 1)]);
        assert!(
            library
                .favorite("https://cdn.discordapp.com/attachments/1/2/b.gif")
                .expect("kept")
                .gif
                .unavailable
        );
        assert_eq!(pending(&library).len(), 1);
    }

    fn discord_export(query: &str) -> Export {
        let link = format!("https://cdn.discordapp.com/attachments/1/2/b.gif?ex={query}");
        let json = serde_json::json!({
            "favorites": [
                {"url": link, "src": format!("https://media.discordapp.net/attachments/1/2/b.gif?ex={query}"), "width": 1, "height": 1, "order": 1},
                {"url": format!("https://cdn.discordapp.com/attachments/1/3/c.gif?ex={query}"), "width": 1, "height": 1, "order": 2}
            ],
            "tags": {"tags": ["cats"], "gifs": {"https://cdn.discordapp.com/attachments/1/2/b.gif?ex=old": ["cats"]}}
        });
        parse(json.to_string().as_bytes()).expect("export parses")
    }

    #[test]
    fn importing_refreshed_links_again_skips_uploaded_gifs_and_retries_failed_ones() {
        let mut library = GifLibrary::default();
        let first = merge(&mut library, discord_export("1"));
        assert_eq!((first.imported, first.skipped), (2, 0));
        assert_eq!(
            library.tags_of("https://cdn.discordapp.com/attachments/1/2/b.gif"),
            [0]
        );
        let mut report = ImportReport::default();
        apply(
            &mut library,
            vec![
                Resolved {
                    url: "https://cdn.discordapp.com/attachments/1/2/b.gif".into(),
                    src: Ok("mxc://localhost/b".into()),
                    size: None,
                },
                Resolved {
                    url: "https://cdn.discordapp.com/attachments/1/3/c.gif".into(),
                    src: Err(ImportFailure::NotAnImage),
                    size: None,
                },
            ],
            &mut report,
        );
        assert_eq!(report.uploaded, 1);
        assert!(pending(&library).is_empty());
        let second = merge(&mut library, discord_export("2"));
        assert_eq!((second.imported, second.skipped), (0, 2));
        assert_eq!(library.favorites().len(), 2);
        let retry: Vec<Arc<str>> = pending(&library).into_iter().map(|gif| gif.src).collect();
        assert_eq!(
            retry,
            [Arc::from(
                "https://cdn.discordapp.com/attachments/1/3/c.gif?ex=2"
            )]
        );
        assert_eq!(
            &*library
                .favorite("https://cdn.discordapp.com/attachments/1/2/b.gif")
                .expect("kept")
                .gif
                .src,
            "mxc://localhost/b"
        );
    }
}
