use std::io::{self, Read, Seek};

use super::{
    found::{Found, says_something},
    input::{Input, broken},
};

const LITTLE: [u8; 4] = *b"II*\0";
const BIG: [u8; 4] = *b"MM\0*";
const TYPE_SIZES: [u64; 13] = [0, 1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8];
const ENTRY_BYTES: u64 = 12;
const LONGEST_VALUE: u64 = 1024;
const MOST_XMP: u64 = 16 * 1024 * 1024;
const ORIENTATION: u16 = 0x0112;
const XMP: u16 = 0x02bc;
const EXIF_DIRECTORY: u16 = 0x8769;
const GPS_DIRECTORY: u16 = 0x8825;
const PEOPLE: [u16; 7] = [
    0x013b, // Artist
    0x8298, // Copyright
    0x9c9d, // XPAuthor
    0xa420, // ImageUniqueID
    0xa430, // CameraOwnerName
    0xa431, // BodySerialNumber
    0xa435, // LensSerialNumber
];
const POSITIONS: [u16; 4] = [2, 4, 0x14, 0x16];
const AREA: u16 = 0x1c;
const AREA_ENCODING: usize = 8;

struct Entry {
    tag: u16,
    at: u64,
    length: u64,
}

pub(super) fn is_tiff(bytes: &[u8]) -> bool {
    bytes.starts_with(&LITTLE) || bytes.starts_with(&BIG)
}

pub(super) fn read<R: Read + Seek>(input: &mut Input<R>, found: &mut Found) -> io::Result<()> {
    let little = match input.array()? {
        LITTLE => true,
        BIG => false,
        _ => return Err(broken()),
    };
    let first = long(input, little)?;
    let mut inner = Vec::new();
    for entry in entries(input, first, little)? {
        match entry.tag {
            ORIENTATION => {
                input.seek(entry.at)?;
                found.orientation = u8::try_from(short(input, little)?)
                    .ok()
                    .filter(|orientation| (1..=8).contains(orientation));
            }
            XMP => {
                if let Ok(text) = input.bytes(entry.at..entry.at + entry.length, MOST_XMP) {
                    found.xmp(&text);
                }
            }
            EXIF_DIRECTORY | GPS_DIRECTORY => {
                input.seek(entry.at)?;
                inner.push((entry.tag, long(input, little)?));
            }
            tag => found.identity |= PEOPLE.contains(&tag) && is_filled(input, &entry),
        }
    }
    for (tag, at) in inner {
        for entry in entries(input, at, little).unwrap_or_default() {
            if tag == EXIF_DIRECTORY {
                found.identity |= PEOPLE.contains(&entry.tag) && is_filled(input, &entry);
            } else if POSITIONS.contains(&entry.tag) {
                found.location |= is_position(input, &entry);
            } else if entry.tag == AREA {
                found.location |= value(input, &entry)
                    .is_some_and(|area| says_something(area.get(AREA_ENCODING..).unwrap_or(&[])));
            }
        }
    }
    Ok(())
}

pub(super) fn only_orientation(orientation: u8) -> Vec<u8> {
    let mut exif = BIG.to_vec();
    exif.extend([0, 0, 0, 8, 0, 1]);
    exif.extend(ORIENTATION.to_be_bytes());
    exif.extend([0, 3, 0, 0, 0, 1, 0, orientation, 0, 0, 0, 0, 0, 0]);
    exif
}

fn entries<R: Read + Seek>(input: &mut Input<R>, at: u32, little: bool) -> io::Result<Vec<Entry>> {
    input.seek(u64::from(at))?;
    let count = short(input, little)?;
    let mut entries = Vec::new();
    for _ in 0..count {
        let start = input.at();
        let tag = short(input, little)?;
        let size = TYPE_SIZES
            .get(usize::from(short(input, little)?))
            .copied()
            .unwrap_or_default();
        let length = size * u64::from(long(input, little)?);
        let inline = input.at();
        let at = if length > 4 {
            u64::from(long(input, little)?)
        } else {
            inline
        };
        entries.push(Entry { tag, at, length });
        input.seek(start + ENTRY_BYTES)?;
    }
    Ok(entries)
}

fn value<R: Read + Seek>(input: &mut Input<R>, entry: &Entry) -> Option<Vec<u8>> {
    let length = entry.length.min(LONGEST_VALUE);
    input.bytes(entry.at..entry.at + length, length).ok()
}

fn is_filled<R: Read + Seek>(input: &mut Input<R>, entry: &Entry) -> bool {
    value(input, entry).is_some_and(|value| says_something(&value))
}

fn is_position<R: Read + Seek>(input: &mut Input<R>, entry: &Entry) -> bool {
    value(input, entry).is_some_and(|value| {
        value.as_chunks::<8>().0.iter().any(|fraction| {
            let (top, bottom) = fraction.split_at(4);
            top != [0; 4] && bottom != [0; 4]
        })
    })
}

fn short<R: Read + Seek>(input: &mut Input<R>, little: bool) -> io::Result<u16> {
    let bytes = input.array()?;
    Ok(if little {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    })
}

fn long<R: Read + Seek>(input: &mut Input<R>, little: bool) -> io::Result<u32> {
    let bytes = input.array()?;
    Ok(if little {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    })
}
