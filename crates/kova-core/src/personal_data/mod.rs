mod boxes;
mod exif;
mod found;
mod fragments;
mod gif;
mod input;
mod items;
mod jpeg;
mod movie;
mod pieces;
mod png;
mod positions;
#[cfg(test)]
mod samples;
mod tracks;
mod webp;

use kova_platform::{clock::SystemTime, fs::File};
use std::{
    io::{self, Cursor, Read, Seek},
    ops::Range,
    path::{Path, PathBuf},
};

use crate::{Error, UploadSource};
use found::Found;
use input::Input;
use pieces::{Piece, Pieces};

const SNIFFED_BYTES: u64 = 16;
const JPEG_START: &[u8] = b"\xff\xd8\xff";
const GIF_START: &[u8] = b"GIF8";
const EXIF_START: &[u8] = b"Exif\0\0";
const PLACES: [&[u8]; 4] = [b"ISO6709", b"\xa9xyz", b"GPSLatitude", b"GpsLatitude"];
const LONGEST_EXIF: u64 = 64 * 1024;
const MOST_EXIFS: usize = 16;
const UNDECIDED: &str =
    "It holds location or personal data. Send it again and choose if Kova removes it.";
const NOT_REMOVABLE: &str =
    "Kova can't remove the location or personal data from this file. Pick another one.";
const CHANGED: &str = "The file changed while it was read. Send it again.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PersonalData {
    pub location: bool,
    pub identity: bool,
    pub removable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonalDataChoice {
    Remove,
    Keep,
}

impl PersonalData {
    pub fn with(self, other: Self) -> Self {
        Self {
            location: self.location || other.location,
            identity: self.identity || other.identity,
            removable: self.removable && other.removable,
        }
    }
}

pub fn personal_data(source: &UploadSource) -> Option<PersonalData> {
    let examined = match source {
        UploadSource::Path(path) => examine(File::open(path).ok()?),
        UploadSource::Data { bytes, .. } => examine(Cursor::new(bytes)),
    };
    examined.ok()?.summary()
}

struct Examined {
    found: Found,
    cleaned: Option<Vec<Piece>>,
}

impl Examined {
    fn summary(&self) -> Option<PersonalData> {
        self.found.anything().then_some(PersonalData {
            location: self.found.location,
            identity: self.found.identity,
            removable: self.cleaned.is_some(),
        })
    }

    fn decide(
        self,
        action: &'static str,
        choice: Option<PersonalDataChoice>,
    ) -> Result<Option<Vec<Piece>>, Error> {
        let refused = |reason| Error::Refused { action, reason };
        match choice {
            _ if !self.found.anything() => Ok(None),
            Some(PersonalDataChoice::Keep) => Ok(None),
            Some(PersonalDataChoice::Remove) => {
                self.cleaned.map(Some).ok_or(refused(NOT_REMOVABLE))
            }
            None => Err(refused(UNDECIDED)),
        }
    }
}

fn examine<R: Read + Seek>(mut source: R) -> io::Result<Examined> {
    let mut examined = search(&mut source)?;
    if examined.found.anything()
        && let Some(pieces) = &examined.cleaned
    {
        let left = search(Pieces::new(source, pieces.clone())?)?.found;
        if left.anything() {
            examined.cleaned = None;
        }
    }
    Ok(examined)
}

fn search<R: Read + Seek>(source: R) -> io::Result<Examined> {
    let mut input = Input::new(source)?;
    let sniffed = input.length().min(SNIFFED_BYTES);
    let start = input.bytes(0..sniffed, SNIFFED_BYTES)?;
    let mut found = Found::default();
    let input = &mut input;
    let cleaned = if start.starts_with(JPEG_START) {
        jpeg::scan(input, &mut found).ok()
    } else if start.starts_with(png::SIGNATURE) {
        png::scan(input, &mut found).ok()
    } else if start.starts_with(GIF_START) {
        gif::scan(input, &mut found).ok()
    } else if start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WEBP") {
        webp::scan(input, &mut found).ok()
    } else if boxes::are_here(&start) {
        let length = input.length();
        boxes::scan(input, &mut found)
            .ok()
            .map(|edits| edits.pieces(length))
    } else {
        if exif::is_tiff(&start) {
            input.seek(0)?;
            let _ = exif::read(input, &mut found);
        }
        None
    };
    Ok(Examined { found, cleaned })
}

