use std::ops::Range;

use crate::cross::FromCore;

record! {
    out Revision {
        timestamp_ms: u64,
        text: String,
        replaced: Vec<WordRange>,
    }
}

#[derive(uniffi::Record)]
pub struct WordRange {
    pub start: u64,
    pub end: u64,
}

impl FromCore<Range<usize>> for WordRange {
    fn from_core(value: Range<usize>) -> Self {
        Self {
            start: value.start as u64,
            end: value.end as u64,
        }
    }
}
