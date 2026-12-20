use std::{
    collections::HashMap,
    io::{self, Read, Seek},
    ops::Range,
};

use super::{
    boxes::{Node, child, children},
    found::Found,
    input::{Input, broken, holds},
    pieces::Edits,
    positions,
};

const VERSION_BYTES: u64 = 4;
const HANDLER_AT: u64 = 8;
const MOST_TABLE: u64 = 64 * 1024 * 1024;
const SEEN_AND_HEARD: [&[u8; 4]; 3] = [b"vide", b"soun", b"auxv"];
const DATA: [&[u8; 4]; 3] = [b"meta", b"camm", b"gpmd"];
const POSITIONS: [&[u8]; 4] = [b"camm", b"gpmd", b"djmd", b"location"];

#[derive(Default)]
pub(super) struct Tracks {
    pub checked: Vec<Track>,
    pub sample_sizes: HashMap<u32, u32>,
}

pub(super) struct Track {
    pub id: u32,
    pub boxes: Vec<Node>,
    pub samples: Vec<Range<u64>>,
    remove: bool,
}

impl Track {
    pub fn read<R: Read + Seek>(
        input: &mut Input<R>,
        node: &Node,
        handler: Option<[u8; 4]>,
        found: &mut Found,
    ) -> io::Result<Option<Self>> {
        let Some(handler) = handler.filter(|handler| !SEEN_AND_HEARD.contains(&handler)) else {
            return Ok(None);
        };
        let header = child(input, node.data.clone(), b"tkhd")?.ok_or_else(broken)?;
        input.seek(header.data.start)?;
        let dates = if input.byte()? == 1 { 16 } else { 8 };
        input.seek(header.data.start + VERSION_BYTES + dates)?;
        let id = input.u32()?;
        let mut inner = node.data.clone();
        for kind in [b"mdia", b"minf", b"stbl"] {
            inner = child(input, inner, kind)?.ok_or_else(broken)?.data;
        }
        let tables = children(input, inner, &mut Edits::default(), None)?;
        let mut names = Vec::new();
        for table in tables.iter().filter(|table| &table.kind == b"stsd") {
            names.extend(
                input
                    .bytes(table.data.clone(), MOST_TABLE)?
                    .to_ascii_lowercase(),
            );
        }
        let named = POSITIONS.iter().any(|name| holds(&names, name));
        found.location |= named;
        Ok(Some(Self {
            id,
            boxes: vec![Node {
                kind: node.kind,
                start: node.start,
                data: node.data.clone(),
            }],
            samples: samples(input, tables)?,
            remove: named || DATA.contains(&&handler),
        }))
    }
}

pub(super) fn clean<R: Read + Seek>(
    input: &mut Input<R>,
    tracks: Vec<Track>,
    edits: &mut Edits,
    found: &mut Found,
) -> io::Result<()> {
    for track in tracks {
        let known = track.remove && found.location;
        let holds_positions = known
            || positions::are_in(input, &track.samples).inspect_err(|_| found.location = true)?;
        if track.remove || holds_positions {
            found.location |= holds_positions;
            for samples in track.samples {
                edits.blank(samples);
            }
            for node in track.boxes {
                node.blank(edits);
            }
        }
    }
    Ok(())
}

pub(super) fn handler<R: Read + Seek>(
    input: &mut Input<R>,
    track: &Node,
) -> io::Result<Option<[u8; 4]>> {
    let Some(media) = child(input, track.data.clone(), b"mdia")? else {
        return Ok(None);
    };
    let Some(handler) = child(input, media.data, b"hdlr")? else {
        return Ok(None);
    };
    input.seek(handler.data.start + HANDLER_AT)?;
    input.array().map(Some)
}

fn samples<R: Read + Seek>(input: &mut Input<R>, tables: Vec<Node>) -> io::Result<Vec<Range<u64>>> {
    let mut sizes = None;
    let mut runs = Vec::new();
    let mut chunks = Vec::new();
    for node in tables {
        match &node.kind {
            b"stsz" => {
                input.seek(node.data.start + VERSION_BYTES)?;
                let same = input.u32()?;
                let start = input.at() + 4;
                let table = numbers(input, start..node.data.end)?;
                sizes = Some((u64::from(same), table));
            }
            b"stsc" => runs = numbers(input, node.data.start + 8..node.data.end)?,
            b"stco" => {
                let offsets = numbers(input, node.data.start + 8..node.data.end)?;
                chunks = offsets.into_iter().map(u64::from).collect();
            }
            b"co64" => {
                let halves = numbers(input, node.data.start + 8..node.data.end)?;
                chunks = halves
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u64::from(pair[0]) << 32 | u64::from(pair[1]))
                    .collect();
            }
            _ => {}
        }
    }
    if chunks.is_empty() {
        return Ok(Vec::new());
    }
    let (same, table) = sizes.ok_or_else(broken)?;
    let mut sizes = table.into_iter().map(u64::from);
    let mut runs = runs.as_chunks::<3>().0.iter().peekable();
    let mut samples = 0;
    let end = input.length();
    let parts = chunks.into_iter().enumerate().map(|(index, start)| {
        while let Some(run) = runs.next_if(|run| run[0] as usize <= index + 1) {
            samples = run[1];
        }
        let length = if same > 0 {
            same * u64::from(samples)
        } else {
            sizes.by_ref().take(samples as usize).sum()
        };
        start.min(end)..start.saturating_add(length).min(end)
    });
    Ok(parts.collect())
}

