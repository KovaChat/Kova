use std::sync::{Arc, Mutex};

use matrix_sdk::{Client, ruma::OwnedMxcUri};
use rustc_hash::FxHashMap;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Audio, Event, MediaRef, PreviewLink, Video, avatar,
    embeds::{Site, site, web_audio, web_video},
    one_line::line,
};

const MAX_REMEMBERED: usize = 200;
const WEB_SCHEMES: [&str; 2] = ["https://", "http://"];
const BLUESKY_TYPE: &str = "application/vnd.apple.mpegurl";
const BLUESKY_VIDEOS: &str = "https://video.bsky.app/watch/";
const BLUESKY_FILES: &str = "https://bsky.social/xrpc/com.atproto.sync.getBlob";
const AUDIO_TYPES: [&str; 3] = ["audio/mpeg", "audio/mp4", "audio/ogg"];
const VIDEO_TYPES: [&str; 3] = ["video/mp4", "video/webm", "video/quicktime"];

#[derive(Clone, Debug, Default)]
pub struct LinkPreview {
    pub title: Option<Arc<str>>,
    pub author: Option<Arc<str>>,
    pub description: Option<Arc<str>>,
    pub site: Option<Arc<str>>,
    pub image: Option<MediaRef>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub video: Option<Video>,
    pub audio: Option<Audio>,
    pub action: Option<Arc<str>>,
}

impl LinkPreview {
    fn has_content(&self) -> bool {
        self.title.is_some() || self.image.is_some() || self.video.is_some() || self.audio.is_some()
    }
}

type Answers = FxHashMap<Arc<str>, Option<Arc<LinkPreview>>>;

#[derive(Clone, Default)]
pub(crate) struct LinkPreviews(Arc<Mutex<Answers>>);

impl LinkPreviews {
    pub fn load(&self, client: &Client, link: PreviewLink, events: &UnboundedSender<Event>) {
        let url = link.url.clone();
        if !WEB_SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
            return;
        }
        if let Some(answer) = self.lock().get(&url).cloned() {
            send(events, link, answer);
            return;
        }
        let (previews, client, events) = (self.clone(), client.clone(), events.clone());
        kova_platform::task::spawn(async move {
            let site = site(&url);
            let ask = site.as_ref().and_then(|site| site.ask.as_deref());
            let answer = client
                .media()
                .get_media_preview(ask.unwrap_or(&url), None)
                .await;
            let Ok(answer) = answer else {
                send(&events, link, merged(site, None).map(Arc::new));
                return;
            };
            let answer = answer.and_then(|data| serde_json::from_str(data.get()).ok());
            let preview = merged(site, answer.as_ref()).map(Arc::new);
            {
                let mut answers = previews.lock();
                if answers.len() >= MAX_REMEMBERED {
                    answers.clear();
                }
                answers.insert(url, preview.clone());
            }
            send(&events, link, preview);
        });
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Answers> {
        self.0.lock().expect("link preview lock is not poisoned")
    }
}

fn send(events: &UnboundedSender<Event>, link: PreviewLink, preview: Option<Arc<LinkPreview>>) {
    let preview = preview.map(|mut preview| {
        if !link.pictures && preview.image.is_some() {
            let preview = Arc::make_mut(&mut preview);
            let poster = preview
                .video
                .as_mut()
                .and_then(|video| video.poster.as_mut());
            for image in preview.image.iter_mut().chain(poster) {
                image.hidden = true;
            }
        }
        preview
    });
    let _ = events.send(Event::LinkPreview { link, preview });
}

fn merged(site: Option<Site>, answer: Option<&Value>) -> Option<LinkPreview> {
    let Some(site) = site else {
        return parse(answer?);
    };
    let found = answer
        .filter(|answer| !is_about_the_site(answer, site.name))
        .and_then(parse)
        .unwrap_or_default();
    Some(LinkPreview {
        site: Some(site.name.into()),
        title: found.title.or(site.title),
        author: site.author,
        action: found.video.is_none().then_some(site.action),
        ..found
    })
}

fn is_about_the_site(answer: &Value, site: &str) -> bool {
    answer.get("og:url").is_none()
        && answer
            .get("og:title")
            .and_then(Value::as_str)
            .is_none_or(|title| title.contains(site))
}

