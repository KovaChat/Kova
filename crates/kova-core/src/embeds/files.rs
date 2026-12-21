use std::sync::Arc;

use crate::{Audio, MediaRef, Video, one_line::line, web};

const VIDEO_EXTENSIONS: [&str; 4] = [".mp4", ".webm", ".mov", ".m4v"];
const UNNAMED_VIDEO: &str = "video.mp4";
const PREVIEW: &str = "Preview";

pub(crate) fn web_video(url: &str) -> Option<Video> {
    web::public_url(url)?;
    Some(Video {
        media: MediaRef::from_web(url),
        poster: None,
        name: file_name(url)
            .filter(|_| is_video(url))
            .unwrap_or_else(|| UNNAMED_VIDEO.into()),
        width: None,
        height: None,
        size: None,
        duration_ms: None,
        blurhash: None,
        caption: None,
    })
}

pub(crate) fn web_audio(url: &str) -> Option<Audio> {
    web::public_url(url)?;
    Some(Audio {
        media: MediaRef::from_web(url),
        name: PREVIEW.into(),
        size: None,
        duration_ms: None,
        voice: false,
        waveform: None,
        caption: None,
    })
}

pub(crate) fn is_video(url: &str) -> bool {
    has_extension(url, &VIDEO_EXTENSIONS)
}

pub(crate) fn has_extension(url: &str, extensions: &[&str]) -> bool {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    extensions.iter().any(|extension| path.ends_with(extension))
}

pub(crate) fn file_name(url: &str) -> Option<Arc<str>> {
    let path = url.split(['?', '#']).next()?;
    let name = path.rsplit('/').next().filter(|name| name.contains('.'))?;
    line(&name.replace("%20", " "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_named_after_the_end_of_their_address() {
        let name = |url| web_video(url).map(|video| video.name.to_string());
        assert_eq!(
            name("https://example.org/a%20cat.mp4?x=/b").as_deref(),
            Some("a cat.mp4")
        );
        assert_eq!(
            name("https://example.org/xrpc/org.example.get?id=1").as_deref(),
            Some(UNNAMED_VIDEO)
        );
        assert!(name("https://127.0.0.1/a.mp4").is_none());
        assert!(is_video("https://example.org/A.MP4?x#t=1"));
        assert!(!is_video("https://example.org/a?b=.mp4"));
    }
}
