use std::{
    future::Future,
    path::{Path, PathBuf},
};

use gpui::App;
use kova_platform::page;

use super::{Pick, Place};
use crate::toast;

pub fn pick(
    what: Pick,
    _: &'static str,
    _: &App,
) -> impl Future<Output = Result<Vec<PathBuf>, String>> + use<> {
    page::pick_files(match what {
        Pick::File => page::Pick::File,
        Pick::Files => page::Pick::Files,
        Pick::Folders => page::Pick::Folder,
    })
}

// The browser asks for the place once the file is complete, if the person wants to be asked.
pub fn save_as(
    _: Place,
    name: &str,
    _: &App,
) -> impl Future<Output = Result<Option<PathBuf>, String>> + use<> {
    let path = page::saving_path(name);
    async move { path.map(Some).map_err(|error| error.to_string()) }
}

pub fn saved(path: &Path, cx: &mut App) {
    if let Err(error) = page::hand_over(path) {
        toast::report(format!("Couldn't save the file: {error}"), cx);
    }
}
