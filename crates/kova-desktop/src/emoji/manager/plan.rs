use kova_platform::fs;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::{SharedString, UniformListScrollHandle};
use kova_core::{
    EditReport, MAX_IMAGE_BYTES, is_image_file, shortcode_from_file_name, shortcode_problem,
    unique_shortcode,
};
use rustc_hash::FxHashSet;

use super::bulk::size_label;
use super::problem_text;

pub struct Planned {
    pub(super) path: Arc<str>,
    pub(super) file: SharedString,
    pub(super) size: SharedString,
    pub(super) bytes: u64,
    pub(super) image: bool,
    pub(super) shortcode: String,
    pub(super) label: SharedString,
    pub(super) problem: Option<SharedString>,
}

pub struct Plan {
    pub(super) items: Vec<Planned>,
    pub(super) existing: FxHashSet<Arc<str>>,
    pub(super) focused: Option<usize>,
    pub(super) uploading: bool,
    pub(super) report: Option<Arc<EditReport>>,
    pub(super) scroll: UniformListScrollHandle,
}

impl Plan {
    pub(super) fn new(files: Vec<(PathBuf, u64)>, existing: FxHashSet<Arc<str>>) -> Self {
        let names: Vec<String> = files
            .iter()
            .map(|(path, _)| file_name(path).to_string())
            .collect();
        let codes = plan_shortcodes(&names, &existing);
        let items = files
            .into_iter()
            .zip(names)
            .zip(codes)
            .map(|(((path, bytes), name), shortcode)| Planned {
                image: is_image_file(&path),
                path: path.to_string_lossy().into(),
                file: name.into(),
                size: size_label(bytes).into(),
                bytes,
                label: format!(":{shortcode}:").into(),
                shortcode,
                problem: None,
            })
            .collect();
        let mut plan = Self {
            items,
            existing,
            focused: None,
            uploading: false,
            report: None,
            scroll: UniformListScrollHandle::new(),
        };
        plan.validate();
        plan
    }

    pub(super) fn validate(&mut self) {
        let codes: Vec<&str> = self
            .items
            .iter()
            .map(|item| item.shortcode.as_str())
            .collect();
        let problems: Vec<Option<SharedString>> = self
            .items
            .iter()
            .map(|item| {
                item_problem(
                    item.image,
                    item.bytes,
                    &item.shortcode,
                    &codes,
                    &self.existing,
                )
            })
            .collect();
        for (item, problem) in self.items.iter_mut().zip(problems) {
            item.problem = problem;
        }
    }

    pub(super) fn ready(&self) -> Vec<(String, PathBuf)> {
        self.items
            .iter()
            .filter(|item| item.problem.is_none())
            .map(|item| (item.shortcode.clone(), PathBuf::from(&*item.path)))
            .collect()
    }

    pub fn finished(&mut self, report: Arc<EditReport>) {
        self.uploading = false;
        self.report = Some(report);
    }
}

pub(super) fn collect(paths: Vec<PathBuf>) -> Vec<(PathBuf, u64)> {
    let mut files = Vec::new();
    for path in paths {
        if kova_platform::fs::is_dir(&path) {
            let mut found: Vec<PathBuf> = fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| kova_platform::fs::is_file(path) && is_image_file(path))
                .collect();
            found.sort();
            files.extend(found);
        } else {
            files.push(path);
        }
    }
    files
        .into_iter()
        .map(|path| {
            let bytes = fs::metadata(&path).map_or(0, |metadata| metadata.len());
            (path, bytes)
        })
        .collect()
}

pub(super) fn file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

pub(super) fn plan_shortcodes(names: &[String], existing: &FxHashSet<Arc<str>>) -> Vec<String> {
    let mut codes: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let code = unique_shortcode(&shortcode_from_file_name(name), |taken| {
            existing.contains(taken) || codes.iter().any(|code| code == taken)
        });
        codes.push(code);
    }
    codes
}

pub(super) fn item_problem(
    image: bool,
    bytes: u64,
    code: &str,
    codes: &[&str],
    existing: &FxHashSet<Arc<str>>,
) -> Option<SharedString> {
    if !image {
        return Some("Not a PNG, GIF, WebP or JPEG image.".into());
    }
    if bytes > MAX_IMAGE_BYTES {
        return Some(
            format!(
                "Too big at {}. The limit is {}.",
                size_label(bytes),
                size_label(MAX_IMAGE_BYTES)
            )
            .into(),
        );
    }
    if codes.iter().filter(|other| **other == code).count() > 1 {
        return Some(format!(":{code}: is in this list twice.").into());
    }
    shortcode_problem(code, existing.contains(code)).map(|problem| problem_text(problem, code))
}

#[cfg(test)]
mod tests {
    use super::{super::bulk::MEGABYTE, *};

    fn existing(codes: &[&str]) -> FxHashSet<Arc<str>> {
        codes.iter().map(|code| Arc::from(*code)).collect()
    }

    #[test]
    fn file_names_become_unique_shortcodes_within_the_batch_and_pack() {
        let names: Vec<String> = ["Blob Cat.png", "blob_cat.gif", "Party!.webp", "party.jpg"]
            .iter()
            .map(|name| name.to_string())
            .collect();
        assert_eq!(
            plan_shortcodes(&names, &existing(&["blob_cat"])),
            vec!["blob_cat_2", "blob_cat_3", "party", "party_2"]
        );
    }

    #[test]
    fn rows_with_problems_are_flagged() {
        let known = existing(&["taken"]);
        let codes = ["ok", "twice", "twice", "taken", "Bad"];
        let problem = |image, bytes, code| item_problem(image, bytes, code, &codes, &known);
        assert_eq!(problem(true, 10, "ok"), None);
        assert!(problem(false, 10, "ok").unwrap().starts_with("Not a PNG"));
        assert_eq!(
            problem(true, 3 * MEGABYTE, "ok").unwrap(),
            "Too big at 3.0 MB. The limit is 1.0 MB."
        );
        assert_eq!(
            problem(true, 10, "twice").unwrap(),
            ":twice: is in this list twice."
        );
        assert_eq!(
            problem(true, 10, "taken").unwrap(),
            ":taken: is already in this pack."
        );
        assert!(
            problem(true, 10, "Bad")
                .unwrap()
                .starts_with("Use lowercase")
        );
    }
}
