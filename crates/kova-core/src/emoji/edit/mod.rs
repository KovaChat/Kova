mod images;
mod pack;
mod report;
mod writer;

use std::{path::PathBuf, sync::Arc};

use super::PackUsage;

pub use images::ExistingImage;
pub use report::EditReport;
pub(super) use writer::Writer;

#[derive(Debug)]
pub enum PackEdit {
    Rename(String),
    SetAvatar(PathBuf),
    SetUsage(PackUsage),
    RenameEmoji {
        from: Arc<str>,
        to: String,
    },
    SetBody {
        shortcode: Arc<str>,
        body: String,
    },
    ReplaceImage {
        shortcode: Arc<str>,
        path: PathBuf,
    },
    Remove(Vec<Arc<str>>),
    Upload(Vec<(String, PathBuf)>),
    AddExisting {
        shortcode: String,
        image: ExistingImage,
    },
    Delete,
}
