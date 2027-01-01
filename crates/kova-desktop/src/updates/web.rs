use std::future::Future;

use kova_core::{Client, NewVersion};
use kova_platform::page;

/// The server of the page installs new versions, and a reload starts them.
pub struct Installer;

impl Installer {
    pub fn find() -> Option<Self> {
        Some(Self)
    }

    pub fn fetch(&self, tag: &str) -> Result<Option<String>, String> {
        Ok(Some(tag.to_owned()))
    }
}

// The server of the page knows, so the client has nobody to ask.
pub fn newer_version(
    _: &Client,
) -> impl Future<Output = Result<Option<NewVersion>, String>> + use<> {
    async {
        let build = page::newer_build().await?;
        Ok(build.map(|build| NewVersion {
            version: build.as_str().into(),
            tag: build.into(),
        }))
    }
}
