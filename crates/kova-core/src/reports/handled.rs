use std::{
    collections::HashSet,
    error::Error as StdError,
    panic::Location,
    sync::{LazyLock, Mutex, PoisonError, atomic::Ordering},
};

use kova_platform::runtime::Handle;

use super::{ALLOWED, Crash, Level, REPORTS_CRASHES, keep, public_path, report_now};

const MOST_PER_RUN: usize = 50;

static SEEN: LazyLock<Mutex<HashSet<(&'static str, u32)>>> = LazyLock::new(Mutex::default);

pub(crate) fn report(
    action: &'static str,
    detail: String,
    text: &str,
    place: &'static Location<'static>,
) {
    if !REPORTS_CRASHES {
        eprintln!("couldn't {action}: {text} [{detail}] at {place}");
        return;
    }
    if !ALLOWED.load(Ordering::Relaxed) || !is_new(place) {
        return;
    }
    let crash = Crash {
        kind: format!("Couldn't {action}"),
        message: detail,
        frames: vec![format!("{}:{}", public_path(place.file()), place.line())],
    };
    if let Ok(runtime) = Handle::try_current() {
        runtime.spawn(report_now(crash, Level::Error));
    } else {
        std::thread::spawn(move || keep(&crash, Level::Error));
    }
}

#[track_caller]
pub fn report_error(action: &'static str, error: &(dyn StdError + 'static)) {
    report(
        action,
        variants(error),
        &error.to_string(),
        Location::caller(),
    );
}

fn is_new(place: &'static Location<'static>) -> bool {
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    seen.len() < MOST_PER_RUN && seen.insert((place.file(), place.line()))
}

pub(crate) fn variants(error: &(dyn StdError + 'static)) -> String {
    std::iter::successors(Some(error), |error: &&(dyn StdError + 'static)| {
        (*error).source()
    })
    .filter_map(|error| variant(&format!("{error:?}")))
    .collect::<Vec<_>>()
    .join(" > ")
}

fn variant(debug: &str) -> Option<String> {
    let end = debug.find(|letter: char| !letter.is_ascii_alphanumeric())?;
    let (name, rest) = debug.split_at(end);
    let is_type = name.starts_with(|letter: char| letter.is_ascii_uppercase());
    (is_type && (rest.starts_with('(') || rest.starts_with(" { "))).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use std::{fmt, io};

    use super::*;

    #[derive(Debug)]
    enum Outer {
        Storage(io::Error),
    }

    impl fmt::Display for Outer {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "storage")
        }
    }

    impl StdError for Outer {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            let Self::Storage(error) = self;
            Some(error)
        }
    }

    #[test]
    fn a_handled_error_is_described_without_its_text() {
        let error = Outer::Storage(io::Error::other("@kay:example.org has no disk"));
        assert_eq!(variants(&error), "Storage > Custom");
        assert_eq!(variant("\"@kay:example.org\""), None);
        assert_eq!(variant("Kitchen is gone"), None);
        assert_eq!(variant("Kitchen"), None);
    }
}
