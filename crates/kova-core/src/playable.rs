use kova_platform::{fs, fs::File};
use std::{
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

use ogg::PacketReader;

use crate::{
    Error,
    calls::{CHANNELS, SAMPLE_RATE},
    soundboard::decode::{self, Unplayable},
};

const ACTION: &str = "play the file";
const OGG: &[u8; 4] = b"OggS";
const OPUS_HEAD: &[u8] = b"OpusHead";
const OPUS_HEAD_BYTES: usize = 19;
const CONVERTED: [&str; 2] = ["caf", "wav"];
const MAX_PACKETS: usize = 2_000_000;
const MAX_DECODED_SECONDS: usize = 30 * 60;
const SAMPLE_BYTES: u32 = 2;
const WAV_HEADER_REST: u32 = 36;
const CAF_FRAMES_PLACE: u64 = 40;
const CAF_DATA_SIZE_PLACE: u64 = 56;

type Convert = fn(File, &mut BufWriter<File>) -> Result<(), Refusal>;

enum Refusal {
    Unplayable(Unplayable),
    Disk(io::Error),
}

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

impl From<Unplayable> for Refusal {
    fn from(unplayable: Unplayable) -> Self {
        Self::Unplayable(unplayable)
    }
}

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        let reason = match refusal {
            Refusal::Disk(error) => return Self::Storage(error),
            Refusal::Unplayable(Unplayable::TooLong) => {
                "That recording is too long to play here. Save the file instead."
            }
            Refusal::Unplayable(Unplayable::Unknown) => "Kova can't play this file.",
        };
        Self::Refused {
            action: ACTION,
            reason,
        }
    }
}

// Not every iOS version opens Ogg files, but all play the same Opus packets from a CAF file.
pub(crate) fn prepare(path: &Path) -> Result<PathBuf, Error> {
    if let Some(known) = converted(path)
        .into_iter()
        .find(|path| fs::exists(path).unwrap_or_default())
    {
        return Ok(known);
    }
    let mut file = File::open(path).map_err(Error::Storage)?;
    let mut start = [0; OGG.len()];
    if file.read_exact(&mut start).is_err() || &start != OGG {
        return Ok(path.to_owned());
    }
    let [caf, wav] = converted(path);
    let (target, convert): (_, Convert) = if is_simple_opus(&mut file).map_err(Error::Storage)? {
        (caf, opus_to_caf)
    } else {
        (wav, to_wav)
    };
    file.rewind().map_err(Error::Storage)?;
    let part = path.with_extension("converting");
    let written = write(file, &part, convert);
    if let Err(refusal) = written.and_then(|()| Ok(fs::rename(&part, &target)?)) {
        let _ = fs::remove_file(part);
        return Err(refusal.into());
    }
    Ok(target)
}

pub(crate) fn forget(path: &Path) {
    for path in converted(path) {
        let _ = fs::remove_file(path);
    }
}

fn converted(path: &Path) -> [PathBuf; 2] {
    CONVERTED.map(|extension| path.with_extension(extension))
}

fn write(file: File, part: &Path, convert: Convert) -> Result<(), Refusal> {
    let mut output = BufWriter::new(File::create(part)?);
    convert(file, &mut output)?;
    Ok(output.flush()?)
}

fn is_simple_opus(file: &mut File) -> io::Result<bool> {
    file.rewind()?;
    let head = PacketReader::new(BufReader::new(file)).read_packet();
    Ok(head
        .ok()
        .flatten()
        .is_some_and(|head| head.data.starts_with(OPUS_HEAD) && head.data.len() == OPUS_HEAD_BYTES))
}

fn opus_to_caf(input: impl Read + Seek, output: &mut (impl Write + Seek)) -> Result<(), Refusal> {
    let mut reader = PacketReader::new(BufReader::new(input));
    let mut next = || reader.read_packet().ok().flatten();
    let head = next()
        .filter(|head| head.data.len() == OPUS_HEAD_BYTES)
        .ok_or(Unplayable::Unknown)?;
    let channels = u32::from(head.data[9]);
    let skipped = u64::from(u16::from_le_bytes([head.data[10], head.data[11]]));
    next().ok_or(Unplayable::Unknown)?;

    output.write_all(b"caff\x00\x01\x00\x00desc")?;
    output.write_all(&32u64.to_be_bytes())?;
    output.write_all(&f64::from(SAMPLE_RATE).to_be_bytes())?;
    output.write_all(b"opus")?;
    for value in [0, 0, 0, channels, 0] {
        output.write_all(&value.to_be_bytes())?;
    }
    output.write_all(b"data")?;
    output.write_all(&0u64.to_be_bytes())?;
    output.write_all(&0u32.to_be_bytes())?;

    let mut packets = Vec::new();
    let (mut size, mut total, mut end) = (4, 0, 0);
    while let Some(packet) = next() {
        let frames = opus_frames(&packet.data).ok_or(Unplayable::Unknown)?;
        if packet.stream_serial() != head.stream_serial() {
            return Err(Unplayable::Unknown.into());
        }
        if packets.len() == MAX_PACKETS {
            return Err(Unplayable::TooLong.into());
        }
        output.write_all(&packet.data)?;
        size += packet.data.len() as u64;
        total += u64::from(frames);
        end = packet.absgp_page();
        packets.push((packet.data.len() as u32, frames));
    }
    let (_, usual) = *packets.first().ok_or(Unplayable::Unknown)?;
    let steady = packets.iter().all(|(_, frames)| *frames == usual);
    let skipped = skipped.min(total);
    let valid = end.saturating_sub(skipped).min(total - skipped);
    let mut table = Vec::new();
    for (size, frames) in &packets {
        push_number(&mut table, *size);
        if !steady {
            push_number(&mut table, *frames);
        }
    }
    let rest = u32::try_from(total - skipped - valid).unwrap_or_default();
    output.write_all(b"pakt")?;
    output.write_all(&(table.len() as u64 + 24).to_be_bytes())?;
    output.write_all(&(packets.len() as u64).to_be_bytes())?;
    output.write_all(&valid.to_be_bytes())?;
    output.write_all(&(skipped as u32).to_be_bytes())?;
    output.write_all(&rest.to_be_bytes())?;
    output.write_all(&table)?;
    output.seek(SeekFrom::Start(CAF_DATA_SIZE_PLACE))?;
    output.write_all(&size.to_be_bytes())?;
    if steady {
        output.seek(SeekFrom::Start(CAF_FRAMES_PLACE))?;
        output.write_all(&usual.to_be_bytes())?;
    }
    Ok(())
}

