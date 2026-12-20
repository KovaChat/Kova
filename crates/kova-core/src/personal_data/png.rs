use std::io::{self, Read, Seek};

use flate2::Crc;

use super::{
    exif,
    found::{Found, MOST_TEXT, inflated, says_something},
    input::{Input, broken},
    pieces::{Piece, copy},
    rummage,
};

pub(super) const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const HEADER_END: u64 = 33;
const CHUNK_OVERHEAD: u64 = 12;
const DRAWING: [&[u8; 4]; 16] = [
    b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"cICP", b"mDCV", b"cLLI", b"bKGD", b"hIST",
    b"tRNS", b"pHYs", b"sPLT", b"acTL", b"fcTL", b"fdAT",
];
const PEOPLE: [&[u8]; 3] = [b"author", b"artist", b"copyright"];
const RAW_PROFILE: &[u8] = b"raw profile type ";
const XMP: &[u8] = b"xml:com.adobe.xmp";

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    found: &mut Found,
) -> io::Result<Vec<Piece>> {
    let mut body = Vec::new();
    let mut pictured = false;
    input.seek(HEADER_END)?;
    while input.at() + CHUNK_OVERHEAD <= input.length() {
        let start = input.at();
        let length = u64::from(input.u32()?);
        let kind: [u8; 4] = input.array()?;
        let end = start + CHUNK_OVERHEAD + length;
        if end > input.length() && !pictured {
            return Err(broken());
        }
        let end = end.min(input.length());
        let data = start + 8..(end - 4).max(start + 8);
        match &kind {
            b"eXIf" => found.exif(&input.bytes(data, MOST_TEXT)?),
            b"tEXt" | b"zTXt" | b"iTXt" => text(&kind, &input.bytes(data, MOST_TEXT)?, found)?,
            _ if kind[0].is_ascii_uppercase() || DRAWING.contains(&&kind) => {
                pictured |= &kind == b"IDAT";
                copy(&mut body, start..end);
            }
            _ => {}
        }
        input.seek(end)?;
        if &kind == b"IEND" {
            rummage(input, end..input.length(), found)?;
            break;
        }
    }
    let mut pieces = vec![Piece::Copy(0..HEADER_END)];
    if let Some(orientation) = found.orientation.filter(|orientation| *orientation != 1) {
        pieces.push(Piece::Bytes(chunk(
            b"eXIf",
            &exif::only_orientation(orientation),
        )));
    }
    pieces.extend(body);
    Ok(pieces)
}

fn text(kind: &[u8; 4], data: &[u8], found: &mut Found) -> io::Result<()> {
    let mut parts = data.splitn(2, |byte| *byte == 0);
    let name = parts.next().unwrap_or_default().to_ascii_lowercase();
    let value = parts.next().unwrap_or_default();
    let value = match (kind, value) {
        (b"zTXt", [_, packed @ ..]) => inflated(packed),
        (b"iTXt", [packed, _, rest @ ..]) => {
            let text = rest.splitn(3, |byte| *byte == 0).nth(2).unwrap_or_default();
            if *packed == 1 {
                inflated(text)
            } else {
                text.to_vec()
            }
        }
        (_, value) => value.to_vec(),
    };
    found.spend(value.len() as u64)?;
    if name == XMP {
        found.xmp(&value);
    } else if name.starts_with(RAW_PROFILE) {
        found.raw_profile(&value);
    } else if PEOPLE.contains(&&*name) {
        found.identity |= says_something(&value);
    }
    Ok(())
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut crc = Crc::new();
    crc.update(kind);
    crc.update(data);
    let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
    chunk.extend(kind);
    chunk.extend(data);
    chunk.extend(crc.sum().to_be_bytes());
    chunk
}
