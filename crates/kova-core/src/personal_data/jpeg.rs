use std::io::{self, Read, Seek};

use super::{
    exif,
    found::{Found, MOST_TEXT},
    input::{Input, broken},
    pieces::{Piece, copy},
    rummage,
};

const START: [u8; 2] = [0xff, 0xd8];
const END: [u8; 2] = [0xff, 0xd9];
const EXIF: &[u8] = b"Exif\0";
const XMP: [&[u8]; 2] = [
    b"http://ns.adobe.com/xap/1.0/\0",
    b"http://ns.adobe.com/xmp/extension/\0",
];
const XMP_EXTENSION_HEADER: usize = 40;
const COLOR_PROFILE: &[u8] = b"ICC_PROFILE\0";
const JFIF: &[u8] = b"JFIF\0";
const JFIF_WITHOUT_THUMBNAIL: usize = 12;
const LONGEST_SEGMENT: u64 = 0xffff;

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    found: &mut Found,
) -> io::Result<Vec<Piece>> {
    let mut head = START.to_vec();
    let mut body = Vec::new();
    let mut xmp = Vec::new();
    let mut pictured = false;
    input.seek(START.len() as u64)?;
    loop {
        let (marker, start) = match marker(input) {
            Ok(next) => next,
            Err(_) if pictured => break,
            Err(error) => return Err(error),
        };
        if marker == END[1] {
            let rest = input.at()..input.length();
            rummage(input, rest, found)?;
            break;
        }
        let length = u64::from(u16::from_be_bytes(input.array()?));
        let data = start + 4..start + 2 + length;
        if length < 2 || data.end > input.length() {
            return Err(broken());
        }
        match marker {
            0xe0..=0xef | 0xfe => {
                let bytes = input.bytes(data.clone(), LONGEST_SEGMENT)?;
                match marker {
                    0xe0 if bytes.starts_with(JFIF) && bytes.len() >= JFIF_WITHOUT_THUMBNAIL => {
                        head.extend([0xff, 0xe0, 0, 16]);
                        head.extend(&bytes[..JFIF_WITHOUT_THUMBNAIL]);
                        head.extend([0, 0]);
                    }
                    0xe1 if bytes.starts_with(EXIF) => found.exif(&bytes),
                    0xe1 if (xmp.len() as u64) < MOST_TEXT => {
                        if let Some(text) = bytes.strip_prefix(XMP[0]) {
                            xmp.extend(text);
                        } else if let Some(text) = bytes.strip_prefix(XMP[1]) {
                            xmp.extend(text.get(XMP_EXTENSION_HEADER..).unwrap_or_default());
                        }
                    }
                    0xe2 if bytes.starts_with(COLOR_PROFILE) => copy(&mut body, start..data.end),
                    0xed => found.photoshop(&bytes),
                    0xee => copy(&mut body, start..data.end),
                    _ => {}
                }
            }
            _ => {
                pictured |= marker == 0xda;
                copy(&mut body, start..data.end);
                input.seek(data.end)?;
            }
        }
        if marker == 0xda {
            let end = entropy_end(input)?;
            copy(&mut body, data.end..end);
            input.seek(end)?;
        }
    }
    found.xmp(&xmp);
    if let Some(orientation) = found.orientation.filter(|orientation| *orientation != 1) {
        let exif = [b"Exif\0\0".as_slice(), &exif::only_orientation(orientation)].concat();
        head.extend([0xff, 0xe1, 0, exif.len() as u8 + 2]);
        head.extend(exif);
    }
    let mut pieces = vec![Piece::Bytes(head)];
    pieces.extend(body);
    pieces.push(Piece::Bytes(END.to_vec()));
    Ok(pieces)
}

fn marker<R: Read + Seek>(input: &mut Input<R>) -> io::Result<(u8, u64)> {
    loop {
        while input.byte()? != 0xff {}
        let mut marker = input.byte()?;
        while marker == 0xff {
            marker = input.byte()?;
        }
        if !matches!(marker, 0 | 1 | 0xd0..=0xd8) {
            return Ok((marker, input.at() - 2));
        }
    }
}

fn entropy_end<R: Read + Seek>(input: &mut Input<R>) -> io::Result<u64> {
    let mut last = 0;
    while input.at() < input.length() {
        let byte = input.byte()?;
        if last == 0xff && !matches!(byte, 0 | 0xd0..=0xd7 | 0xff) {
            return Ok(input.at() - 2);
        }
        last = byte;
    }
    Ok(input.length())
}
