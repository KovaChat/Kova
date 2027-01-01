use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

use super::*;

const LATITUDE: [u8; 8] = [0, 0, 0xca, 0xfe, 0, 0, 0, 1];
const ARTIST: &[u8] = b"Kay Photographer\0";
const PROFILE: &[u8] = b"color profile";
const XMP: &[u8] = br#"<x:xmpmeta><a exif:GPSLatitude="52,31N"/></x:xmpmeta>"#;
const PLACE: &[u8] = b"+52.5163+013.3777/";

fn exif() -> Vec<u8> {
    let entry = |tag: u16, kind: u16, count: u32, value: u32| {
        let mut entry = tag.to_be_bytes().to_vec();
        entry.extend(kind.to_be_bytes());
        entry.extend(count.to_be_bytes());
        entry.extend(value.to_be_bytes());
        entry
    };
    let mut bytes = b"MM\0*\0\0\0\x08\0\x03".to_vec();
    bytes.extend(entry(0x0112, 3, 1, 6 << 16));
    bytes.extend(entry(0x013b, 2, ARTIST.len() as u32, 92));
    bytes.extend(entry(0x8825, 4, 1, 50));
    bytes.extend([0; 4]);
    assert_eq!(bytes.len(), 50);
    bytes.extend([0, 1]);
    bytes.extend(entry(2, 5, 3, 68));
    bytes.extend([0; 4]);
    bytes.extend([LATITUDE; 3].concat());
    bytes.extend(ARTIST);
    bytes
}

fn picture() -> RgbImage {
    RgbImage::from_fn(8, 4, |x, y| Rgb([x as u8 * 30, y as u8 * 60, 90]))
}

