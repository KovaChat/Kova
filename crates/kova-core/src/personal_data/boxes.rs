use std::{
    io::{self, Read, Seek},
    ops::Range,
};

use super::{
    found::{Found, MOST_TEXT},
    fragments,
    input::{Input, broken},
    items, movie,
    pieces::Edits,
    rummage,
    tracks::{self, Tracks},
};

const MOST_BOXES: usize = 200_000;
const XMP_ID: [u8; 16] = [
    0xbe, 0x7a, 0xcf, 0xcb, 0x97, 0xa9, 0x42, 0xe8, 0x9c, 0x71, 0x99, 0x94, 0x91, 0xe3, 0xaf, 0xac,
];
const RAW_PHOTO: &[u8; 4] = b"crx ";
const FIRST: [&[u8; 4]; 7] = [
    b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip", b"pnot",
];
const FREE: &[u8; 4] = b"free";

pub(super) struct Node {
    pub kind: [u8; 4],
    pub start: u64,
    pub data: Range<u64>,
}

impl Node {
    pub fn blank(&self, edits: &mut Edits) {
        edits.write(self.start + 4, FREE);
        edits.blank(self.data.clone());
    }
}

pub(super) fn are_here(start: &[u8]) -> bool {
    start
        .get(4..8)
        .is_some_and(|kind| FIRST.iter().any(|first| kind == *first))
        && start.get(8..12) != Some(RAW_PHOTO)
}

pub(super) fn scan<R: Read + Seek>(input: &mut Input<R>, found: &mut Found) -> io::Result<Edits> {
    let mut edits = Edits::default();
    let mut tracks = Tracks::default();
    let mut fragments = Vec::new();
    let whole = 0..input.length();
    for node in children(input, whole, &mut edits, Some(found))? {
        match &node.kind {
            b"moov" => movie::scan(input, &node, &mut edits, found, &mut tracks)?,
            b"moof" => fragments.push(node),
            b"meta" if items::are_in(input, &node)? => {
                items::scan(input, &node, &mut edits, found)?;
            }
            b"ftyp" | b"styp" | b"mdat" | b"mfra" | b"sidx" | b"ssix" | b"imda" | b"wide" => {}
            _ => {
                look_into(input, &node, found)?;
                node.blank(&mut edits);
            }
        }
    }
    for fragment in &fragments {
        fragments::scan(input, fragment, &mut tracks)?;
    }
    tracks::clean(input, tracks.checked, &mut edits, found)?;
    Ok(edits)
}

pub(super) fn children<R: Read + Seek>(
    input: &mut Input<R>,
    range: Range<u64>,
    edits: &mut Edits,
    mut found: Option<&mut Found>,
) -> io::Result<Vec<Node>> {
    let mut nodes = Vec::new();
    let mut start = range.start;
    while start < range.end {
        let Some(node) = node(input, start, range.end)? else {
            if let Some(found) = found.as_deref_mut() {
                rummage(input, start..range.end, found)?;
            }
            edits.blank(start..range.end);
            break;
        };
        start = node.data.end;
        nodes.push(node);
        if nodes.len() + edits.count() > MOST_BOXES {
            return Err(broken());
        }
    }
    Ok(nodes)
}

pub(super) fn child<R: Read + Seek>(
    input: &mut Input<R>,
    range: Range<u64>,
    kind: &[u8; 4],
) -> io::Result<Option<Node>> {
    let nodes = children(input, range, &mut Edits::default(), None)?;
    Ok(nodes.into_iter().find(|node| &node.kind == kind))
}

fn node<R: Read + Seek>(input: &mut Input<R>, start: u64, end: u64) -> io::Result<Option<Node>> {
    if end - start < 8 {
        return Ok(None);
    }
    input.seek(start)?;
    let short = input.u32()?;
    let kind = input.array()?;
    let length = match short {
        0 => end - start,
        1 if end - start >= 16 => input.u64()?,
        length => u64::from(length),
    };
    let data = input.at();
    if length < data - start {
        return Ok(None);
    }
    let end = start.saturating_add(length).min(end);
    Ok(Some(Node {
        kind,
        start,
        data: data..end,
    }))
}

pub(super) fn look_into<R: Read + Seek>(
    input: &mut Input<R>,
    node: &Node,
    found: &mut Found,
) -> io::Result<()> {
    let data = node.data.clone();
    if &node.kind == b"uuid" && data.end - data.start > XMP_ID.len() as u64 {
        input.seek(data.start)?;
        if input.array()? == XMP_ID {
            let text = input.bytes(data.start + XMP_ID.len() as u64..data.end, MOST_TEXT)?;
            found.xmp(&text);
            return Ok(());
        }
    }
    rummage(input, data, found)
}
