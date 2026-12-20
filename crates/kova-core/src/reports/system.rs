use std::{
    collections::BTreeMap,
    sync::{LazyLock, Mutex, PoisonError},
};

use super::short;
use crate::COMMIT;

static DETAILS: LazyLock<Mutex<BTreeMap<String, String>>> = LazyLock::new(Mutex::default);

pub fn set_system_details(details: impl IntoIterator<Item = (String, String)>) {
    let mut known = DETAILS.lock().unwrap_or_else(PoisonError::into_inner);
    known.extend(
        details
            .into_iter()
            .filter(|(_, value)| !value.trim().is_empty())
            .map(|(name, value)| (name, short(value.trim()))),
    );
}

pub(super) fn tags() -> BTreeMap<String, String> {
    let mut tags = DETAILS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    for (name, value) in [
        ("commit", COMMIT),
        ("os", std::env::consts::OS),
        ("arch", std::env::consts::ARCH),
    ] {
        tags.insert(name.to_owned(), value.to_owned());
    }
    tags
}
