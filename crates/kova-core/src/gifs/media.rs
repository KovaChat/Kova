use std::{borrow::Cow, time::Duration};

use matrix_sdk::{
    Client,
    attachment::{AttachmentConfig, AttachmentInfo, BaseImageInfo},
    reqwest,
    room::reply::{EnforceThread, Reply},
    ruma::{
        EventId, OwnedMxcUri, RoomId,
        events::room::{
            MediaSource,
            message::{
                AddMentions, MessageType, ReplyWithinThread, RoomMessageEventContent,
                RoomMessageEventContentWithoutRelation,
            },
        },
    },
};

use crate::{Error, MediaRef, media, personal_data};

use super::{Gif, ImportFailure, disk, uploads::Uploads};

pub(super) const MXC_SCHEME: &str = "mxc://";
const MAX_DOWNLOAD_BYTES: usize = 16 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30);
const TENOR_MEDIA_HOST: &str = "media.tenor.com";
const TENOR_PREVIEW_CODE: &str = "AAAAM";
const TENOR_FULL_CODE: &str = "AAAAC";
const MAX_SEND_BYTES: usize = 8 * 1024 * 1024;
const SEND_ACTION: &str = "send the GIF";
const TENOR_CODE_LENGTH: usize = 5;
const DISCORD_PROXY_PREFIX: &str = "images-ext-";
const DISCORD_PROXY_SUFFIX: &str = ".discordapp.net";
const DISCORD_PROXY_PATH: &str = "external/";
const DISCORD_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];
const FALLBACK_NAME: &str = "animation.gif";
const GIF_TYPE: &str = "image/gif";
const IMAGE_TYPES: [(&[u8], &str); 3] = [
    (b"GIF8", GIF_TYPE),
    (b"\x89PNG", "image/png"),
    (b"\xff\xd8\xff", "image/jpeg"),
];
const WEBP_TYPE: &str = "image/webp";

pub(super) async fn preview(
    client: &Client,
    http: &reqwest::Client,
    src: &str,
    encrypted: Option<MediaRef>,
) -> Option<Vec<u8>> {
    if src.starts_with(MXC_SCHEME) {
        let media = encrypted.unwrap_or_else(|| plain(src));
        return media::load(client, &media, false).await.ok();
    }
    cached_download(http, &preview_url(src)).await
}

fn plain(src: &str) -> MediaRef {
    MediaRef::new(&MediaSource::Plain(OwnedMxcUri::from(src)))
}

