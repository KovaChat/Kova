use std::io::{self, Read, Seek};

use super::{
    boxes::{Node, child, children, look_into},
    found::{Found, MOST_TEXT, says_something},
    fragments,
    input::{Input, broken, holds},
    pieces::Edits,
    tracks::{self, Track, Tracks},
};

const VERSION_BYTES: u64 = 4;
const MOST_TABLE: u64 = 64 * 1024 * 1024;
const MOST_TRACKS: usize = 1000;
const LONGEST_VALUE: u64 = 1024;
const SPHERICAL_ID: [u8; 16] = [
    0xff, 0xcc, 0x82, 0x63, 0xf8, 0x55, 0x4a, 0x93, 0x88, 0x14, 0x58, 0x7a, 0x02, 0x52, 0x1f, 0xdd,
];
const PLACES: [&[u8; 4]; 2] = [b"\xa9xyz", b"loci"];
const PEOPLE: [&[u8; 4]; 7] = [
    b"auth", b"\xa9aut", b"cprt", b"CAME", b"apID", b"ownr", b"\xa9own",
];
const KEY_PLACE: &[u8] = b"location";
const KEY_PEOPLE: [&[u8]; 5] = [b"author", b"artist", b"owner", b"serial", b"copyright"];

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    movie: &Node,
    edits: &mut Edits,
    found: &mut Found,
    tracks: &mut Tracks,
) -> io::Result<()> {
    let nodes = children(input, movie.data.clone(), edits, Some(found))?;
    let mut inside = Vec::new();
    for node in nodes.iter().filter(|node| &node.kind == b"trak") {
        inside.push((node, tracks::handler(input, node)?));
    }
    let video = inside
        .iter()
        .any(|(_, handler)| handler.is_some_and(|handler| &handler == b"vide"));
    for (node, handler) in inside {
        let parts = children(input, node.data.clone(), edits, Some(found))?;
        describe(input, &parts, video, edits, found)?;
        tracks
            .checked
            .extend(Track::read(input, node, handler, found)?);
        if tracks.checked.len() > MOST_TRACKS {
            return Err(broken());
        }
    }
    if let Some(extends) = nodes.iter().find(|node| &node.kind == b"mvex") {
        fragments::defaults(input, extends, tracks)?;
    }
    describe(input, &nodes, video, edits, found)
}

fn describe<R: Read + Seek>(
    input: &mut Input<R>,
    nodes: &[Node],
    video: bool,
    edits: &mut Edits,
    found: &mut Found,
) -> io::Result<()> {
    for node in nodes {
        match &node.kind {
            b"mvhd" | b"tkhd" => forget_dates(input, node, edits)?,
            b"mdia" => {
                if let Some(header) = child(input, node.data.clone(), b"mdhd")? {
                    forget_dates(input, &header, edits)?;
                }
            }
            b"udta" => {
                for entry in children(input, node.data.clone(), edits, Some(found))? {
                    if user_data(input, &entry, video, edits, found)? {
                        entry.blank(edits);
                    }
                }
                if video {
                    edits.blank(node.data.clone());
                }
            }
            b"meta" => {
                if tags(input, node, video, edits, found)? {
                    node.blank(edits);
                }
            }
            b"uuid" if is_spherical(input, node)? => {}
            b"uuid" | b"free" | b"skip" => {
                look_into(input, node, found)?;
                node.blank(edits);
            }
            _ => {}
        }
    }
    Ok(())
}

fn user_data<R: Read + Seek>(
    input: &mut Input<R>,
    entry: &Node,
    video: bool,
    edits: &mut Edits,
    found: &mut Found,
) -> io::Result<bool> {
    if &entry.kind == b"meta" {
        return tags(input, entry, video, edits, found);
    }
    if &entry.kind == b"XMP_" {
        found.xmp(&input.bytes(entry.data.clone(), MOST_TEXT)?);
        return Ok(true);
    }
    let end = entry.data.end.min(entry.data.start + LONGEST_VALUE);
    let filled = says_something(&input.bytes(entry.data.start..end, LONGEST_VALUE)?);
    let place = PLACES.contains(&&entry.kind);
    let person = PEOPLE.contains(&&entry.kind) && (video || &entry.kind != b"cprt");
    found.location |= place && filled;
    found.identity |= person && filled;
    Ok(place || person)
}

fn tags<R: Read + Seek>(
    input: &mut Input<R>,
    node: &Node,
    video: bool,
    edits: &mut Edits,
    found: &mut Found,
) -> io::Result<bool> {
    let data = node.data.clone();
    let first = data.start + 4..(data.start + 8).min(data.end);
    let versioned = first.end < first.start + 4 || input.bytes(first, 4)? != b"hdlr";
    let start = (data.start + if versioned { VERSION_BYTES } else { 0 }).min(data.end);
    let mut personal = video;
    for part in children(input, start..data.end, &mut Edits::default(), Some(found))? {
        match &part.kind {
            b"keys" => {
                personal = true;
                let names = input.bytes(part.data, MOST_TABLE)?.to_ascii_lowercase();
                found.location |= holds(&names, KEY_PLACE);
                found.identity |= KEY_PEOPLE.iter().any(|name| holds(&names, name));
            }
            b"ilst" => {
                for entry in children(input, part.data, &mut Edits::default(), None)? {
                    if user_data(input, &entry, video, &mut Edits::default(), found)? {
                        entry.blank(edits);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(personal)
}

fn forget_dates<R: Read + Seek>(
    input: &mut Input<R>,
    node: &Node,
    edits: &mut Edits,
) -> io::Result<()> {
    input.seek(node.data.start)?;
    let length = if input.byte()? == 1 { 16 } else { 8 };
    let start = node.data.start + VERSION_BYTES;
    edits.blank(start..(start + length).min(node.data.end));
    Ok(())
}

fn is_spherical<R: Read + Seek>(input: &mut Input<R>, node: &Node) -> io::Result<bool> {
    let id = node.data.start..node.data.start + SPHERICAL_ID.len() as u64;
    Ok(id.end <= node.data.end && input.bytes(id, SPHERICAL_ID.len() as u64)? == SPHERICAL_ID)
}
