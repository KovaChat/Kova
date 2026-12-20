#[cfg(not(feature = "mobile"))]
mod answer;
#[cfg(feature = "mobile")]
mod ask;

#[cfg(not(feature = "mobile"))]
pub(crate) use answer::{Answers, set as set_computer_notifies};
#[cfg(feature = "mobile")]
pub(crate) use ask::{Computers, set as set_quiet_beside_computer};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const ASK_TYPE: &str = "dev.kova.active.ask";
const ANSWER_TYPE: &str = "dev.kova.active.answer";
const COMPUTERS_TYPE: &str = "dev.kova.computers";
const ACTION: &str = "ask your computer";

#[derive(Debug, Serialize, Deserialize)]
struct Ask {
    id: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Answer {
    id: String,
    active: bool,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Listed {
    devices: BTreeMap<String, Computer>,
}

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Computer {}
