use std::io::{self, Read, Seek};

use super::{
    exif,
    found::{Found, MOST_TEXT},
    input::Input,
    pieces::{Piece, copy},
    rummage,
};

const HEADER: u64 = 12;
const EXTENDED_LENGTH: u64 = 10;
const EXIF_FLAG: u8 = 0x08;
const XMP_FLAG: u8 = 0x04;

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    found: &mut Found,
) -> io::Result<Vec<Piece>> {
    let mut extended = None;
    let mut body = Vec::new();
    input.seek(HEADER)?;
    while input.at() + 8 <= input.length() {
        let start = input.at();
        let kind: [u8; 4] = input.array()?;
        let length = u64::from(u32::from_le_bytes(input.array()?));
        let data = start + 8..(start + 8 + length).min(input.length());
        let end = data.end.next_multiple_of(2).min(input.length());
        match &kind {
            b"VP8X" if data.end - data.start == EXTENDED_LENGTH => {
                extended = Some(input.bytes(data, EXTENDED_LENGTH)?);
            }
            b"EXIF" => found.exif(&input.bytes(data, MOST_TEXT)?),
            b"XMP " => found.xmp(&input.bytes(data, MOST_TEXT)?),
            b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP" => {
                copy(&mut body, start..end);
            }
            _ => rummage(input, data, found)?,
        }
        input.seek(end)?;
    }
    let mut pieces = Vec::new();
    if let Some(mut data) = extended {
        let orientation = found.orientation.filter(|orientation| *orientation != 1);
        data[0] &= !(EXIF_FLAG | XMP_FLAG);
        if let Some(orientation) = orientation {
            data[0] |= EXIF_FLAG;
            body.push(Piece::Bytes(chunk(
                b"EXIF",
                &exif::only_orientation(orientation),
            )));
        }
        pieces.push(Piece::Bytes(chunk(b"VP8X", &data)));
    }
    pieces.extend(body);
    let length: u64 = pieces.iter().map(Piece::length).sum();
    let mut header = b"RIFF".to_vec();
    header.extend((length as u32 + 4).to_le_bytes());
    header.extend(b"WEBP");
    pieces.insert(0, Piece::Bytes(header));
    Ok(pieces)
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = kind.to_vec();
    chunk.extend((data.len() as u32).to_le_bytes());
    chunk.extend(data);
    chunk
}