fn rummage<R: Read + Seek>(
    input: &mut Input<R>,
    range: Range<u64>,
    found: &mut Found,
) -> io::Result<()> {
    found.location |= input.find(range.clone(), &PLACES)?.is_some();
    let mut start = range.start;
    for _ in 0..MOST_EXIFS {
        let Some(place) = input.find(start..range.end, &[EXIF_START])? else {
            break;
        };
        let end = range.end.min(place + LONGEST_EXIF);
        let mut inner = Found::default();
        inner.exif(&input.bytes(place..end, LONGEST_EXIF)?);
        found.location |= inner.location;
        found.identity |= inner.identity;
        start = place + EXIF_START.len() as u64;
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub(crate) struct Outgoing {
    path: PathBuf,
    version: Version,
    pieces: Option<Vec<Piece>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Version {
    length: u64,
    modified: Option<SystemTime>,
}

impl Version {
    fn of(file: &File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        Ok(Self {
            length: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

impl Outgoing {
    pub async fn new(
        path: PathBuf,
        action: &'static str,
        choice: Option<PersonalDataChoice>,
    ) -> Result<Self, Error> {
        blocking(move || {
            let file = File::open(&path).map_err(Error::Storage)?;
            let version = Version::of(&file).map_err(Error::Storage)?;
            let examined = examine(file).map_err(Error::Storage)?;
            Ok(Self {
                pieces: examined.decide(action, choice)?,
                path,
                version,
            })
        })
        .await
    }

    pub fn size(&self) -> u64 {
        match &self.pieces {
            Some(pieces) => pieces.iter().map(Piece::length).sum(),
            None => self.version.length,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn open(&self) -> io::Result<Option<Pieces<File>>> {
        let file = File::open(&self.path)?;
        if Version::of(&file)? != self.version {
            return Ok(None);
        }
        let whole = || vec![Piece::Copy(0..self.version.length)];
        Pieces::new(file, self.pieces.clone().unwrap_or_else(whole)).map(Some)
    }

    async fn read(self, action: &'static str) -> Result<(Vec<u8>, String), Error> {
        blocking(move || {
            let changed = || Error::Refused {
                action,
                reason: CHANGED,
            };
            let mut bytes = Vec::new();
            self.open()
                .map_err(Error::Storage)?
                .ok_or_else(changed)?
                .read_to_end(&mut bytes)
                .map_err(Error::Storage)?;
            if bytes.len() as u64 != self.size() {
                return Err(changed());
            }
            let name = self.path.file_name().unwrap_or_default();
            Ok((bytes, name.to_string_lossy().into_owned()))
        })
        .await
    }
}

pub(crate) async fn checked(
    source: UploadSource,
    action: &'static str,
    choice: Option<PersonalDataChoice>,
) -> Result<(Vec<u8>, String), Error> {
    match source {
        UploadSource::Path(path) => {
            Outgoing::new(path, action, choice)
                .await?
                .read(action)
                .await
        }
        UploadSource::Data { bytes, name } => {
            let bytes = blocking(move || {
                let Ok(examined) = examine(Cursor::new(&bytes)) else {
                    return Ok(bytes);
                };
                match examined.decide(action, choice)? {
                    Some(pieces) => rebuilt(&bytes, pieces),
                    None => Ok(bytes),
                }
            })
            .await?;
            Ok((bytes, name))
        }
    }
}

pub(crate) async fn cleaned(bytes: Vec<u8>, action: &'static str) -> Result<Vec<u8>, Error> {
    blocking(move || {
        let Ok(examined) = examine(Cursor::new(&bytes)) else {
            return Ok(bytes);
        };
        match examined.cleaned {
            Some(pieces) => rebuilt(&bytes, pieces),
            None if examined.found.anything() => Err(Error::Refused {
                action,
                reason: NOT_REMOVABLE,
            }),
            None => Ok(bytes),
        }
    })
    .await
}

fn rebuilt(bytes: &[u8], pieces: Vec<Piece>) -> Result<Vec<u8>, Error> {
    let mut rebuilt = Vec::with_capacity(bytes.len());
    Pieces::new(Cursor::new(bytes), pieces)
        .and_then(|mut pieces| pieces.read_to_end(&mut rebuilt))
        .map_err(Error::Storage)?;
    Ok(rebuilt)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    kova_platform::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Storage(io::Error::other(error)))?
}
