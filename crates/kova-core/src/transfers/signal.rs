use serde::{Deserialize, Serialize};

use crate::{calls::Note, one_line::one_line};

pub(super) const EVENT_TYPE: &str = "dev.kova.transfer";
const MAX_NAME_BYTES: usize = 180;
const FALLBACK_NAME: &str = "file";
const NOT_IN_NAMES: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
const RESERVED_NAMES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Signal {
    pub id: String,
    #[serde(flatten)]
    pub step: Step,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub(super) enum Step {
    Offer {
        name: String,
        size: u64,
        sent_ms: u64,
        #[serde(default)]
        relay: Note,
    },
    Accept {
        #[serde(default)]
        relay: Note,
    },
    Call(Description),
    Answer(Description),
    End,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Description {
    pub sdp: String,
    pub candidates: Vec<String>,
    #[serde(default)]
    pub relay: Note,
}

pub(super) fn safe_name(name: &str) -> String {
    let name: String = one_line(name)
        .chars()
        .map(|letter| {
            if NOT_IN_NAMES.contains(&letter) {
                '_'
            } else {
                letter
            }
        })
        .collect();
    let name = shortened(name.trim_matches(['.', ' ']));
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    let stem = stem.trim_end_matches(|letter: char| letter.is_ascii_digit());
    if name.is_empty() {
        FALLBACK_NAME.to_owned()
    } else if RESERVED_NAMES.contains(&stem) {
        format!("{FALLBACK_NAME}_{name}")
    } else {
        name
    }
}

fn shortened(name: &str) -> String {
    if name.len() <= MAX_NAME_BYTES {
        return name.to_owned();
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if extension.len() < MAX_NAME_BYTES / 4 => (stem, extension),
        _ => (name, ""),
    };
    let mut end = (MAX_NAME_BYTES - extension.len() - 1).min(stem.len());
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    let stem = &stem[..end];
    if extension.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{extension}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_not_leave_the_folder_or_hide_its_ending() {
        assert_eq!(safe_name("holiday photos.zip"), "holiday photos.zip");
        assert_eq!(safe_name("../../.bashrc"), "_.._.bashrc");
        assert_eq!(safe_name("C:\\run.exe"), "C__run.exe");
        assert_eq!(safe_name("cat\u{202e}gpj.exe\n"), "catgpj.exe");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(safe_name("NUL.txt"), "file_NUL.txt");
        let long = safe_name(&format!("{}.tar", "é".repeat(400)));
        assert!(long.len() <= MAX_NAME_BYTES && long.ends_with(".tar"));
    }

    #[test]
    fn signals_keep_their_shape() {
        let offer = Signal {
            id: "a".into(),
            step: Step::Offer {
                name: "cat.png".into(),
                size: 5,
                sent_ms: 1,
                relay: Note::default(),
            },
        };
        let json = serde_json::to_value(&offer).unwrap();
        assert_eq!(json["step"], "offer");
        assert_eq!(serde_json::from_value::<Signal>(json).unwrap(), offer);
        let older = r#"{ "id": "a", "step": "accept" }"#;
        let relay = Note::default();
        let accept = serde_json::from_str::<Signal>(older).unwrap().step;
        assert_eq!(accept, Step::Accept { relay });
    }
}