pub(super) async fn download(http: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let mut response = http
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_DOWNLOAD_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

pub(super) async fn send(
    client: &Client,
    http: &reqwest::Client,
    room_id: &str,
    thread_id: Option<&str>,
    gif: &Gif,
    uploads: &Uploads,
) -> Result<(), Error> {
    let failed = |message: &str| Error::text(SEND_ACTION, message);
    let room = RoomId::parse(room_id)
        .ok()
        .and_then(|room_id| client.get_room(&room_id))
        .ok_or_else(|| failed(&format!("{room_id} is not a known room")))?;
    let reply = thread_id
        .and_then(|root| EventId::parse(root).ok())
        .map(|event_id| Reply {
            event_id,
            enforce_thread: EnforceThread::Threaded(ReplyWithinThread::No),
            add_mentions: AddMentions::No,
        });
    let shared = !room.encryption_state().is_encrypted();
    if shared && let Some(content) = uploads.get(&gif.src) {
        let image = MessageType::Image(content);
        let content = match reply {
            Some(reply) => room
                .make_reply_event(RoomMessageEventContentWithoutRelation::new(image), reply)
                .await
                .map_err(|error| Error::matrix(SEND_ACTION)(&error))?,
            None => RoomMessageEventContent::new(image),
        };
        return room
            .send_queue()
            .send(content.into())
            .await
            .map(drop)
            .map_err(|error| Error::matrix(SEND_ACTION)(&error));
    }
    let (bytes, name) = if gif.src.starts_with(MXC_SCHEME) {
        let media = match &gif.encrypted {
            Some(encrypted) => encrypted.media.clone(),
            None => plain(&gif.src),
        };
        (
            media::load(client, &media, false).await?,
            file_name(&gif.url).to_owned(),
        )
    } else {
        let url = full_url(&gif.src);
        match cached_download(http, &url)
            .await
            .filter(|bytes| bytes.len() <= MAX_SEND_BYTES)
        {
            Some(bytes) => (bytes, file_name(&url).to_owned()),
            None => {
                let url = preview_url(&gif.src);
                let bytes = cached_download(http, &url)
                    .await
                    .ok_or_else(|| failed("the GIF could not be downloaded"))?;
                (bytes, file_name(&url).to_owned())
            }
        }
    };
    let bytes = personal_data::cleaned(bytes, SEND_ACTION).await?;
    let mime_type: mime::Mime = image_type(&bytes)
        .and_then(|name| name.parse().ok())
        .ok_or_else(|| failed("it is not an image"))?;
    let (bytes, details) = tokio::task::spawn_blocking(move || {
        let details = crate::attachment::image_details(&bytes, &mime_type);
        (bytes, (details, mime_type))
    })
    .await
    .map_err(|error| failed(&error.to_string()))?;
    let (details, mime_type) = details;
    let config = AttachmentConfig::new()
        .info(
            details
                .info
                .unwrap_or(AttachmentInfo::Image(BaseImageInfo::default())),
        )
        .thumbnail(details.thumbnail)
        .reply(reply);
    let queue = room.send_queue();
    let updates = queue.subscribe().await.ok().map(|(_, updates)| updates);
    let sent = queue
        .send_attachment(name, mime_type, bytes, config)
        .await
        .map_err(|error| Error::matrix(SEND_ACTION)(&error))?;
    if shared && let Some(updates) = updates {
        uploads.remember(
            room,
            updates,
            sent.transaction_id().to_owned(),
            gif.src.clone(),
        );
    }
    Ok(())
}

async fn cached_download(http: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    if let Some(bytes) = disk::read(url).await {
        return Some(bytes);
    }
    let bytes = download(http, url).await?;
    disk::write(url, bytes.clone()).await;
    Some(bytes)
}

pub(super) async fn rehost(
    client: &Client,
    http: &reqwest::Client,
    gif: &Gif,
) -> Result<OwnedMxcUri, ImportFailure> {
    let mut failure = ImportFailure::Unreachable;
    let fallback = (gif.url != gif.src).then_some(&gif.url);
    for url in [Some(&gif.src), fallback].into_iter().flatten() {
        if !is_discord_attachment(url) {
            continue;
        }
        let Some(bytes) = download(http, url).await else {
            continue;
        };
        let Some(mime_type) = image_type(&bytes).and_then(|name| name.parse().ok()) else {
            failure = ImportFailure::NotAnImage;
            continue;
        };
        match media::store(client, &mime_type, bytes, "upload the GIF").await {
            Ok(stored) => return Ok(stored.url),
            Err(_) => failure = ImportFailure::Upload,
        }
    }
    Err(failure)
}

pub(super) fn is_discord_attachment(url: &str) -> bool {
    host(url).is_some_and(|host| DISCORD_HOSTS.contains(&host))
}

pub(super) fn stable_link(url: &str) -> &str {
    if is_discord_attachment(url) {
        url.split(['?', '#']).next().unwrap_or(url)
    } else {
        url
    }
}

pub(super) fn is_mxc(src: &str) -> bool {
    src.starts_with(MXC_SCHEME)
}

pub(super) fn preview_url(src: &str) -> Cow<'_, str> {
    rendition(src, TENOR_PREVIEW_CODE)
}

fn full_url(src: &str) -> Cow<'_, str> {
    rendition(src, TENOR_FULL_CODE)
}

fn rendition<'a>(src: &'a str, code: &str) -> Cow<'a, str> {
    if let Some(inner) = discord_proxy_target(src)
        && host(&inner) == Some(TENOR_MEDIA_HOST)
    {
        return Cow::Owned(tenor_gif(&inner, code).into_owned());
    }
    tenor_gif(src, code)
}

fn discord_proxy_target(src: &str) -> Option<String> {
    let (_, rest) = src.split_once("://")?;
    let (proxy, path) = rest.split_once('/')?;
    if !(proxy.starts_with(DISCORD_PROXY_PREFIX) && proxy.ends_with(DISCORD_PROXY_SUFFIX)) {
        return None;
    }
    let (_, target) = path.strip_prefix(DISCORD_PROXY_PATH)?.split_once('/')?;
    let (inner_scheme, inner) = target.split_once('/')?;
    let inner = inner.split(['?', '#']).next()?;
    (!inner.is_empty() && (inner_scheme == "https" || inner_scheme == "http"))
        .then(|| format!("{inner_scheme}://{inner}"))
}

