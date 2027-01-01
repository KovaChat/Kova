use std::{sync::Arc, time::Duration};

use matrix_sdk::{
    Client,
    media::{MediaFormat, MediaThumbnailSettings},
    ruma::{
        MxcUri, UInt, api::client::media::get_content_thumbnail::v3::Method,
        events::room::MediaSource,
    },
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, MediaRef, heic, media, svg, sync::Reachable};

const LONGEST_LOAD: Duration = Duration::from_secs(60);
const RETRIES: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
];

pub(crate) fn media_ref(uri: Option<&MxcUri>) -> Option<MediaRef> {
    uri.map(|uri| MediaRef::new(&MediaSource::Plain(uri.to_owned())))
}

pub(crate) fn load(
    client: Client,
    media: MediaRef,
    size: u32,
    reachable: Reachable,
    events: UnboundedSender<Event>,
) {
    kova_platform::task::spawn(async move {
        let bytes = patiently(&client, &media, size, reachable).await;
        let _ = events.send(Event::AvatarLoaded {
            key: media.key,
            size,
            bytes,
        });
    });
}

async fn patiently(
    client: &Client,
    media: &MediaRef,
    size: u32,
    mut reachable: Reachable,
) -> Option<Arc<[u8]>> {
    let mut retries = RETRIES.into_iter();
    loop {
        let attempt = kova_platform::time::timeout(LONGEST_LOAD, thumbnail(client, media, size));
        match attempt.await {
            Ok(Ok(bytes)) => return bytes,
            Ok(Err(error)) if !error.is_unreachable() => return None,
            Ok(Err(_)) | Err(_) => {}
        }
        kova_platform::time::sleep(retries.next()?).await;
        reachable.wait().await?;
    }
}

pub(crate) async fn thumbnail(
    client: &Client,
    media: &MediaRef,
    size: u32,
) -> Result<Option<Arc<[u8]>>, Error> {
    let settings =
        MediaThumbnailSettings::with_method(Method::Crop, UInt::from(size), UInt::from(size));
    let bytes = picture(client, media, settings).await?;
    Ok(bytes.map(Arc::from))
}

pub(crate) async fn picture(
    client: &Client,
    media: &MediaRef,
    settings: MediaThumbnailSettings,
) -> Result<Option<Vec<u8>>, Error> {
    media.check_shown()?;
    let size = u32::try_from(u64::from(settings.width)).unwrap_or(u32::MAX);
    let thumbnail = media::fetch(client, media, MediaFormat::Thumbnail(settings)).await;
    let bytes = match thumbnail {
        Ok(bytes) => bytes,
        Err(error) if error.is_unreachable() => return Err(error),
        Err(_) => media::fetch(client, media, MediaFormat::File).await?,
    };
    if svg::is_svg(&bytes) {
        return Ok(svg::to_png(bytes, size).await);
    }
    if !heic::is_heic(&bytes) {
        return Ok(Some(bytes));
    }
    let drawn = kova_platform::task::spawn_blocking(move || heic::to_png(&bytes, size)).await;
    Ok(drawn.ok().flatten())
}
