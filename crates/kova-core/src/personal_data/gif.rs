use std::io::{self, Read, Seek};

use super::{
    found::Found,
    input::{Input, broken},
    pieces::{Piece, copy},
    rummage,
};

const SCREEN_END: u64 = 13;
const PICTURE_HEADER: u64 = 9;
const PICTURE: u8 = 0x2c;
const TRAILER: u8 = 0x3b;
const APPLICATION: u8 = 0xff;
const COMMENT: u8 = 0xfe;
const DRAWING: [&[u8; 11]; 3] = [b"NETSCAPE2.0", b"ANIMEXTS1.0", b"ICCRGBG1012"];
const XMP: &[u8; 11] = b"XMP DataXMP";
const MOST_XMP: u64 = 16 * 1024 * 1024;

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    found: &mut Found,
) -> io::Result<Vec<Piece>> {
    let mut pieces = Vec::new();
    input.seek(SCREEN_END - 3)?;
    let colors = color_table(input.byte()?);
    let mut start = SCREEN_END + colors;
    copy(&mut pieces, 0..start);
    loop {
        match block(input, start, found) {
            Ok(Some((end, keep))) => {
                if keep {
                    copy(&mut pieces, start..end);
                }
                start = end;
            }
            Ok(None) => {
                copy(&mut pieces, start..start + 1);
                rummage(input, start + 1..input.length(), found)?;
                return Ok(pieces);
            }
            Err(_) if start > SCREEN_END + colors => {
                input.seek(start)?;
                if input.byte().is_ok_and(|kind| kind == PICTURE) {
                    copy(&mut pieces, start..input.length());
                }
                pieces.push(Piece::Bytes(vec![TRAILER]));
                return Ok(pieces);
            }
            Err(error) => return Err(error),
        }
    }
}

fn block<R: Read + Seek>(
    input: &mut Input<R>,
    start: u64,
    found: &mut Found,
) -> io::Result<Option<(u64, bool)>> {
    input.seek(start)?;
    let keep = match input.byte()? {
        TRAILER => return Ok(None),
        PICTURE => {
            input.seek(start + PICTURE_HEADER)?;
            let colors = color_table(input.byte()?);
            input.seek(start + PICTURE_HEADER + colors + 2)?;
            true
        }
        0x21 => match input.byte()? {
            APPLICATION => {
                input.byte()?;
                let name: [u8; 11] = input.array()?;
                if &name == XMP {
                    let data = input.at();
                    sub_blocks(input)?;
                    let end = input.at();
                    found.xmp(&input.bytes(data..end, MOST_XMP)?);
                    return Ok(Some((end, false)));
                }
                DRAWING.contains(&&name)
            }
            kind => kind != COMMENT,
        },
        _ => return Err(broken()),
    };
    sub_blocks(input)?;
    Ok(Some((input.at(), keep)))
}

fn color_table(flags: u8) -> u64 {
    if flags & 0x80 == 0 {
        0
    } else {
        3 << ((flags & 7) + 1)
    }
}

fn sub_blocks<R: Read + Seek>(input: &mut Input<R>) -> io::Result<()> {
    loop {
        let length = u64::from(input.byte()?);
        if length == 0 {
            return Ok(());
        }
        input.seek(input.at() + length)?;
    }
}
