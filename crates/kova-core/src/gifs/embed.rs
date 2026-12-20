use std::sync::Arc;

use matrix_sdk::{Client, reqwest, ruma::api::client::authenticated_media::get_media_preview};

use crate::one_line;

use super::{
    klipy::{Klipy, slug_from_url},
    media,
};

const MEDIA_EXTENSIONS: [&str; 6] = [".gif", ".webp", ".png", ".jpg", ".jpeg", ".avif"];
const MEDIA_HOSTS: [&str; 6] = [
    "tenor.com",
    "giphy.com",
    "klipy.com",
    "media.tenor.com",
    "media.giphy.com",
    "i.imgur.com",
];
const MAX_TEXT_CHARS: usize = 300;

#[derive(Clone, Debug)]
pub struct Embed {
    pub url: Arc<str>,
    pub site: Option<Arc<str>>,
    pub title: Option<Arc<str>>,
    pub description: Option<Arc<str>>,
    pub image: Option<Arc<[u8]>>,
    pub image_url: Option<Arc<str>>,
    pub width: u32,
    pub height: u32,
    pub media_only: bool,
}

#[derive(Default)]
struct OpenGraph {
    site: Option<String>,
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
    width: u32,
    height: u32,
}

pub(super) async fn resolve(
    client: &Client,
    http: &reqwest::Client,
    klipy: &Klipy,
    url: &str,
) -> Option<Embed> {
    if is_direct_media(url) {
        let image = media::preview(client, http, url, None).await?;
        return Some(media_embed(url, url, image, 0, 0));
    }
    if let Some(slug) = slug_from_url(url)
        && let Ok(gifs) = klipy.items(&[Arc::from(slug)]).await
        && let Some(gif) = gifs.into_iter().next()
    {
        let image = media::preview(client, http, &gif.src, None).await?;
        return Some(media_embed(url, &gif.src, image, gif.width, gif.height));
    }
    if !is_media_host(url) {
        return None;
    }
    let graph = match server_preview(client, url).await {
        Some(graph) => graph,
        None => page_preview(http, url).await?,
    };
    let image = match graph.image.as_deref() {
        Some(image) => media::preview(client, http, image, None).await,
        None => None,
    };
    if graph.title.is_none() && image.is_none() {
        return None;
    }
    let (width, height) = dimensions(image.as_deref(), graph.width, graph.height);
    Some(Embed {
        url: url.into(),
        media_only: is_media_host(url) && image.is_some(),
        site: clean(graph.site).or_else(|| clean(Some(host(url).to_string()))),
        title: clean(graph.title),
        description: clean(graph.description),
        image_url: image.as_ref().and(graph.image.as_deref()).map(Arc::from),
        image: image.map(Arc::from),
        width,
        height,
    })
}

pub fn first_link(text: &str) -> Option<&str> {
    text.split_whitespace()
        .filter(|word| !is_wrapped(word))
        .map(|word| word.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | ',' | '"')))
        .find(|word| word.starts_with("https://") || word.starts_with("http://"))
}

fn is_wrapped(word: &str) -> bool {
    word.find("http").is_some_and(|start| {
        let (before, link) = word.split_at(start);
        before.ends_with('<') && link.contains('>')
    })
}

fn media_embed(url: &str, image_url: &str, image: Vec<u8>, width: u32, height: u32) -> Embed {
    let (width, height) = dimensions(Some(&image), width, height);
    Embed {
        url: url.into(),
        site: None,
        title: None,
        description: None,
        image: Some(image.into()),
        image_url: Some(image_url.into()),
        width,
        height,
        media_only: true,
    }
}

fn clean(text: Option<String>) -> Option<Arc<str>> {
    let text = one_line(&text?);
    (!text.is_empty()).then(|| shorten(&text).into())
}

fn dimensions(image: Option<&[u8]>, width: u32, height: u32) -> (u32, u32) {
    match image.and_then(|bytes| imagesize::blob_size(bytes).ok()) {
        Some(size) => (
            u32::try_from(size.width).unwrap_or(width),
            u32::try_from(size.height).unwrap_or(height),
        ),
        None => (width, height),
    }
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host)
}

fn is_media_host(url: &str) -> bool {
    MEDIA_HOSTS.contains(&host(url))
}

fn is_direct_media(url: &str) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    MEDIA_EXTENSIONS
        .iter()
        .any(|extension| path.ends_with(extension))
}

