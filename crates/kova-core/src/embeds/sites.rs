use std::sync::Arc;

use matrix_sdk::reqwest::Url;

const MAX_NAME: usize = 64;
const PREFIXES: [&str; 3] = ["www.", "m.", "mobile."];
const X_ITSELF: &str = "i";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub name: &'static str,
    pub action: Arc<str>,
    pub author: Option<Arc<str>>,
    pub title: Option<Arc<str>>,
    pub ask: Option<String>,
}

impl Site {
    fn new(name: &'static str, verb: &str) -> Self {
        Self {
            name,
            action: format!("{verb} on {name}").into(),
            author: None,
            title: None,
            ask: None,
        }
    }

    fn by(self, author: String) -> Self {
        Self {
            author: Some(author.into()),
            ..self
        }
    }
}

pub(crate) fn site(url: &str) -> Option<Site> {
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "https" | "http") {
        return None;
    }
    let host = url.host_str()?;
    let host = PREFIXES
        .iter()
        .find_map(|prefix| host.strip_prefix(prefix))
        .unwrap_or(host);
    let path: Vec<&str> = url
        .path_segments()?
        .filter(|part| !part.is_empty())
        .collect();
    Some(match host {
        "youtube.com" | "youtu.be" => Site::new("YouTube", "Watch"),
        "music.youtube.com" => Site::new("YouTube Music", "Listen"),
        "tiktok.com" | "vm.tiktok.com" | "vt.tiktok.com" => tiktok(&path),
        "instagram.com" => Site::new("Instagram", "Open"),
        "x.com" | "twitter.com" => x(&path),
        "reddit.com" | "old.reddit.com" | "new.reddit.com" | "redd.it" => reddit(&path),
        "twitch.tv" | "clips.twitch.tv" => Site::new("Twitch", "Watch"),
        "vimeo.com" => Site::new("Vimeo", "Watch"),
        "open.spotify.com" => Site::new("Spotify", "Listen"),
        "soundcloud.com" | "on.soundcloud.com" => Site::new("SoundCloud", "Listen"),
        "bsky.app" => Site::new("Bluesky", "Open"),
        _ => return None,
    })
}

fn name(text: &str) -> Option<&str> {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
    (!text.is_empty() && text.len() <= MAX_NAME && text.bytes().all(allowed)).then_some(text)
}

fn tiktok(path: &[&str]) -> Site {
    let site = Site::new("TikTok", "Watch");
    let user = path.first().and_then(|user| name(user.strip_prefix('@')?));
    match user {
        Some(user) => site.by(format!("@{user}")),
        None => site,
    }
}

fn x(path: &[&str]) -> Site {
    let site = Site::new("X", "Open");
    let [user, "status", id, ..] = path else {
        return site;
    };
    let (Some(user), Some(id)) = (name(user), name(id)) else {
        return site;
    };
    let ask = Some(format!("https://x.com/{user}/status/{id}"));
    let site = Site { ask, ..site };
    if user == X_ITSELF {
        site
    } else {
        site.by(format!("@{user}"))
    }
}

fn reddit(path: &[&str]) -> Site {
    let site = Site::new("Reddit", "Open");
    let (kind, place, rest) = match path {
        ["r", place, rest @ ..] => ("r", place, rest),
        ["u" | "user", place, rest @ ..] => ("u", place, rest),
        _ => return site,
    };
    let Some(place) = name(place) else {
        return site;
    };
    let title = match rest {
        ["comments", _, slug, ..] => title(slug).map(Arc::from),
        _ => None,
    };
    Site { title, ..site }.by(format!("{kind}/{place}"))
}

fn title(slug: &str) -> Option<String> {
    if slug.contains('%') {
        return None;
    }
    let words = slug.replace('_', " ");
    let mut letters = words.trim().chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_name_their_site_and_what_the_button_does() {
        let action = |url| site(url).map(|site| site.action.to_string());
        for (url, wanted) in [
            ("https://www.youtube.com/watch?v=a&t=90", "Watch on YouTube"),
            ("https://youtu.be/a", "Watch on YouTube"),
            ("https://m.youtube.com/shorts/a", "Watch on YouTube"),
            ("https://vm.tiktok.com/a", "Watch on TikTok"),
            ("https://www.instagram.com/reel/a", "Open on Instagram"),
            ("https://mobile.twitter.com/a/status/1", "Open on X"),
            ("https://redd.it/a", "Open on Reddit"),
            ("https://clips.twitch.tv/a", "Watch on Twitch"),
            ("https://vimeo.com/1", "Watch on Vimeo"),
            ("https://open.spotify.com/track/a", "Listen on Spotify"),
            ("https://soundcloud.com/a/b", "Listen on SoundCloud"),
        ] {
            assert_eq!(action(url).as_deref(), Some(wanted), "{url}");
        }
        for url in [
            "https://youtube.com.evil.example/watch?v=a",
            "https://youtube.com@evil.example/watch?v=a",
            "https://evilyoutube.com/watch?v=a",
            "javascript:https://youtube.com/",
            "https://example.org/",
        ] {
            assert_eq!(action(url), None, "{url}");
        }
    }

    #[test]
    fn a_link_alone_tells_what_the_site_hides_from_homeservers() {
        let post = site("https://www.reddit.com/r/aww/comments/90bu6w/heat_index_was/").unwrap();
        assert_eq!(post.author.as_deref(), Some("r/aww"));
        assert_eq!(post.title.as_deref(), Some("Heat index was"));
        let clip = site("https://www.tiktok.com/@scout2015/video/6718335390845095173").unwrap();
        assert_eq!(clip.author.as_deref(), Some("@scout2015"));
        let tweet = site("https://twitter.com/jack/status/20?s=20").unwrap();
        assert_eq!(tweet.ask.as_deref(), Some("https://x.com/jack/status/20"));
        assert_eq!(tweet.author.as_deref(), Some("@jack"));
        let odd = site("https://twitter.com/a%0Ab/status/20").unwrap();
        assert_eq!((odd.ask, odd.author), (None, None));
    }
}