fn opus_frames(packet: &[u8]) -> Option<u32> {
    let kind = *packet.first()?;
    let length = match kind >> 3 {
        config @ 0..12 => [480, 960, 1920, 2880][usize::from(config % 4)],
        config @ 12..16 => [480, 960][usize::from(config % 2)],
        config => [120, 240, 480, 960][usize::from(config % 4)],
    };
    let count = match kind & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => u32::from(packet.get(1)? & 0x3f),
    };
    Some(length * count)
}

fn push_number(table: &mut Vec<u8>, number: u32) {
    for shift in [28, 21, 14, 7] {
        if number >> shift > 0 {
            table.push((number >> shift) as u8 & 0x7f | 0x80);
        }
    }
    table.push(number as u8 & 0x7f);
}

#[cfg(not(target_family = "wasm"))]
fn source(input: File) -> io::Result<File> {
    Ok(input)
}

#[cfg(target_family = "wasm")]
fn source(mut input: File) -> io::Result<io::Cursor<Vec<u8>>> {
    let mut bytes = Vec::new();
    io::Read::read_to_end(&mut input, &mut bytes)?;
    Ok(io::Cursor::new(bytes))
}

fn to_wav(input: File, output: &mut BufWriter<File>) -> Result<(), Refusal> {
    output.write_all(&wav_header(SAMPLE_RATE, 0))?;
    let (mut known_rate, mut size, mut full) = (SAMPLE_RATE, 0, None);
    let streamed = decode::stream(
        Box::new(source(input)?),
        MAX_DECODED_SECONDS,
        |rate, samples| {
            known_rate = rate;
            for sample in samples {
                if let Err(error) = output.write_all(&sample.to_le_bytes()) {
                    full = Some(error);
                    return Err(Unplayable::Unknown);
                }
                size += SAMPLE_BYTES;
            }
            Ok(())
        },
    );
    if let Some(error) = full {
        return Err(error.into());
    }
    streamed?;
    output.rewind()?;
    Ok(output.write_all(&wav_header(known_rate, size))?)
}

fn wav_header(rate: u32, size: u32) -> Vec<u8> {
    let frame = CHANNELS as u32 * SAMPLE_BYTES;
    let mut header = b"RIFF".to_vec();
    header.extend((WAV_HEADER_REST + size).to_le_bytes());
    header.extend(b"WAVEfmt ");
    header.extend(16u32.to_le_bytes());
    header.extend(1u16.to_le_bytes());
    header.extend((CHANNELS as u16).to_le_bytes());
    header.extend(rate.to_le_bytes());
    header.extend((rate * frame).to_le_bytes());
    header.extend((frame as u16).to_le_bytes());
    header.extend((SAMPLE_BYTES as u16 * 8).to_le_bytes());
    header.extend(b"data");
    header.extend(size.to_le_bytes());
    header
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use ogg::writing::{PacketWriteEndInfo, PacketWriter};

    use super::*;

    #[test]
    fn opus_packets_move_from_ogg_to_caf_unchanged() {
        let mut ogg = Vec::new();
        let mut writer = PacketWriter::new(&mut ogg);
        let mut head = OPUS_HEAD.to_vec();
        head.extend([1, 1, 0x38, 0x01, 0x80, 0xbb, 0, 0, 0, 0, 0]);
        let long = [&[0x78][..], &[7; 199]].concat();
        for (data, end, position) in [
            (head, PacketWriteEndInfo::EndPage, 0),
            (b"OpusTags".to_vec(), PacketWriteEndInfo::EndPage, 0),
            (vec![0x78, 1, 2], PacketWriteEndInfo::NormalPacket, u64::MAX),
            (long.clone(), PacketWriteEndInfo::EndStream, 1900),
        ] {
            writer.write_packet(data, 1, end, position).unwrap();
        }
        let mut caf = Cursor::new(Vec::new());
        assert!(opus_to_caf(Cursor::new(ogg), &mut caf).is_ok());
        let caf = caf.into_inner();
        assert_eq!(&caf[40..44], 960u32.to_be_bytes());
        assert_eq!(&caf[44..48], 1u32.to_be_bytes());
        assert_eq!(&caf[56..64], (4 + 203u64).to_be_bytes());
        assert_eq!(&caf[68..271], [&[0x78, 1, 2][..], &long].concat());
        let table = &caf[271 + 12..];
        assert_eq!(&table[..8], 2u64.to_be_bytes());
        assert_eq!(&table[8..16], (1900u64 - 312).to_be_bytes());
        assert_eq!(&table[16..20], 312u32.to_be_bytes());
        assert_eq!(&table[20..24], 20u32.to_be_bytes());
        assert_eq!(&table[24..], [3, 0x81, 0x48]);

        let mut nothing = Cursor::new(Vec::new());
        assert!(opus_to_caf(Cursor::new(b"OggS but broken"), &mut nothing).is_err());
    }
}
