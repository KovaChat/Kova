#[cfg(not(target_family = "wasm"))]
#[path = "files/native.rs"]
mod system;
#[cfg(target_family = "wasm")]
#[path = "files/web.rs"]
mod system;

use std::path::PathBuf;

use gpui::Context;
use kova_core::one_line;

use crate::toast;

pub use system::saved;

const LONGEST_STEM: usize = 180;
const LONGEST_EXTENSION: usize = 12;
const UNNAMED: &str = "file";

pub enum Place {
    Documents,
    Downloads,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    File,
    Files,
    Folders,
}

pub fn pick<T: 'static>(
    what: Pick,
    label: &'static str,
    cx: &mut Context<T>,
    picked: impl FnOnce(&mut T, Vec<PathBuf>, &mut Context<T>) + 'static,
) {
    let receiver = system::pick(what, label, cx);
    cx.spawn(async move |this, cx| {
        let answer = receiver.await;
        let _ = this.update(cx, |this, cx| match answer {
            Ok(paths) if !paths.is_empty() => picked(this, paths, cx),
            Ok(_) => {}
            Err(problem) => toast::report(problem, cx),
        });
    })
    .detach();
}

pub fn pick_one<T: 'static>(
    label: &'static str,
    cx: &mut Context<T>,
    picked: impl FnOnce(&mut T, PathBuf, &mut Context<T>) + 'static,
) {
    pick(Pick::File, label, cx, |this, mut paths, cx| {
        picked(this, paths.remove(0), cx)
    });
}

fn suggested_name(name: &str) -> String {
    let name = one_line(name).replace(['/', '\\'], "_");
    let name = name.trim_start_matches('.');
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if extension.len() <= LONGEST_EXTENSION => (stem, extension),
        _ => (name, ""),
    };
    let end = (0..=stem.len().min(LONGEST_STEM))
        .rev()
        .find(|end| stem.is_char_boundary(*end))
        .unwrap_or_default();
    match (&stem[..end], extension) {
        ("", "") => UNNAMED.to_owned(),
        (stem, "") => stem.to_owned(),
        (stem, extension) => format!("{stem}.{extension}"),
    }
}

pub fn save_as<T: 'static>(
    place: Place,
    name: &str,
    cx: &mut Context<T>,
    picked: impl FnOnce(&mut T, PathBuf) + 'static,
) {
    let receiver = system::save_as(place, &suggested_name(name), cx);
    cx.spawn(async move |this, cx| {
        let answer = receiver.await;
        let _ = this.update(cx, |this, cx| match answer {
            Ok(Some(path)) => picked(this, path),
            Ok(None) => {}
            Err(problem) => toast::report(problem, cx),
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggested_names_stay_in_the_folder_and_keep_their_ending() {
        assert_eq!(suggested_name("photo.png"), "photo.png");
        assert_eq!(suggested_name("../../.bash\nrc"), "_.._.bash rc");
        assert_eq!(suggested_name(".."), UNNAMED);
        assert_eq!(suggested_name("\n"), UNNAMED);
        let long = suggested_name(&format!("{}.tar", "\u{e9}".repeat(300)));
        assert!(long.len() <= LONGEST_STEM + 4 && long.ends_with(".tar"));
    }
}