fn encoded(format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(picture())
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

fn jpeg() -> Vec<u8> {
    let plain = encoded(ImageFormat::Jpeg);
    let mut bytes = plain[..2].to_vec();
    for (marker, data) in [
        (0xe1, [b"Exif\0\0", &exif()[..]].concat()),
        (0xe1, [b"http://ns.adobe.com/xap/1.0/\0", XMP].concat()),
        (0xe2, [b"ICC_PROFILE\0\x01\x01", PROFILE].concat()),
        (0xfe, ARTIST.to_vec()),
    ] {
        bytes.extend([0xff, marker]);
        bytes.extend((data.len() as u16 + 2).to_be_bytes());
        bytes.extend(data);
    }
    bytes.extend(&plain[2..]);
    bytes.extend(movie());
    bytes
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut crc = flate2::Crc::new();
    crc.update(kind);
    crc.update(data);
    let length = (data.len() as u32).to_be_bytes();
    [&length, &kind[..], data, &crc.sum().to_be_bytes()].concat()
}

fn png() -> Vec<u8> {
    let plain = encoded(ImageFormat::Png);
    let mut bytes = plain[..33].to_vec();
    bytes.extend(png_chunk(b"eXIf", &exif()));
    bytes.extend(png_chunk(b"tEXt", &[b"Author\0", ARTIST].concat()));
    let xmp = [b"XML:com.adobe.xmp\0\0\0\0\0", XMP].concat();
    bytes.extend(png_chunk(b"iTXt", &xmp));
    bytes.extend(&plain[33..]);
    bytes
}

fn webp() -> Vec<u8> {
    let plain = encoded(ImageFormat::WebP);
    let mut body = b"WEBPVP8X\x0a\0\0\0\x2c\0\0\0\x07\0\0\x03\0\0".to_vec();
    for (kind, data) in [(b"ICCP", PROFILE), (b"EXIF", &exif()), (b"XMP ", XMP)] {
        if kind == b"EXIF" {
            body.extend(&plain[12..]);
        }
        body.extend(kind);
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        body.extend(vec![0; data.len() % 2]);
    }
    let length = (body.len() as u32).to_le_bytes();
    [b"RIFF", &length[..], &body].concat()
}

fn gif() -> Vec<u8> {
    let plain = encoded(ImageFormat::Gif);
    let mut bytes = plain[..plain.len() - 1].to_vec();
    bytes.extend([0x21, 0xfe, ARTIST.len() as u8]);
    bytes.extend(ARTIST);
    bytes.extend(b"\0\x21\xff\x0bXMP DataXMP");
    bytes.push(XMP.len() as u8);
    bytes.extend(XMP);
    bytes.extend([0, 0x3b]);
    bytes
}

pub(super) fn node(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let data = parts.concat();
    let length = (data.len() as u32 + 8).to_be_bytes();
    [&length, &kind[..], &data].concat()
}

fn heic() -> Vec<u8> {
    let item = |id: u8, kind: &[u8; 4], rest: &[u8]| {
        node(b"infe", &[&[2, 0, 0, 0, 0, id, 0, 0], kind, b"\0", rest])
    };
    let exif = [&[0; 4], &exif()[..]].concat();
    let data_at = 24 + 8 + 4 + 8 + 12 + 8 + 6 + 21 * 2 + 20 + 8 + 8 + 2 * 14 + 8;
    let place = |id: u8, start: usize, length: usize| {
        let mut entry = vec![0, id, 0, 0, 0, 1];
        entry.extend((start as u32).to_be_bytes());
        entry.extend((length as u32).to_be_bytes());
        entry
    };
    let meta = node(
        b"meta",
        &[
            &[0; 4],
            &node(b"hdlr", &[&[0; 8], b"pict"]),
            &node(
                b"iinf",
                &[
                    &[0, 0, 0, 0, 0, 2],
                    &item(1, b"Exif", b""),
                    &item(2, b"mime", b"application/rdf+xml\0"),
                ],
            ),
            &node(
                b"iloc",
                &[
                    &[0, 0, 0, 0, 0x44, 0, 0, 2],
                    &place(1, data_at, exif.len()),
                    &place(2, data_at + exif.len(), XMP.len()),
                ],
            ),
        ],
    );
    let file = [
        node(b"ftyp", &[b"heic\0\0\0\0mif1heic"]),
        meta,
        node(b"mdat", &[&exif, XMP, b"pixels"]),
    ]
    .concat();
    assert_eq!(&file[data_at..data_at + exif.len()], exif);
    file
}

fn movie() -> Vec<u8> {
    let start = node(b"ftyp", &[b"qt  \0\0\0\0qt  "]);
    let telemetry = b"telemetry";
    let data = node(b"mdat", &[b"frames", telemetry]);
    let telemetry_at = (start.len() + 8 + 6) as u32;
    let track = |handler: &[u8; 4], table: &[u8]| {
        node(
            b"trak",
            &[
                &node(b"tkhd", &[&[0, 0, 0, 1], &[0xdd; 8], b"matrix"]),
                &node(
                    b"mdia",
                    &[
                        &node(b"hdlr", &[&[0; 8], handler]),
                        &node(b"minf", &[&node(b"stbl", &[table])]),
                    ],
                ),
            ],
        )
    };
    let table = [
        node(b"stsd", &[&[0; 8], b"\0\0\0\x08gpmd"]),
        node(b"stsz", &[&[0; 7], &[3], &[0, 0, 0, 3]]),
        node(
            b"stsc",
            &[&[0; 7], &[1], &[0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 1]],
        ),
        node(b"stco", &[&[0; 7], &[1], &telemetry_at.to_be_bytes()]),
    ]
    .concat();
    let keys = [
        node(b"hdlr", &[&[0; 8], b"mdta"]),
        node(
            b"keys",
            &[
                &[0; 7],
                &[1],
                &node(b"mdta", &[b"com.apple.quicktime.location.ISO6709"]),
            ],
        ),
        node(
            b"ilst",
            &[&node(&[0, 0, 0, 1], &[&node(b"data", &[PLACE])])],
        ),
    ]
    .concat();
    let movie = node(
        b"moov",
        &[
            &node(b"mvhd", &[&[0; 4], &[0xdd; 8], b"rest"]),
            &track(b"vide", b""),
            &track(b"meta", &table),
            &node(b"udta", &[&node(b"\xa9xyz", &[&[0, 18, 0, 0], PLACE])]),
            &node(b"meta", &[&keys]),
        ],
    );
    [start, data, movie].concat()
}

fn samples() -> [(&'static str, Vec<u8>); 6] {
    [
        ("jpeg", jpeg()),
        ("png", png()),
        ("webp", webp()),
        ("gif", gif()),
        ("heic", heic()),
        ("movie", movie()),
    ]
}

fn without_personal_data(bytes: &[u8]) -> Vec<u8> {
    rebuilt(bytes, examine(Cursor::new(bytes)).unwrap().cleaned.unwrap()).unwrap()
}

#[test]
fn a_position_goes_in_and_none_comes_out() {
    for (name, bytes) in samples() {
        let found = examine(Cursor::new(&bytes)).unwrap();
        assert!(found.found.location && found.cleaned.is_some(), "{name}");
        let clean = without_personal_data(&bytes);
        for secret in [&LATITUDE[..], ARTIST, XMP, PLACE, b"telemetry", &[0xdd; 8]] {
            assert!(!input::holds(&clean, secret), "{name}");
        }
        let again = examine(Cursor::new(&clean)).unwrap();
        assert_eq!(again.summary(), None, "{name}");
        assert_eq!(again.found.orientation, found.found.orientation, "{name}");
        assert!(without_personal_data(&clean) == clean, "{name}");
    }
}

#[test]
fn pictures_keep_their_pixels_orientation_and_colors() {
    for (name, bytes) in &samples()[..4] {
        let clean = without_personal_data(bytes);
        let pixels = |bytes| image::load_from_memory(bytes).unwrap().into_rgb8();
        assert!(pixels(bytes) == pixels(&clean), "{name}");
        if ["jpeg", "webp"].contains(name) {
            assert!(input::holds(&clean, PROFILE), "{name}");
        }
        if *name != "gif" {
            let turned = examine(Cursor::new(&clean)).unwrap().found.orientation;
            assert_eq!(turned, Some(6), "{name}");
        }
    }
}

#[test]
fn heic_and_movies_keep_their_layout() {
    for (bytes, kept) in [(heic(), &b"pixels"[..]), (movie(), b"frames")] {
        let clean = without_personal_data(&bytes);
        assert_eq!(clean.len(), bytes.len());
        assert!(input::holds(&clean, kept));
    }
}

#[test]
fn broken_files_never_panic_or_hang() {
    for (_, bytes) in samples() {
        for at in 0..bytes.len() {
            let _ = examine(Cursor::new(&bytes[..at]));
            for value in [0, 1, 0x7f, 0xff] {
                let mut broken = bytes.clone();
                broken[at] = value;
                if let Some(pieces) = examine(Cursor::new(&broken)).unwrap().cleaned {
                    rebuilt(&broken, pieces).unwrap();
                }
            }
        }
    }
}

#[test]
fn many_entries_for_the_same_text_are_not_all_read() {
    let mut found = Found::default();
    let reads = (0..100).take_while(|_| found.spend(8 << 20).is_ok());
    assert_eq!(reads.count(), 4);
    assert!(found.location);
}

#[tokio::test]
async fn a_file_with_a_position_needs_a_decision() {
    let source = || UploadSource::Data {
        bytes: jpeg(),
        name: "a.jpg".into(),
    };
    let send = |choice| checked(source(), "send", choice);
    assert!(matches!(send(None).await, Err(Error::Refused { .. })));
    let kept = send(Some(PersonalDataChoice::Keep)).await.unwrap();
    assert!(kept.0 == jpeg());
    let removed = send(Some(PersonalDataChoice::Remove)).await.unwrap();
    assert!(removed.0 == without_personal_data(&jpeg()));
}

#[tokio::test]
async fn a_raw_photo_is_found_but_never_cleaned() {
    let source = || UploadSource::Data {
        bytes: exif(),
        name: "a.dng".into(),
    };
    let data = personal_data(&source()).unwrap();
    assert!(data.location && data.identity && !data.removable);
    let removed = checked(source(), "send", Some(PersonalDataChoice::Remove)).await;
    assert!(matches!(removed, Err(Error::Refused { .. })));
    assert!(cleaned(exif(), "send").await.is_err());
}

#[tokio::test]
async fn a_file_is_cleaned_without_changing_the_original() {
    let path = std::env::temp_dir().join(format!("kova-position-{}", std::process::id()));
    kova_platform::fs::write(&path, movie()).unwrap();
    let file = Outgoing::new(path.clone(), "send", Some(PersonalDataChoice::Remove))
        .await
        .unwrap();
    let (bytes, _) = file.clone().read("send").await.unwrap();
    assert!(bytes == without_personal_data(&movie()));
    assert!(kova_platform::fs::read(&path).unwrap() == movie());
    kova_platform::fs::write(&path, b"another").unwrap();
    assert!(file.open().unwrap().is_none());
    kova_platform::fs::remove_file(path).unwrap();
}
