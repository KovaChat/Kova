use std::{
    io::{self, Read, Seek},
    ops::Range,
};

use super::input::{Input, broken, holds};

const WINDOW: u64 = 64 * 1024;
const LONGEST: usize = 64;
const NEAR: usize = 24;
const SENTENCES: [&[u8]; 8] = [
    b"$gprmc", b"$gpgga", b"$gpgll", b"$gnrmc", b"$gngga", b"$gngll", b"$glrmc", b"$garmc",
];
const NAMES: [&[u8]; 6] = [
    b"latitude",
    b"longitude",
    b"longtitude",
    b"gps",
    b"home(",
    b"geo:",
];
const SHORT_NAMES: [&[u8]; 4] = [b"lat", b"lon", b"lng", b"long"];
const DEGREES: &[u8] = "\u{b0}".as_bytes();

pub(super) fn are_in<R: Read + Seek>(
    input: &mut Input<R>,
    samples: &[Range<u64>],
) -> io::Result<bool> {
    let mut left = input.length();
    for range in samples {
        left = left
            .checked_sub(range.end.saturating_sub(range.start))
            .ok_or_else(broken)?;
        let mut start = range.start;
        while start < range.end {
            let end = range.end.min(start + WINDOW);
            if is_in(&input.bytes(start..end, WINDOW)?) {
                return Ok(true);
            }
            if end == range.end {
                break;
            }
            start = end - LONGEST as u64;
        }
    }
    Ok(false)
}

struct Number {
    place: Range<usize>,
    decimals: usize,
}

fn is_in(bytes: &[u8]) -> bool {
    // Without zeros, UTF-16 reads like plain text.
    let text: Vec<u8> = bytes
        .iter()
        .filter(|byte| **byte != 0)
        .map(u8::to_ascii_lowercase)
        .collect();
    let numbers = numbers(&text);
    let exact = numbers.iter().filter(|number| number.decimals >= 4);
    SENTENCES.iter().any(|sentence| holds(&text, sentence))
        || exact
            .clone()
            .zip(exact.skip(1))
            .any(|(first, second)| second.place.start - first.place.end <= NEAR)
        || numbers
            .iter()
            .any(|number| is_named(&text, number) || is_in_degrees(&text[number.place.end..]))
}

fn numbers(text: &[u8]) -> Vec<Number> {
    let digits = |from: usize| {
        text[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let mut numbers = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let whole = digits(at);
        if whole == 0 {
            at += 1;
            continue;
        }
        let mut end = at + whole;
        let mut decimals = 0;
        if matches!(text.get(end), Some(b'.' | b',')) {
            decimals = digits(end + 1);
            if decimals > 0 {
                end += 1 + decimals;
            }
        }
        if whole <= 3 {
            numbers.push(Number {
                place: at..end,
                decimals,
            });
        }
        at = end;
    }
    numbers
}

fn is_named(text: &[u8], number: &Number) -> bool {
    if number.decimals < 2 {
        return false;
    }
    let start = number.place.start.saturating_sub(NEAR);
    let before = &text[start..number.place.start];
    let letter = |at: Option<usize>| {
        at.and_then(|at| text.get(at))
            .is_some_and(u8::is_ascii_alphabetic)
    };
    NAMES.iter().any(|name| holds(before, name))
        || SHORT_NAMES.iter().any(|name| {
            before.windows(name.len()).enumerate().any(|(at, word)| {
                let at = start + at;
                word == *name && !letter(at.checked_sub(1)) && !letter(Some(at + name.len()))
            })
        })
}

// Like 48\u{b0}51'29", but not a turn of 40 degrees.
fn is_in_degrees(after: &[u8]) -> bool {
    let Some(rest) = after.trim_ascii_start().strip_prefix(DEGREES) else {
        return false;
    };
    let rest = rest.trim_ascii_start();
    let minutes = rest
        .iter()
        .take_while(|byte| byte.is_ascii_digit() || **byte == b'.')
        .count();
    minutes > 0
        && ["'", "\u{2032}", "\u{2019}"]
            .iter()
            .any(|mark| rest[minutes..].starts_with(mark.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_of_cameras_hold_positions_and_those_of_films_do_not() {
        for text in [
            "[latitude: 48.858093] [longitude: 2.294694] [rel_alt: 10.2]",
            "F/2.8, SS 206, GPS (2.2946, 48.8580, 19), D 3.2m",
            "lat 48.85 lon 2.29",
            "+48.8580+002.2946/",
            "48.858093, 2.294694",
            "$GPRMC,123519,A,4807.038,N,01131.000,E",
            "48\u{b0}51'29\"N 2\u{b0}17'40\"E",
        ] {
            assert!(is_in(text.as_bytes()), "{text}");
            let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
            assert!(is_in(&wide) || !text.is_ascii(), "{text}");
        }
        for text in [
            "What latitude are we at? No idea.",
            "It cost 12.50 at the flat, 13.75 later.",
            "Turn 40\u{b0} to the left, at 10:45.",
            "My GPS is broken since 2019.",
            "Pi is 3.14159.",
        ] {
            assert!(!is_in(text.as_bytes()), "{text}");
        }
    }
}
