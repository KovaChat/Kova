use kova_platform::clock::Instant;
use std::{
    io::Read,
    path::Path,
    sync::Arc,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use kova_platform::async_fs::File;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncWriteExt, BufWriter},
    sync::mpsc::UnboundedReceiver,
};

use crate::personal_data::Outgoing;

const CHUNK_BYTES: usize = 64 * 1024;
const WINDOW_BYTES: u64 = 8 * 1024 * 1024;
const REPORT_EVERY_BYTES: u64 = 1024 * 1024;
const MOST_QUEUED_BYTES: usize = 4 * WINDOW_BYTES as usize;
const STALLED: Duration = Duration::from_secs(30);
const GOODBYE: Duration = Duration::from_secs(3);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    NoConnection,
    NoRelay,
    Lost,
    Damaged,
    CantRead,
    CantWrite,
    Changed,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Note {
    Received(u64),
    Finished { sha256: String },
    Saved,
    Damaged,
}

#[derive(Debug)]
pub(super) enum Packet {
    Chunk(Vec<u8>),
    Note(Note),
    Broken,
    Closed,
}

#[derive(Clone, Default)]
pub(super) struct Queue(Arc<AtomicUsize>);

impl Queue {
    pub fn packet(&self, data: &[u8], binary: bool) -> Packet {
        if !binary {
            return serde_json::from_slice(data).map_or(Packet::Broken, Packet::Note);
        }
        let queued = self.0.fetch_add(data.len(), Ordering::AcqRel) + data.len();
        if queued > MOST_QUEUED_BYTES {
            self.0.fetch_sub(data.len(), Ordering::AcqRel);
            return Packet::Broken;
        }
        Packet::Chunk(data.to_vec())
    }

    fn taken(&self, length: usize) {
        self.0.fetch_sub(length, Ordering::AcqRel);
    }
}

type Send = Box<dyn Fn(&[u8], bool) -> bool + std::marker::Send + Sync>;

pub(super) struct Pipe {
    send: Send,
    packets: UnboundedReceiver<Packet>,
    queue: Queue,
}

impl Pipe {
    pub fn new(
        send: impl Fn(&[u8], bool) -> bool + std::marker::Send + Sync + 'static,
        packets: UnboundedReceiver<Packet>,
        queue: Queue,
    ) -> Self {
        Self {
            send: Box::new(send),
            packets,
            queue,
        }
    }

    fn note(&self, note: &Note) -> Result<(), Problem> {
        let text = serde_json::to_vec(note).expect("note serializes");
        self.push(&text, false)
    }

    async fn say_goodbye(&mut self, note: &Note) {
        if self.note(note).is_ok() {
            let closed = async {
                while !matches!(self.packets.recv().await, Some(Packet::Closed) | None) {}
            };
            let _ = kova_platform::time::timeout(GOODBYE, closed).await;
        }
    }

    fn push(&self, data: &[u8], binary: bool) -> Result<(), Problem> {
        (self.send)(data, binary).then_some(()).ok_or(Problem::Lost)
    }

    async fn next(&mut self) -> Result<Packet, Problem> {
        match kova_platform::time::timeout(STALLED, self.packets.recv()).await {
            Ok(Some(Packet::Broken)) => Err(Problem::Damaged),
            Ok(Some(Packet::Closed) | None) | Err(_) => Err(Problem::Lost),
            Ok(Some(packet)) => Ok(packet),
        }
    }
}

struct Progress<F> {
    report: F,
    last: Option<Instant>,
}

impl<F: Fn(u64)> Progress<F> {
    fn at(&mut self, done: u64) {
        if self
            .last
            .is_none_or(|last| last.elapsed() >= PROGRESS_INTERVAL)
        {
            self.last = Some(Instant::now());
            (self.report)(done);
        }
    }
}

pub(super) async fn send(
    mut pipe: Pipe,
    file: &Outgoing,
    progress: impl Fn(u64),
) -> Result<(), Problem> {
    let size = file.size();
    let mut file = file
        .open()
        .map_err(|_| Problem::CantRead)?
        .ok_or(Problem::Changed)?;
    let mut progress = Progress {
        report: progress,
        last: None,
    };
    let mut hash = Sha256::new();
    let mut chunk = vec![0; CHUNK_BYTES];
    let (mut sent, mut confirmed) = (0, 0);
    loop {
        while sent - confirmed >= WINDOW_BYTES {
            match pipe.next().await? {
                Packet::Note(Note::Received(received)) if received <= sent => confirmed = received,
                _ => return Err(Problem::Damaged),
            }
            progress.at(confirmed);
        }
        let length;
        (file, chunk, length) = kova_platform::task::spawn_blocking(move || {
            let length = file.read(&mut chunk);
            (file, chunk, length)
        })
        .await
        .map_err(|_| Problem::CantRead)?;
        let length = length.map_err(|_| Problem::CantRead)?;
        if length == 0 {
            break;
        }
        sent += length as u64;
        if sent > size {
            return Err(Problem::Changed);
        }
        hash.update(&chunk[..length]);
        pipe.push(&chunk[..length], true)?;
    }
    if sent != size {
        return Err(Problem::Changed);
    }
    pipe.note(&Note::Finished {
        sha256: hex(&hash.finalize()),
    })?;
    loop {
        match pipe.next().await? {
            Packet::Note(Note::Received(received)) => progress.at(received.min(size)),
            Packet::Note(Note::Saved) => return Ok(()),
            _ => return Err(Problem::Damaged),
        }
    }
}