async fn server_preview(client: &Client, url: &str) -> Option<OpenGraph> {
    let response = client
        .send(get_media_preview::v1::Request::new(url.to_string()))
        .await
        .ok()?;
    let value: serde_json::Value = serde_json::from_str(response.data?.get()).ok()?;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(|value| value.as_str())
            .map(str::to_string)
    };
    let number = |key: &str| {
        value
            .get(key)
            .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()))
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or(0)
    };
    let graph = OpenGraph {
        site: text("og:site_name"),
        title: text("og:title"),
        description: text("og:description"),
        image: text("og:image"),
        width: number("og:image:width"),
        height: number("og:image:height"),
    };
    (graph.title.is_some() || graph.image.is_some()).then_some(graph)
}

async fn page_preview(http: &reqwest::Client, url: &str) -> Option<OpenGraph> {
    let bytes = media::download(http, url).await?;
    let html = String::from_utf8_lossy(&bytes);
    let graph = parse_open_graph(&html);
    (graph.title.is_some() || graph.image.is_some()).then_some(graph)
}

fn parse_open_graph(html: &str) -> OpenGraph {
    let mut graph = OpenGraph::default();
    for tag in html.split("<meta").skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        let key = attribute(tag, "property").or_else(|| attribute(tag, "name"));
        let (Some(key), Some(content)) = (key, attribute(tag, "content")) else {
            continue;
        };
        let content = unescape(&content);
        match key.as_str() {
            "og:site_name" => graph.site = graph.site.or(Some(content)),
            "og:title" => graph.title = graph.title.or(Some(content)),
            "og:description" => graph.description = graph.description.or(Some(content)),
            "og:image" | "og:image:url" | "og:image:secure_url" => {
                graph.image = graph.image.or(Some(content))
            }
            "og:image:width" => graph.width = content.parse().unwrap_or(graph.width),
            "og:image:height" => graph.height = content.parse().unwrap_or(graph.height),
            _ => {}
        }
    }
    if graph.title.is_none() {
        graph.title = page_title(html);
    }
    graph
}

fn page_title(html: &str) -> Option<String> {
    let start = html.find("<title")?;
    let rest = &html[start..];
    let open = rest.find('>')? + 1;
    let close = rest[open..].find("</title>")?;
    let title = unescape(rest[open..open + close].trim());
    (!title.is_empty()).then_some(title)
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{name}={quote}");
        if let Some(start) = tag.find(&needle) {
            let rest = &tag[start + needle.len()..];
            return rest.split(quote).next().map(str::to_string);
        }
    }
    None
}

fn unescape(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn shorten(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT_CHARS) {
        Some((index, _)) => format!("{}...", &text[..index]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_and_classified() {
        assert_eq!(
            first_link("look https://tenor.com/view/cat-gif-1 lol"),
            Some("https://tenor.com/view/cat-gif-1")
        );
        assert_eq!(
            first_link("(https://example.org/a)"),
            Some("https://example.org/a")
        );
        assert_eq!(first_link("no links here"), None);
        assert_eq!(first_link("see <https://example.org/a>, ok"), None);
        assert_eq!(first_link("[a](<https://example.org/a>)"), None);
        assert_eq!(
            first_link("<https://example.org/a> but https://example.org/b"),
            Some("https://example.org/b")
        );
        assert!(is_direct_media("https://media.tenor.com/x/y.gif?c=1"));
        assert!(!is_direct_media("https://tenor.com/view/cat-gif-1"));
        assert!(is_media_host("https://www.tenor.com/view/x"));
        assert!(!is_media_host("https://example.org/a.gif"));
    }

    #[test]
    fn open_graph_tags_are_parsed() {
        let html = r#"<head><meta property="og:title" content="Cat &amp; dog"><meta name='og:image' content='https://media.tenor.com/a.gif'><meta property="og:image:width" content="220"></head>"#;
        let graph = parse_open_graph(html);
        assert_eq!(graph.title.as_deref(), Some("Cat & dog"));
        assert_eq!(
            graph.image.as_deref(),
            Some("https://media.tenor.com/a.gif")
        );
        assert_eq!(graph.width, 220);
        let titled = parse_open_graph("<html><title>Rust &amp; friends</title></html>");
        assert_eq!(titled.title.as_deref(), Some("Rust & friends"));
    }
}
