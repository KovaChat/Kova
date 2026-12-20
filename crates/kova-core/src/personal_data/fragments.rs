use std::io::{self, Read, Seek};

use super::{
    boxes::{Node, children},
    input::{Input, broken},
    pieces::Edits,
    tracks::{Tracks, numbers},
};

const FLAGS: u32 = 0x00ff_ffff;
const HAS_BASE: u32 = 0x1;
const HAS_DESCRIPTION: u32 = 0x2;
const HAS_DURATION: u32 = 0x8;
const HAS_SIZE: u32 = 0x10;
const BASE_IS_FRAGMENT: u32 = 0x2_0000;
const HAS_OFFSET: u32 = 0x1;
const HAS_FIRST_FLAGS: u32 = 0x4;
const EACH_DURATION: u32 = 0x100;
const EACH_SIZE: u32 = 0x200;
const EACH_FIELD: u32 = 0xf00;

pub(super) fn defaults<R: Read + Seek>(
    input: &mut Input<R>,
    extends: &Node,
    tracks: &mut Tracks,
) -> io::Result<()> {
    for node in children(input, extends.data.clone(), &mut Edits::default(), None)? {
        if &node.kind != b"trex" {
            continue;
        }
        input.seek(node.data.start)?;
        let [_, id, _, _, size]: [u32; 5] = [
            input.u32()?,
            input.u32()?,
            input.u32()?,
            input.u32()?,
            input.u32()?,
        ];
        tracks.sample_sizes.insert(id, size);
        if let Some(track) = tracks.checked.iter_mut().find(|track| track.id == id) {
            track.boxes.push(node);
        }
    }
    Ok(())
}

pub(super) fn scan<R: Read + Seek>(
    input: &mut Input<R>,
    fragment: &Node,
    tracks: &mut Tracks,
) -> io::Result<()> {
    let mut end = fragment.start;
    let mut removable = true;
    let mut seen = Vec::new();
    for node in children(input, fragment.data.clone(), &mut Edits::default(), None)? {
        if &node.kind != b"traf" {
            continue;
        }
        let mut parts =
            children(input, node.data.clone(), &mut Edits::default(), None)?.into_iter();
        let header = parts
            .find(|part| &part.kind == b"tfhd")
            .ok_or_else(broken)?;
        input.seek(header.data.start)?;
        let flags = input.u32()? & FLAGS;
        let id = input.u32()?;
        let track = tracks.checked.iter().position(|track| track.id == id);
        let base = if flags & HAS_BASE != 0 {
            input.u64()?
        } else if flags & BASE_IS_FRAGMENT != 0 {
            fragment.start
        } else {
            // The place of this data depends on the part before it.
            removable &= seen.is_empty();
            end
        };
        for skipped in [HAS_DESCRIPTION, HAS_DURATION] {
            if flags & skipped != 0 {
                input.u32()?;
            }
        }
        let size = if flags & HAS_SIZE != 0 {
            input.u32()?
        } else {
            tracks.sample_sizes.get(&id).copied().unwrap_or_default()
        };
        end = base;
        for run in parts.filter(|part| &part.kind == b"trun") {
            let (start, length) = samples(input, &run, base, end, size)?;
            end = start.checked_add(length).ok_or_else(broken)?;
            if let Some(track) = track {
                let file = input.length();
                tracks.checked[track]
                    .samples
                    .push(start.min(file)..end.min(file));
            }
        }
        seen.push((track, node));
    }
    if removable {
        for (track, node) in seen {
            if let Some(track) = track {
                tracks.checked[track].boxes.push(node);
            }
        }
    }
    Ok(())
}

fn samples<R: Read + Seek>(
    input: &mut Input<R>,
    run: &Node,
    base: u64,
    end: u64,
    size: u32,
) -> io::Result<(u64, u64)> {
    input.seek(run.data.start)?;
    let flags = input.u32()? & FLAGS;
    let count = input.u32()?;
    let start = if flags & HAS_OFFSET != 0 {
        let offset = i32::from_be_bytes(input.array()?);
        base.checked_add_signed(offset.into()).ok_or_else(broken)?
    } else {
        end
    };
    if flags & HAS_FIRST_FLAGS != 0 {
        input.u32()?;
    }
    if flags & EACH_SIZE == 0 {
        return Ok((start, u64::from(count) * u64::from(size)));
    }
    let fields = (flags & EACH_FIELD).count_ones() as usize;
    let table = input.at()..run.data.end;
    let sizes = numbers(input, table)?
        .into_iter()
        .skip(usize::from(flags & EACH_DURATION != 0))
        .step_by(fields)
        .take(count as usize)
        .map(u64::from);
    Ok((start, sizes.sum()))
}