pub(super) async fn receive(
    mut pipe: Pipe,
    part: &Path,
    path: &Path,
    size: u64,
    progress: impl Fn(u64),
) -> Result<(), Problem> {
    let result = write(&mut pipe, part, size, progress).await;
    let result = match result {
        Ok(()) => kova_platform::async_fs::rename(part, path)
            .await
            .map_err(|_| Problem::CantWrite),
        Err(problem) => Err(problem),
    };
    match result {
        Ok(()) => pipe.say_goodbye(&Note::Saved).await,
        Err(_) => {
            let _ = kova_platform::async_fs::remove_file(part).await;
            pipe.say_goodbye(&Note::Damaged).await;
        }
    }
    result
}

async fn write(
    pipe: &mut Pipe,
    part: &Path,
    size: u64,
    progress: impl Fn(u64),
) -> Result<(), Problem> {
    let file = File::create(part).await.map_err(|_| Problem::CantWrite)?;
    let mut file = BufWriter::new(file);
    let mut progress = Progress {
        report: progress,
        last: None,
    };
    let mut hash = Sha256::new();
    let (mut received, mut reported) = (0, 0);
    loop {
        match pipe.next().await? {
            Packet::Chunk(chunk) => {
                pipe.queue.taken(chunk.len());
                received += chunk.len() as u64;
                if received > size {
                    return Err(Problem::Damaged);
                }
                hash.update(&chunk);
                file.write_all(&chunk)
                    .await
                    .map_err(|_| Problem::CantWrite)?;
                if received - reported >= REPORT_EVERY_BYTES {
                    reported = received;
                    pipe.note(&Note::Received(received))?;
                }
                progress.at(received);
            }
            Packet::Note(Note::Finished { sha256 }) => {
                if received != size || sha256 != hex(&hash.finalize()) {
                    return Err(Problem::Damaged);
                }
                file.flush().await.map_err(|_| Problem::CantWrite)?;
                return file
                    .get_ref()
                    .sync_all()
                    .await
                    .map_err(|_| Problem::CantWrite);
            }
            _ => return Err(Problem::Damaged),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tokio::sync::mpsc;

    use super::*;

    fn pipes() -> (Pipe, Pipe) {
        let (to_right, right) = mpsc::unbounded_channel();
        let (to_left, left) = mpsc::unbounded_channel();
        let queues = (Queue::default(), Queue::default());
        let (to_left_queue, to_right_queue) = queues.clone();
        (
            Pipe::new(
                move |data, binary| to_right.send(to_right_queue.packet(data, binary)).is_ok(),
                left,
                queues.0,
            ),
            Pipe::new(
                move |data, binary| to_left.send(to_left_queue.packet(data, binary)).is_ok(),
                right,
                queues.1,
            ),
        )
    }

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("kova-transfer-{name}-{}", std::process::id()));
        kova_platform::fs::create_dir_all(&folder).unwrap();
        folder
    }

    async fn outgoing(path: &Path) -> Outgoing {
        Outgoing::new(path.into(), "send", None).await.unwrap()
    }

    #[tokio::test]
    async fn a_file_larger_than_the_window_arrives_whole() {
        let folder = folder("whole");
        let (from, part, to) = (folder.join("a"), folder.join("b.part"), folder.join("b"));
        let bytes: Vec<u8> = (0..WINDOW_BYTES as usize * 2 + 5)
            .map(|index| (index * 31 % 251) as u8)
            .collect();
        kova_platform::fs::write(&from, &bytes).unwrap();
        let size = bytes.len() as u64;
        let (left, right) = pipes();
        let offered = outgoing(&from).await;
        let (sent, received) = tokio::join!(
            send(left, &offered, |_| {}),
            receive(right, &part, &to, size, |_| {})
        );
        assert_eq!((sent, received), (Ok(()), Ok(())));
        assert!(kova_platform::fs::read(&to).unwrap() == bytes);
        assert!(!part.exists());
        kova_platform::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn a_damaged_or_oversized_file_is_never_kept() {
        let folder = folder("damaged");
        let (part, to) = (folder.join("b.part"), folder.join("b"));
        for (size, chunk, sha256) in [(3, "abc", "wrong"), (2, "abc", "")] {
            let (left, right) = pipes();
            left.push(chunk.as_bytes(), true).unwrap();
            let finished = Note::Finished {
                sha256: sha256.into(),
            };
            left.note(&finished).unwrap();
            let received = receive(right, &part, &to, size, |_| {}).await;
            assert_eq!(received, Err(Problem::Damaged));
            assert!(!part.exists() && !to.exists());
        }
        kova_platform::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn a_file_that_grew_after_the_offer_is_not_sent() {
        let folder = folder("grew");
        let from = folder.join("a");
        kova_platform::fs::write(&from, b"one").unwrap();
        let offered = outgoing(&from).await;
        kova_platform::fs::write(&from, b"longer").unwrap();
        let (left, _right) = pipes();
        assert_eq!(send(left, &offered, |_| {}).await, Err(Problem::Changed));
        kova_platform::fs::remove_dir_all(folder).unwrap();
    }
}
