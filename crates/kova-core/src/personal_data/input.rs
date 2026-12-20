use std::{
    io::{self, BufReader, Read, Seek, SeekFrom},
    ops::Range,
};

const WINDOW: usize = 64 * 1024;

pub(super) fn broken() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub(super) struct Input<R> {
    reader: BufReader<R>,
    at: u64,
    length: u64,
}

impl<R: Read + Seek> Input<R> {
    pub fn new(mut source: R) -> io::Result<Self> {
        let length = source.seek(SeekFrom::End(0))?;
        source.rewind()?;
        Ok(Self {
            reader: BufReader::with_capacity(WINDOW, source),
            at: 0,
            length,
        })
    }

    pub fn at(&self) -> u64 {
        self.at
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn seek(&mut self, to: u64) -> io::Result<()> {
        if to > self.length {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let distance = i64::try_from(to)
            .and_then(|to| i64::try_from(self.at).map(|at| to - at))
            .map_err(|_| broken())?;
        self.reader.seek_relative(distance)?;
        self.at = to;
        Ok(())
    }

    pub fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.reader.read_exact(&mut bytes)?;
        self.at += N as u64;
        Ok(bytes)
    }

    pub fn byte(&mut self) -> io::Result<u8> {
        self.array().map(|[byte]| byte)
    }

    pub fn u32(&mut self) -> io::Result<u32> {
        self.array().map(u32::from_be_bytes)
    }

    pub fn u64(&mut self) -> io::Result<u64> {
        self.array().map(u64::from_be_bytes)
    }

    pub fn bytes(&mut self, range: Range<u64>, most: u64) -> io::Result<Vec<u8>> {
        let length = range.end.checked_sub(range.start).ok_or_else(broken)?;
        if length > most || range.end > self.length {
            return Err(broken());
        }
        self.seek(range.start)?;
        let mut bytes = vec![0; usize::try_from(length).map_err(|_| broken())?];
        self.reader.read_exact(&mut bytes)?;
        self.at = range.end;
        Ok(bytes)
    }

    pub fn find(&mut self, range: Range<u64>, needles: &[&[u8]]) -> io::Result<Option<u64>> {
        let longest = needles.iter().map(|needle| needle.len()).max().unwrap_or(1);
        self.seek(range.start)?;
        let mut window = Vec::with_capacity(WINDOW + longest);
        while self.at < range.end {
            let next = (range.end - self.at).min(WINDOW as u64);
            let kept = window.len().saturating_sub(longest - 1);
            window.drain(..kept);
            window.extend(self.bytes(self.at..self.at + next, next)?);
            let start = self.at - window.len() as u64;
            let place = needles
                .iter()
                .filter_map(|needle| position(&window, needle));
            if let Some(place) = place.min() {
                return Ok(Some(start + place as u64));
            }
        }
        Ok(None)
    }
}

pub(super) fn holds(bytes: &[u8], needle: &[u8]) -> bool {
    position(bytes, needle).is_some()
}

fn position(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window == needle)
}
