use std::io::{self, Cursor, Read};

use flate2::read::ZlibDecoder;

use super::{
    exif,
    input::{Input, broken},
};

pub(super) const MOST_TEXT: u64 = 16 * 1024 * 1024;
const MOST_TEXT_IN_ALL: u64 = 2 * MOST_TEXT;
const EXIF_HEADER: &[u8] = b"Exif\0\0";
const PHOTOSHOP_RESOURCE: &[u8] = b"8BIM";
const IPTC_RESOURCE: u16 = 0x0404;
const IPTC_MARK: [u8; 2] = [0x1c, 2];
const IPTC_PLACES: [u8; 6] = [26, 90, 92, 95, 100, 101];
const IPTC_PEOPLE: [u8; 5] = [80, 110, 116, 118, 122];
const LONGEST_VALUE: usize = 4096;
const MOST_FIELDS: usize = 1000;
const XMP_PLACES: [&str; 13] = [
    "gpslatitude",
    "gpslongitude",
    "gpsposition",
    "photoshop:city",
    "photoshop:state",
    "photoshop:country",
    "iptc4xmpcore:location",
    "iptc4xmpcore:countrycode",
    "iptc4xmpext:city",
    "iptc4xmpext:countryname",
    "iptc4xmpext:provincestate",
    "iptc4xmpext:sublocation",
    "iptc4xmpext:locationname",
];
const XMP_PEOPLE: [&str; 10] = [
    "dc:creator",
    "dc:rights",
    "tiff:artist",
    "photoshop:credit",
    "serialnumber",
    "ownername",
    "imageuniqueid",
    "personinimage",
    "mwg-rs:name",
    "xmprights:owner",
];

#[derive(Debug, Default)]
pub(super) struct Found {
    pub location: bool,
    pub identity: bool,
    pub orientation: Option<u8>,
    read: u64,
}

impl Found {
    pub fn anything(&self) -> bool {
        self.location || self.identity
    }

    // A small file can unpack to endless text or point at the same text again
    // and again. What isn't read counts as a place, and the file as not cleaned.
    pub fn spend(&mut self, bytes: u64) -> io::Result<()> {
        self.read = self.read.saturating_add(bytes);
        if self.read > MOST_TEXT_IN_ALL {
            self.location = true;
            return Err(broken());
        }
        Ok(())
    }

    pub fn exif(&mut self, bytes: &[u8]) {
        let bytes = bytes.strip_prefix(EXIF_HEADER).unwrap_or(bytes);
        if let Ok(mut input) = Input::new(Cursor::new(bytes)) {
            let _ = exif::read(&mut input, self);
        }
    }

    pub fn xmp(&mut self, bytes: &[u8]) {
        let text: Vec<u8> = bytes.iter().copied().filter(|byte| *byte != 0).collect();
        let text = String::from_utf8_lossy(&text).to_ascii_lowercase();
        let any = |names: &[&str]| names.iter().any(|name| is_filled(&text, name));
        self.location |= any(&XMP_PLACES);
        self.identity |= any(&XMP_PEOPLE);
    }

    pub fn photoshop(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while let Some((id, data, next)) = resource(rest) {
            if id == IPTC_RESOURCE {
                self.iptc(data);
            }
            rest = next;
        }
    }

    fn iptc(&mut self, mut rest: &[u8]) {
        while let [first, second, field, high, low, data @ ..] = rest {
            if [*first, *second] != IPTC_MARK {
                rest = &rest[1..];
                continue;
            }
            let length = usize::from(u16::from_be_bytes([*high, *low])).min(data.len());
            let (value, next) = data.split_at(length);
            if says_something(value) {
                self.location |= IPTC_PLACES.contains(field);
                self.identity |= IPTC_PEOPLE.contains(field);
            }
            rest = next;
        }
    }

    pub fn raw_profile(&mut self, text: &[u8]) {
        let mut lines = text.splitn(4, |byte| *byte == b'\n').skip(3);
        let digits: Vec<u8> = lines
            .next()
            .unwrap_or_default()
            .iter()
            .filter_map(|byte| char::from(*byte).to_digit(16))
            .map(|digit| digit as u8)
            .collect();
        let bytes: Vec<u8> = digits
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| pair[0] << 4 | pair[1])
            .collect();
        if bytes.starts_with(PHOTOSHOP_RESOURCE) {
            self.photoshop(&bytes);
        } else if exif::is_tiff(bytes.strip_prefix(EXIF_HEADER).unwrap_or(&bytes)) {
            self.exif(&bytes);
        } else {
            self.iptc(&bytes);
            self.xmp(&bytes);
        }
    }
}

