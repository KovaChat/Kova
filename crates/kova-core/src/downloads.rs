use kova_platform::{clock::Instant, fs::File};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use futures_util::StreamExt;
use kova_platform::task::{AbortHandle, JoinError};
use matrix_sdk::{Client, reqwest, ruma::MxcUri, ruma::events::room::MediaSource};
use matrix_sdk_base::crypto::AttachmentDecryptor;
use rustc_hash::FxHashMap;
use sha2::{Digest, Sha256};
use tokio::{io::AsyncWriteExt, sync::mpsc::UnboundedSender};

use crate::{Error, Event, MediaRef, folders::passing_directory, playable, web};

const ACTION: &str = "download the file";
const OPEN_DIRECTORY: &str = "open-media";
const PART_SUFFIX: &str = ".part";
const MAX_NAME: usize = 128;
const MAX_WEB_BYTES: u64 = 256 * 1024 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const ENDPOINTS: [&str; 2] = [
    "_matrix/client/v1/media/download",
    "_matrix/media/v3/download",
];

#[derive(Debug)]
pub enum MediaCommand {
    Open(MediaRef),
    Play(MediaRef),
    Close(Arc<str>),
    Save { media: MediaRef, path: PathBuf },
}

#[derive(Debug)]
pub enum MediaEvent {
    Progress {
        key: Arc<str>,
        received: u64,
        total: Option<u64>,
    },
    Opened {
        key: Arc<str>,
        path: PathBuf,
    },
    Playable {
        key: Arc<str>,
        path: PathBuf,
    },
    Saved {
        key: Arc<str>,
        path: PathBuf,
    },
    Failed {
        key: Arc<str>,
        error: Error,
    },
}

#[derive(Default)]
pub(crate) struct Downloads {
    running: Mutex<FxHashMap<Arc<str>, AbortHandle>>,
}

impl Downloads {
    pub fn handle(&self, client: &Client, command: MediaCommand, events: &UnboundedSender<Event>) {
        match command {
            MediaCommand::Open(media) => {
                let work = open(client.clone(), media.clone(), events.clone());
                self.start(media.key, events, async move {
                    let path = work.await?;
                    Ok(|key| MediaEvent::Opened { key, path })
                });
            }
            MediaCommand::Play(media) => {
                let work = open(client.clone(), media.clone(), events.clone());
                self.start(media.key, events, async move {
                    let opened = work.await?;
                    let path =
                        kova_platform::task::spawn_blocking(move || playable::prepare(&opened))
                            .await
                            .map_err(stopped)??;
                    Ok(|key| MediaEvent::Playable { key, path })
                });
            }
            MediaCommand::Save { media, path } => {
                let (client, progress) = (client.clone(), events.clone());
                self.start(media.key.clone(), events, async move {
                    download(&client, &media, &path, &progress).await?;
                    Ok(|key| MediaEvent::Saved { key, path })
                });
            }
            MediaCommand::Close(key) => {
                if let Some(running) = self.lock().remove(&key) {
                    running.abort();
                }
                if let Ok(path) = open_path(&key) {
                    playable::forget(&path);
                    let _ = kova_platform::fs::remove_file(part_path(&path));
                    let _ = kova_platform::fs::remove_file(path);
                }
            }
        }
    }