fn parse(data: &Value) -> Option<LinkPreview> {
    let text = |key: &str| -> Option<Arc<str>> { line(data.get(key)?.as_str()?) };
    let number = |key: &str| {
        let value = data.get(key)?;
        let number = value.as_u64().or_else(|| value.as_str()?.parse().ok())?;
        u32::try_from(number).ok()
    };
    let image = data
        .get("og:image")
        .and_then(Value::as_str)
        .map(OwnedMxcUri::from)
        .filter(|uri| uri.is_valid())
        .and_then(|uri| avatar::media_ref(Some(&uri)));
    let video = video(data);
    let size = |name: &str| {
        let video = number(&format!("og:video:{name}")).filter(|_| video.is_some());
        video.or_else(|| number(&format!("og:image:{name}")).filter(|_| image.is_some()))
    };
    let (width, height) = (size("width"), size("height"));
    let video = video.map(|video| Video {
        poster: image.clone(),
        width,
        height,
        ..video
    });
    let preview = LinkPreview {
        title: text("og:title"),
        author: text("og:article:author"),
        description: text("og:description"),
        site: text("og:site_name"),
        width,
        height,
        image,
        video,
        audio: audio(data),
        action: None,
    };
    preview.has_content().then_some(preview)
}

fn video(data: &Value) -> Option<Video> {
    let kind = data.get("og:video:type")?.as_str()?;
    if kind == BLUESKY_TYPE {
        return bluesky_video(data.get("og:video")?.as_str()?);
    }
    VIDEO_TYPES.contains(&kind).then_some(())?;
    texts(data, &["og:video:secure_url", "og:video:url", "og:video"]).find_map(web_video)
}

fn audio(data: &Value) -> Option<Audio> {
    let kind = data.get("og:audio:type")?.as_str()?;
    AUDIO_TYPES.contains(&kind).then_some(())?;
    texts(data, &["og:audio:secure_url", "og:audio:url", "og:audio"]).find_map(web_audio)
}

fn texts<'a>(data: &'a Value, keys: &'a [&str]) -> impl Iterator<Item = &'a str> {
    keys.iter().filter_map(|key| data.get(key)?.as_str())
}

fn bluesky_video(playlist: &str) -> Option<Video> {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'%' | b'.' | b'-');
    let path = playlist.strip_prefix(BLUESKY_VIDEOS)?;
    let (did, rest) = path.split_once('/')?;
    let (cid, _) = rest.split_once('/')?;
    [did, cid]
        .iter()
        .all(|part| !part.is_empty() && part.bytes().all(allowed))
        .then(|| web_video(&format!("{BLUESKY_FILES}?did={did}&cid={cid}")))
        .flatten()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn previews_need_something_to_show() {
        let preview = parse(&json!({
            "og:title": " Matrix ",
            "og:image": "mxc://x.org/abc",
            "og:image:width": "48",
            "og:image:height": 32
        }))
        .unwrap();
        assert_eq!(preview.title.as_deref(), Some("Matrix"));
        assert_eq!((preview.width, preview.height), (Some(48), Some(32)));
        assert!(preview.image.is_some());
        assert!(parse(&json!({ "og:site_name": "x", "og:title": " " })).is_none());
    }

    #[test]
    fn videos_of_a_page_play_only_from_public_addresses() {
        let video = |kind: &str, url: &str| {
            let page = json!({ "og:title": "x", "og:video:type": kind, "og:video": url });
            parse(&page).unwrap().video.map(|video| video.media.key)
        };
        let url = "https://cdn.example.org/a.mp4";
        assert_eq!(video("video/mp4", url).as_deref(), Some(url));
        assert_eq!(video("text/html", url), None);
        assert_eq!(video("video/mp4", "https://192.168.1.1/a.mp4"), None);
        assert_eq!(video("video/mp4", "file:///etc/passwd"), None);
    }

    #[test]
    fn a_bluesky_playlist_leads_to_the_uploaded_file() {
        let key = |url: &str| bluesky_video(url).map(|video| video.media.key.to_string());
        assert_eq!(
            key("https://video.bsky.app/watch/did%3Aplc%3Aabc/bafk1/playlist.m3u8").as_deref(),
            Some("https://bsky.social/xrpc/com.atproto.sync.getBlob?did=did%3Aplc%3Aabc&cid=bafk1")
        );
        assert_eq!(key("https://video.bsky.app/watch/a&x=1/b/playlist"), None);
        assert_eq!(key("https://evil.example/watch/a/b/c"), None);
    }

    #[test]
    fn known_sites_ignore_generic_answers() {
        let link = "https://www.reddit.com/r/aww/comments/90bu6w/a_cat/";
        let generic = json!({ "og:title": "Reddit", "og:image": "mxc://x.org/logo" });
        let preview = merged(site(link), Some(&generic)).unwrap();
        assert_eq!(preview.title.as_deref(), Some("A cat"));
        assert_eq!(preview.action.as_deref(), Some("Open on Reddit"));
        assert!(preview.image.is_none());

        let real = json!({ "og:title": "My cat", "og:url": link, "og:site_name": "spoofed" });
        let preview = merged(site(link), Some(&real)).unwrap();
        assert_eq!(preview.title.as_deref(), Some("My cat"));
        assert_eq!(preview.site.as_deref(), Some("Reddit"));
        assert!(merged(site("https://example.org"), None).is_none());
    }
}