pub(super) fn numbers<R: Read + Seek>(
    input: &mut Input<R>,
    range: Range<u64>,
) -> io::Result<Vec<u32>> {
    Ok(input
        .bytes(range, MOST_TABLE)?
        .as_chunks()
        .0
        .iter()
        .map(|bytes| u32::from_be_bytes(*bytes))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::super::{examine, rebuilt, samples::node};

    const PLAIN: &str = "Good evening, it is 10:45.";
    const CAMERA: &str = "[latitude: 48.858093] [longitude: 2.294694]";

    fn header(id: u8) -> Vec<u8> {
        node(b"tkhd", &[&[0; 4], &[0xdd; 8], &[0, 0, 0, id], b"matrix"])
    }

    fn track(id: u8, handler: &[u8; 4], table: &[u8]) -> Vec<u8> {
        let handler = node(b"hdlr", &[&[0; 8], handler]);
        let inner = node(b"minf", &[&node(b"stbl", &[table])]);
        node(b"trak", &[&header(id), &node(b"mdia", &[&handler, &inner])])
    }

    fn subtitled(texts: [&str; 2]) -> Vec<u8> {
        let mut file = node(b"ftyp", &[b"isom\0\0\0\0isom"]);
        let mut at = file.len() as u32 + 8;
        file.extend(node(b"mdat", &[texts.concat().as_bytes()]));
        let mut tracks = Vec::new();
        for (id, text) in texts.iter().enumerate() {
            let table = [
                node(
                    b"stsz",
                    &[&[0; 4], &(text.len() as u32).to_be_bytes(), &[0, 0, 0, 1]],
                ),
                node(
                    b"stsc",
                    &[&[0; 7], &[1], &[0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]],
                ),
                node(b"stco", &[&[0; 7], &[1], &at.to_be_bytes()]),
            ];
            at += text.len() as u32;
            tracks.extend(track(id as u8 + 1, b"sbtl", &table.concat()));
        }
        file.extend(node(b"moov", &[&tracks]));
        file
    }

    fn fragmented(explicit: bool) -> Vec<u8> {
        let mut file = node(b"ftyp", &[b"isom\0\0\0\0isom"]);
        let names = node(b"stsd", &[&[0; 8], b"\0\0\0\x08camm"]);
        let default =
            |id: u8, size: u8| node(b"trex", &[&[0; 7], &[id], &[0; 11], &[size], &[0; 4]]);
        file.extend(node(
            b"moov",
            &[
                &track(1, b"vide", b""),
                &track(2, b"meta", &names),
                &node(b"mvex", &[&default(1, 2), &default(2, 3)]),
            ],
        ));
        for _ in 0..2 {
            let fragment = |offset: u8| {
                let flags = if explicit { [0, 2, 0, 0] } else { [0; 4] };
                let part = |id: u8, run: &[u8]| {
                    let header = node(b"tfhd", &[&flags, &[0, 0, 0, id]]);
                    node(b"traf", &[&header, &node(b"trun", &[run])])
                };
                let placed = [0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, offset];
                let telemetry = if explicit {
                    [
                        &[0, 0, 2, 1, 0, 0, 0, 2, 0, 0, 0, offset + 6][..],
                        &[0, 0, 0, 4, 0, 0, 0, 5],
                    ]
                    .concat()
                } else {
                    vec![0, 0, 0, 0, 0, 0, 0, 3]
                };
                node(b"moof", &[&part(1, &placed), &part(2, &telemetry)])
            };
            let offset = fragment(0).len() as u8 + 8;
            file.extend(fragment(offset));
            file.extend(node(b"mdat", &[b"frames", b"telemetry"]));
        }
        file
    }

    fn clean(file: &[u8]) -> Vec<u8> {
        let examined = examine(Cursor::new(file)).unwrap();
        assert!(examined.found.location);
        rebuilt(file, examined.cleaned.unwrap()).unwrap()
    }

    fn holds(file: &[u8], text: &str) -> bool {
        super::holds(file, text.as_bytes())
    }

    #[test]
    fn subtitles_with_positions_go_and_plain_ones_stay() {
        let file = subtitled([PLAIN, CAMERA]);
        let clean = clean(&file);
        assert!(holds(&clean, PLAIN) && !holds(&clean, "48.8"));
        let plain = subtitled([PLAIN, PLAIN]);
        assert!(!examine(Cursor::new(&plain)).unwrap().found.anything());
    }

    #[test]
    fn fragmented_movies_lose_their_telemetry_and_keep_their_frames() {
        for explicit in [true, false] {
            let clean = clean(&fragmented(explicit));
            assert!(holds(&clean, "frames"), "{explicit}");
            for rest in ["tel", "eme", "try"] {
                assert!(!holds(&clean, rest), "{explicit}");
            }
        }
    }
}