pub(super) fn says_something(value: &[u8]) -> bool {
    value.iter().any(|byte| *byte > b' ' && *byte != b'0')
}

pub(super) fn inflated(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::new();
    let _ = ZlibDecoder::new(bytes)
        .take(MOST_TEXT)
        .read_to_end(&mut text);
    text
}

fn resource(bytes: &[u8]) -> Option<(u16, &[u8], &[u8])> {
    let rest = bytes.strip_prefix(b"Photoshop 3.0\0").unwrap_or(bytes);
    let rest = rest.strip_prefix(PHOTOSHOP_RESOURCE)?;
    let id = u16::from_be_bytes(*rest.first_chunk()?);
    let name = usize::from(*rest.get(2)?) + 1;
    let rest = rest.get(2 + name.next_multiple_of(2)..)?;
    let length = usize::try_from(u32::from_be_bytes(*rest.first_chunk()?)).ok()?;
    let rest = &rest[4..];
    let data = rest.get(..length)?;
    let next = rest.get(length.next_multiple_of(2)..).unwrap_or_default();
    Some((id, data, next))
}

fn is_filled(text: &str, name: &str) -> bool {
    let mut fields = text.match_indices(name);
    let closing = format!("{name}>");
    let filled = fields.by_ref().take(MOST_FIELDS).any(|(at, _)| {
        let field = &text[at + name.len()..];
        let rest = start_of(field);
        if let Some(value) = rest.trim_start().strip_prefix('=') {
            let value = value.trim_start();
            return ['"', '\'']
                .into_iter()
                .find_map(|quote| value.strip_prefix(quote)?.split(quote).next())
                .is_some_and(|value| says_something(value.as_bytes()));
        }
        if text[..at].ends_with('/') || !rest.starts_with(['>', ' ', '\n', '\t', '\r']) {
            return false;
        }
        let Some((head, _)) = rest.split_once('>') else {
            return false;
        };
        let value = start_of(&field[head.len() + 1..])
            .split(&closing)
            .next()
            .unwrap_or_default();
        !head.ends_with('/') && says_something(&without_tags(value))
    });
    filled || fields.next().is_some()
}

fn start_of(text: &str) -> &str {
    &text[..text.floor_char_boundary(LONGEST_VALUE)]
}

fn without_tags(text: &str) -> Vec<u8> {
    let mut inside = false;
    text.bytes()
        .filter(|byte| match byte {
            b'<' => {
                inside = true;
                false
            }
            b'>' => {
                inside = false;
                false
            }
            _ => !inside,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xmp(text: &str) -> (bool, bool) {
        let mut found = Found::default();
        found.xmp(text.as_bytes());
        (found.location, found.identity)
    }

    #[test]
    fn xmp_counts_only_filled_fields() {
        assert_eq!(xmp(r#"<a exif:GPSLatitude="52,31N"/>"#), (true, false));
        assert_eq!(
            xmp("<dc:creator><rdf:Seq><rdf:li>Kay</rdf:li></rdf:Seq></dc:creator>"),
            (false, true)
        );
        assert_eq!(
            xmp(r#"<a photoshop:City=""/><dc:creator><rdf:Seq/></dc:creator><dc:rights/>x"#),
            (false, false)
        );
        assert_eq!(xmp("dc:creator="), (false, false));
        assert_eq!(xmp("dc:creator=é"), (false, false));
    }

    #[test]
    fn endless_fields_end_soon() {
        for field in ["dc:creator ", "<dc:creator >", "dc:creator=\""] {
            let start = kova_platform::clock::Instant::now();
            xmp(&field.repeat(MOST_TEXT as usize / 4 / field.len()));
            assert!(start.elapsed().as_secs() < 10, "{field}");
        }
    }

    #[test]
    fn iptc_holds_places_and_names() {
        let mut block = b"Photoshop 3.0\x008BIM\x04\x04\0\0\0\0\0\x08".to_vec();
        block.extend([0x1c, 2, 90, 0, 3]);
        block.extend(b"Ulm");
        let mut found = Found::default();
        found.photoshop(&block);
        assert!(found.location && !found.identity);
    }
}
