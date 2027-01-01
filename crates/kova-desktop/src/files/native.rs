use std::{
    future::Future,
    path::{Path, PathBuf},
};

use gpui::{App, PathPromptOptions};

use super::{Pick, Place};

const NO_PICKER: &str =
    "Couldn't open the file picker. On Linux, check that a desktop portal is installed.";

pub fn pick(
    what: Pick,
    label: &'static str,
    cx: &App,
) -> impl Future<Output = Result<Vec<PathBuf>, &'static str>> + use<> {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: what != Pick::Folders,
        directories: what == Pick::Folders,
        multiple: what != Pick::File,
        prompt: Some(label.into()),
    });
    async move {
        match receiver.await {
            Ok(Ok(paths)) => Ok(paths.unwrap_or_default()),
            Ok(Err(_)) => Err(NO_PICKER),
            Err(_) => Ok(Vec::new()),
        }
    }
}

pub fn save_as(
    place: Place,
    name: &str,
    cx: &App,
) -> impl Future<Output = Result<Option<PathBuf>, &'static str>> + use<> {
    let directory = match place {
        Place::Documents => dirs::document_dir(),
        Place::Downloads => dirs::download_dir(),
    };
    let directory = directory.or_else(dirs::home_dir).unwrap_or_default();
    let receiver = cx.prompt_for_new_path(&directory, Some(name));
    async move {
        match receiver.await {
            Ok(Ok(path)) => Ok(path),
            Ok(Err(_)) => Err(NO_PICKER),
            Err(_) => Ok(None),
        }
    }
}

/// A saved file is already where the person wanted it.
pub fn saved(_: &Path, _: &mut App) {}