fn tenor_gif<'a>(src: &'a str, code: &str) -> Cow<'a, str> {
    if host(src) != Some(TENOR_MEDIA_HOST) {
        return Cow::Borrowed(src);
    }
    let Some((base, file)) = src.rsplit_once('/') else {
        return Cow::Borrowed(src);
    };
    let Some((prefix, id)) = base
        .rsplit_once('/')
        .filter(|(prefix, _)| !prefix.ends_with('/'))
    else {
        return Cow::Borrowed(src);
    };
    if id.len() <= TENOR_CODE_LENGTH || !id.is_char_boundary(id.len() - TENOR_CODE_LENGTH) {
        return Cow::Borrowed(src);
    }
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let id = &id[..id.len() - TENOR_CODE_LENGTH];
    Cow::Owned(format!("{prefix}/{id}{code}/{stem}.gif"))
}

fn host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    rest.split(['/', '?', '#']).next()
}

fn file_name(url: &str) -> &str {
    url.split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .filter(|name| !name.is_empty() && name.contains('.'))
        .unwrap_or(FALLBACK_NAME)
}

fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(WEBP_TYPE);
    }
    IMAGE_TYPES
        .iter()
        .find(|(magic, _)| bytes.starts_with(magic))
        .map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenor_videos_map_to_their_small_gif_rendition() {
        assert_eq!(
            preview_url("https://media.tenor.com/x8v1oNUOmg4AAAPo/rickroll-roll.mp4"),
            "https://media.tenor.com/x8v1oNUOmg4AAAAM/rickroll-roll.gif"
        );
        assert_eq!(
            preview_url("https://media.tenor.com/c.gif"),
            "https://media.tenor.com/c.gif"
        );
        assert_eq!(
            preview_url("https://static.klipy.com/ii/a/b.gif"),
            "https://static.klipy.com/ii/a/b.gif"
        );
    }

    #[test]
    fn tenor_videos_behind_the_discord_proxy_map_to_tenor_gifs() {
        assert_eq!(
            preview_url(
                "https://images-ext-1.discordapp.net/external/bZ8u/https/media.tenor.com/c5oRKRxNEGwAAAPo/cat-attack.mp4"
            ),
            "https://media.tenor.com/c5oRKRxNEGwAAAAM/cat-attack.gif"
        );
        assert_eq!(
            preview_url(
                "https://images-ext-2.discordapp.net/external/abc/https/media.tenor.com/c5oRKRxNEGwAAAPo/cat.mp4?width=400"
            ),
            "https://media.tenor.com/c5oRKRxNEGwAAAAM/cat.gif"
        );
        let other = "https://images-ext-1.discordapp.net/external/x/https/i.imgur.com/a.gif";
        assert_eq!(preview_url(other), other);
    }

    #[test]
    fn discord_attachments_are_recognized_by_host() {
        assert!(is_discord_attachment(
            "https://cdn.discordapp.com/attachments/1/2/cat.gif?ex=1"
        ));
        assert!(is_discord_attachment(
            "https://media.discordapp.net/attachments/1/2/cat.gif"
        ));
        assert!(!is_discord_attachment("https://tenor.com/view/cat"));
        assert_eq!(
            stable_link("https://cdn.discordapp.com/attachments/1/2/cat.gif?ex=1&hm=2"),
            "https://cdn.discordapp.com/attachments/1/2/cat.gif"
        );
        assert_eq!(
            stable_link("https://tenor.com/view/cat?x=1"),
            "https://tenor.com/view/cat?x=1"
        );
    }

    #[test]
    fn image_types_and_names_come_from_bytes_and_links() {
        assert_eq!(image_type(b"GIF89a..."), Some("image/gif"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8"), Some(WEBP_TYPE));
        assert_eq!(image_type(b"\0\0\0\x18ftypmp42"), None);
        assert_eq!(
            file_name("https://cdn.discordapp.com/a/b/cat.gif?ex=1"),
            "cat.gif"
        );
        assert_eq!(file_name("https://tenor.com/view/cat"), FALLBACK_NAME);
    }
}