    fn start<F: FnOnce(Arc<str>) -> MediaEvent + matrix_sdk::SendOutsideWasm>(
        &self,
        key: Arc<str>,
        events: &UnboundedSender<Event>,
        work: impl Future<Output = Result<F, Error>> + matrix_sdk::SendOutsideWasm + 'static,
    ) {
        let events = events.clone();
        let finished = key.clone();
        let task = kova_platform::task::spawn(async move {
            let event = match work.await {
                Ok(event) => event(finished),
                Err(error) => MediaEvent::Failed {
                    key: finished,
                    error,
                },
            };
            let _ = events.send(Event::Media(event));
        });
        if let Some(previous) = self.lock().insert(key, task.abort_handle()) {
            previous.abort();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FxHashMap<Arc<str>, AbortHandle>> {
        self.running.lock().expect("downloads lock is not poisoned")
    }
}

impl Drop for Downloads {
    fn drop(&mut self) {
        for running in self.lock().values() {
            running.abort();
        }
    }
}

async fn open(
    client: Client,
    media: MediaRef,
    events: UnboundedSender<Event>,
) -> Result<PathBuf, Error> {
    let path = open_path(&media.key)?;
    if !kova_platform::async_fs::try_exists(&path)
        .await
        .map_err(Error::Storage)?
    {
        download(&client, &media, &path, &events).await?;
    }
    Ok(path)
}

fn stopped(error: JoinError) -> Error {
    Error::Storage(io::Error::other(error))
}

pub(crate) fn clear_open() {
    if let Ok(directory) = open_directory() {
        let _ = kova_platform::fs::remove_dir_all(directory);
    }
}

fn open_directory() -> Result<PathBuf, Error> {
    Ok(passing_directory()?.join(OPEN_DIRECTORY))
}

fn open_path(key: &str) -> Result<PathBuf, Error> {
    let directory = open_directory()?;
    create_private(&directory).map_err(Error::Storage)?;
    let mut name: String = key
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect();
    if name.len() > MAX_NAME {
        name = Sha256::digest(key)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    }
    Ok(directory.join(name))
}

#[cfg(unix)]
fn create_private(directory: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;

    kova_platform::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
}

#[cfg(not(unix))]
fn create_private(directory: &Path) -> io::Result<()> {
    kova_platform::fs::create_dir_all(directory)
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(PART_SUFFIX);
    path.with_file_name(name)
}

async fn download(
    client: &Client,
    media: &MediaRef,
    path: &Path,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let part = part_path(path);
    let result = fetch(client, media, &part, path, events).await;
    if result.is_err() {
        let _ = kova_platform::async_fs::remove_file(&part).await;
    }
    result
}

async fn fetch(
    client: &Client,
    media: &MediaRef,
    part: &Path,
    path: &Path,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let response = match &media.source {
        MediaSource::Plain(url) if media.web => request_from_web(url.as_str()).await?,
        MediaSource::Plain(uri) => request(client, uri).await?,
        MediaSource::Encrypted(file) => request(client, &file.url).await?,
    };
    let total = response.content_length();
    if media.web && total.is_some_and(|total| total > MAX_WEB_BYTES) {
        return Err(too_large());
    }
    let mut file = kova_platform::async_fs::File::create(part)
        .await
        .map_err(Error::Storage)?;
    let mut received = 0;
    let mut reported = Instant::now();
    let mut chunks = std::pin::pin!(web::chunks(response));
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|error| Error::matrix(ACTION)(&error))?;
        let chunk = chunk.as_ref();
        received += chunk.len() as u64;
        if media.web && received > MAX_WEB_BYTES {
            return Err(too_large());
        }
        file.write_all(chunk).await.map_err(Error::Storage)?;
        if reported.elapsed() >= PROGRESS_INTERVAL {
            reported = Instant::now();
            let _ = events.send(Event::Media(MediaEvent::Progress {
                key: media.key.clone(),
                received,
                total,
            }));
        }
    }
    file.flush().await.map_err(Error::Storage)?;
    drop(file);
    let MediaSource::Encrypted(encrypted) = &media.source else {
        return kova_platform::async_fs::rename(part, path)
            .await
            .map_err(Error::Storage);
    };
    let info = encrypted.as_ref().clone().into();
    let (source, target) = (part.to_owned(), path.to_owned());
    kova_platform::task::spawn_blocking(move || {
        let mut input = File::open(&source)?;
        let decrypted = AttachmentDecryptor::new(&mut input, info)
            .map_err(io::Error::other)
            .and_then(|mut reader| io::copy(&mut reader, &mut File::create(&target)?));
        if decrypted.is_err() {
            let _ = kova_platform::fs::remove_file(&target);
        }
        let _ = kova_platform::fs::remove_file(&source);
        decrypted
    })
    .await
    .map_err(stopped)?
    .map(drop)
    .map_err(Error::Storage)
}

pub(crate) async fn fetch_small(client: &Client, uri: &MxcUri, limit: usize) -> Option<Vec<u8>> {
    let response = request(client, uri).await.ok()?;
    web::read_up_to(response, limit).await
}

fn too_large() -> Error {
    Error::Refused {
        action: ACTION,
        reason: "This file is too large to load here. Open the link in your browser instead.",
    }
}

async fn request_from_web(url: &str) -> Result<reqwest::Response, Error> {
    let refused = |reason| Error::Refused {
        action: ACTION,
        reason,
    };
    let (url, http) = web::public_url(url)
        .zip(web::client())
        .ok_or_else(|| refused("Kova only loads files from public addresses with https."))?;
    let response = http
        .get(url)
        .send()
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))?;
    response
        .error_for_status()
        .map_err(|_| refused("The site didn't send it. It may have been deleted."))
}

async fn request(client: &Client, uri: &MxcUri) -> Result<reqwest::Response, Error> {
    let (server, id) = uri.parts().map_err(|error| Error::matrix(ACTION)(&error))?;
    let mut refreshed = false;
    let mut endpoints = ENDPOINTS.iter();
    let mut endpoint = endpoints.next().expect("there is an endpoint");
    loop {
        let url = format!("{}{endpoint}/{server}/{id}", client.homeserver());
        let mut request = client.http_client().raw().get(url);
        if let Some(token) = client.access_token() {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|error| Error::matrix(ACTION)(&error))?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED && !refreshed {
            refreshed = true;
            client
                .refresh_access_token()
                .await
                .map_err(|error| Error::matrix(ACTION)(&error))?;
            continue;
        }
        if response.status() == reqwest::StatusCode::NOT_FOUND
            && let Some(next) = endpoints.next()
        {
            endpoint = next;
            continue;
        }
        return match response.error_for_status_ref() {
            Ok(_) => Ok(response),
            Err(_) => Err(Error::Refused {
                action: ACTION,
                reason: "The homeserver couldn't find it. It may have been deleted.",
            }),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_files_sit_next_to_the_final_one() {
        assert_eq!(
            part_path(Path::new("/tmp/cat.video.mp4")),
            Path::new("/tmp/cat.video.mp4.part")
        );
    }
}
