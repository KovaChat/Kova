use std::sync::{Arc, Mutex};

use matrix_sdk::{Client, ruma::OwnedMxcUri};
use rustc_hash::FxHashMap;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::one_line::line;
use crate::{Event, MediaRef, PreviewLink, avatar};

const MAX_REMEMBERED: usize = 200;
const WEB_SCHEMES: [&str; 2] = ["https://", "http://"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkPreview {
    pub title: Option<Arc<str>>,
    pub description: Option<Arc<str>>,
    pub site: Option<Arc<str>>,
    pub image: Option<MediaRef>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

type Known = FxHashMap<Arc<str>, Option<Arc<LinkPreview>>>;

#[derive(Clone, Default)]
pub(crate) struct LinkPreviews(Arc<Mutex<Known>>);

impl LinkPreviews {
    pub fn load(&self, client: &Client, link: PreviewLink, events: &UnboundedSender<Event>) {
        let url = link.url.clone();
        if !WEB_SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
            return;
        }
        if let Some(known) = self.lock().get(&url).cloned() {
            send(events, link, known);
            return;
        }
        let (previews, client, events) = (self.clone(), client.clone(), events.clone());
        tokio::spawn(async move {
            let Ok(data) = client.media().get_media_preview(&url, None).await else {
                send(&events, link, None);
                return;
            };
            let preview = data
                .and_then(|data| serde_json::from_str(data.get()).ok())
                .and_then(|data| parse(&data))
                .map(Arc::new);
            {
                let mut known = previews.lock();
                if known.len() >= MAX_REMEMBERED {
                    known.clear();
                }
                known.insert(url, preview.clone());
            }
            send(&events, link, preview);
        });
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Known> {
        self.0.lock().expect("link preview lock is not poisoned")
    }
}

fn send(events: &UnboundedSender<Event>, link: PreviewLink, preview: Option<Arc<LinkPreview>>) {
    let preview = preview.map(|mut preview| {
        if !link.pictures && preview.image.is_some() {
            let preview = Arc::make_mut(&mut preview);
            preview
                .image
                .iter_mut()
                .for_each(|image| image.hidden = true);
        }
        preview
    });
    let _ = events.send(Event::LinkPreview { link, preview });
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
    let preview = LinkPreview {
        title: text("og:title"),
        description: text("og:description"),
        site: text("og:site_name"),
        width: number("og:image:width").filter(|_| image.is_some()),
        height: number("og:image:height").filter(|_| image.is_some()),
        image,
    };
    (preview.title.is_some() || preview.description.is_some() || preview.image.is_some())
        .then_some(preview)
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
        assert_eq!(
            parse(&json!({ "og:site_name": "x", "og:title": " " })),
            None
        );
    }
}
