use std::{
    io::{self, Read, Seek},
    ops::Range,
};

use super::{
    boxes::{Node, child, children},
    exif,
    found::{Found, MOST_TEXT},
    input::{Input, broken},
    pieces::Edits,
};

const VERSION_BYTES: u64 = 4;
const HANDLER_AT: u64 = 8;
const MOST_TABLE: u64 = 16 * 1024 * 1024;
const PERSONAL_PROPERTIES: [&[u8; 4]; 4] = [b"udes", b"altt", b"crtt", b"mdft"];

struct Cursor<'a>(&'a [u8]);

impl Cursor<'_> {
    fn number(&mut self, bytes: usize) -> io::Result<u64> {
        let (value, rest) = self.0.split_at_checked(bytes).ok_or_else(broken)?;
        self.0 = rest;
        Ok(value
            .iter()
            .fold(0, |sum, byte| sum << 8 | u64::from(*byte)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Exif,
    Text,
}

pub(super) fn are_in<R: Read + Seek>(input: &mut Input<R>, node: &Node) -> io::Result<bool> {
    let inner = node.data.start + VERSION_BYTES..node.data.end;
    let Some(handler) = child(input, inner, b"hdlr")? else {
        return Ok(false);
    };
    input.seek(handler.data.start + HANDLER_AT)?;
    Ok(&input.array()? == b"pict")
}

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    node: &Node,
    edits: &mut Edits,
    found: &mut Found,
) -> io::Result<()> {
    let inner = node.data.start + VERSION_BYTES..node.data.end;
    let mut kinds = Vec::new();
    let mut places = None;
    let mut inline = None;
    for node in children(input, inner, edits, Some(found))? {
        match &node.kind {
            b"iinf" => kinds = personal_items(input, &node)?,
            b"iloc" => places = Some(node),
            b"idat" => inline = Some(node.data),
            b"iprp" => {
                if let Some(properties) = child(input, node.data, b"ipco")? {
                    for property in children(input, properties.data, edits, Some(found))? {
                        if PERSONAL_PROPERTIES.contains(&&property.kind) {
                            property.blank(edits);
                        }
                    }
                }
            }
            b"free" | b"skip" | b"uuid" | b"udta" => {
                super::boxes::look_into(input, &node, found)?;
                node.blank(edits);
            }
            _ => {}
        }
    }
    if kinds.is_empty() {
        return Ok(());
    }
    let table = input.bytes(places.ok_or_else(broken)?.data, MOST_TABLE)?;
    for (kind, parts) in extents(&table, &kinds, inline)? {
        let mut bytes = Vec::new();
        for part in &parts {
            let left = MOST_TEXT - bytes.len() as u64;
            found.spend(part.end - part.start)?;
            bytes.extend(input.bytes(part.clone(), left)?);
            edits.blank(part.clone());
        }
        if kind == Kind::Text {
            found.xmp(&bytes);
            continue;
        }
        let offset = bytes
            .first_chunk()
            .map_or(0, |offset| u32::from_be_bytes(*offset) as usize);
        let tiff = offset
            .checked_add(4)
            .and_then(|start| bytes.get(start..))
            .ok_or_else(broken)?;
        found.exif(tiff);
        let mut replacement = vec![0; 4];
        replacement.extend(exif::only_orientation(found.orientation.unwrap_or(1)));
        if let [part] = &parts[..]
            && part.end - part.start >= replacement.len() as u64
        {
            edits.write(part.start, &replacement);
        }
    }
    Ok(())
}

fn personal_items<R: Read + Seek>(
    input: &mut Input<R>,
    node: &Node,
) -> io::Result<Vec<(u64, Kind)>> {
    input.seek(node.data.start)?;
    let version = input.byte()?;
    let count_bytes = if version == 0 { 2 } else { 4 };
    let entries = node.data.start + VERSION_BYTES + count_bytes..node.data.end;
    let mut items = Vec::new();
    for entry in children(input, entries, &mut Edits::default(), None)? {
        if &entry.kind != b"infe" {
            continue;
        }
        input.seek(entry.data.start)?;
        let version = input.u32()? >> 24;
        let id = match version {
            2 => u64::from(u16::from_be_bytes(input.array()?)),
            3 => u64::from(input.u32()?),
            _ => continue,
        };
        let _protection: [u8; 2] = input.array()?;
        match &input.array()? {
            b"Exif" => items.push((id, Kind::Exif)),
            b"mime" | b"uri " => items.push((id, Kind::Text)),
            _ => {}
        }
    }
    Ok(items)
}

fn extents(
    table: &[u8],
    wanted: &[(u64, Kind)],
    inline: Option<Range<u64>>,
) -> io::Result<Vec<(Kind, Vec<Range<u64>>)>> {
    let mut table = Cursor(table);
    let version = table.number(1)?;
    table.number(3)?;
    let sizes = table.number(2)? as usize;
    let [offset_bytes, length_bytes, base_bytes, index_bytes] =
        [12, 8, 4, 0].map(|shift| sizes >> shift & 0xf);
    let index_bytes = if version == 0 { 0 } else { index_bytes };
    let id_bytes = if version < 2 { 2 } else { 4 };
    if [offset_bytes, length_bytes, base_bytes, index_bytes]
        .iter()
        .any(|size| ![0, 4, 8].contains(size))
    {
        return Err(broken());
    }
    let mut items = Vec::new();
    for _ in 0..table.number(id_bytes)? {
        let id = table.number(id_bytes)?;
        let method = if version == 0 {
            0
        } else {
            table.number(2)? & 0xf
        };
        table.number(2)?;
        let base = table.number(base_bytes)?;
        let count = table.number(2)?;
        let kind = wanted
            .iter()
            .find(|(wanted, _)| *wanted == id)
            .map(|(_, kind)| *kind);
        let mut parts = Vec::new();
        for _ in 0..count {
            table.number(index_bytes)?;
            let offset = table.number(offset_bytes)?;
            let length = table.number(length_bytes)?;
            if kind.is_none() {
                continue;
            }
            let area = match method {
                0 => 0..u64::MAX,
                1 => inline.clone().ok_or_else(broken)?,
                _ => return Err(broken()),
            };
            let start = area
                .start
                .checked_add(base)
                .and_then(|start| start.checked_add(offset));
            let end = start.and_then(|start| start.checked_add(length));
            match (start, end) {
                (Some(start), Some(end)) if length > 0 && end <= area.end => parts.push(start..end),
                _ => return Err(broken()),
            }
        }
        items.extend(kind.map(|kind| (kind, parts)));
    }
    if wanted.len() > items.len() {
        return Err(broken());
    }
    Ok(items)
}
