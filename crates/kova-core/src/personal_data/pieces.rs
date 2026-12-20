use std::{
    io::{self, Read, Seek, SeekFrom},
    ops::Range,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Piece {
    Copy(Range<u64>),
    Zeros(u64),
    Bytes(Vec<u8>),
}

impl Piece {
    pub fn length(&self) -> u64 {
        match self {
            Self::Copy(range) => range.end - range.start,
            Self::Zeros(length) => *length,
            Self::Bytes(bytes) => bytes.len() as u64,
        }
    }
}

pub(super) fn copy(pieces: &mut Vec<Piece>, range: Range<u64>) {
    match pieces.last_mut() {
        Some(Piece::Copy(last)) if last.end == range.start => last.end = range.end,
        _ if range.is_empty() => {}
        _ => pieces.push(Piece::Copy(range)),
    }
}

#[derive(Default)]
pub(super) struct Edits(Vec<(u64, Piece)>);

impl Edits {
    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn blank(&mut self, range: Range<u64>) {
        if !range.is_empty() {
            self.0
                .push((range.start, Piece::Zeros(range.end - range.start)));
        }
    }

    pub fn write(&mut self, at: u64, bytes: &[u8]) {
        self.0.push((at, Piece::Bytes(bytes.to_vec())));
    }

    pub fn pieces(mut self, length: u64) -> Vec<Piece> {
        self.0
            .sort_by_key(|(at, piece)| (*at, matches!(piece, Piece::Zeros(_))));
        let mut pieces = Vec::new();
        let mut done = 0;
        for (at, piece) in self.0 {
            let end = (at + piece.length()).min(length);
            if end <= done {
                continue;
            }
            copy(&mut pieces, done..at.max(done));
            let start = at.max(done);
            pieces.push(match piece {
                Piece::Bytes(bytes) if start == at && end == at + bytes.len() as u64 => {
                    Piece::Bytes(bytes)
                }
                _ => Piece::Zeros(end - start),
            });
            done = end;
        }
        copy(&mut pieces, done..length);
        pieces
    }
}

pub(crate) struct Pieces<R> {
    source: R,
    source_at: u64,
    pieces: Vec<(u64, Piece)>,
    index: usize,
    at: u64,
}

impl<R: Read + Seek> Pieces<R> {
    pub fn new(mut source: R, pieces: Vec<Piece>) -> io::Result<Self> {
        source.rewind()?;
        let mut end = 0;
        let pieces = pieces.into_iter().map(|piece| {
            end += piece.length();
            (end, piece)
        });
        Ok(Self {
            source,
            source_at: 0,
            pieces: pieces.collect(),
            index: 0,
            at: 0,
        })
    }
}

impl<R: Read + Seek> Read for Pieces<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self
            .pieces
            .get(self.index)
            .is_some_and(|(end, _)| *end <= self.at)
        {
            self.index += 1;
        }
        let Some((end, piece)) = self.pieces.get(self.index) else {
            return Ok(0);
        };
        let left = end - self.at;
        let done = piece.length() - left;
        let length = usize::try_from(left).map_or(buffer.len(), |left| left.min(buffer.len()));
        let buffer = &mut buffer[..length];
        let read = match piece {
            Piece::Copy(range) => {
                let start = range.start + done;
                if self.source_at != start {
                    self.source.seek(SeekFrom::Start(start))?;
                }
                let read = self.source.read(buffer)?;
                self.source_at = start + read as u64;
                read
            }
            Piece::Zeros(_) => {
                buffer.fill(0);
                length
            }
            Piece::Bytes(bytes) => {
                buffer.copy_from_slice(&bytes[done as usize..][..length]);
                length
            }
        };
        self.at += read as u64;
        Ok(read)
    }
}

impl<R: Read + Seek> Seek for Pieces<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let length = self.pieces.last().map_or(0, |(end, _)| *end);
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(distance) => length.checked_add_signed(distance),
            SeekFrom::Current(distance) => self.at.checked_add_signed(distance),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        self.index = self.pieces.partition_point(|(end, _)| *end <= self.at);
        Ok(self.at)
    }
}
