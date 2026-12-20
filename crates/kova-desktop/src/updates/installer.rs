use kova_core::UpdateChannel;
use velopack::{
    Error, UpdateCheck, UpdateManager, VelopackApp, VelopackAsset, sources::HttpSource,
};

use crate::{APP_ID, autostart};

const DOWNLOADS: &str = "https://github.com/KovaChat/Kova/releases/download";
const ANY_TAG: &str = "";
const HTTP_STATUS: &str = "http status: ";
const NOT_FOUND: &str = "http status: 404";
const TEST_SOURCE: Option<&str> = option_env!("KOVA_TEST_UPDATE_SOURCE");

pub struct Installer(UpdateManager);

pub fn run_hooks() -> bool {
    let mut restarted = false;
    VelopackApp::build()
        .set_auto_apply_on_startup(false)
        .set_app_user_model_id(APP_ID)
        .on_before_uninstall_fast_callback(|_| autostart::forget_this_copy())
        .on_restarted(|_| restarted = true)
        .run();
    restarted
}

impl Installer {
    pub fn find() -> Option<Self> {
        let manager = manager(ANY_TAG).ok()?;
        (!manager.get_is_portable()).then_some(Self(manager))
    }

    pub fn fetch(&self, tag: &str) -> Result<Option<String>, String> {
        let manager = manager(tag).map_err(describe)?;
        match manager.check_for_updates().map_err(describe)? {
            UpdateCheck::UpdateAvailable(update) => {
                manager.download_updates(&update, None).map_err(describe)?;
                Ok(Some(update.TargetFullRelease.Version))
            }
            UpdateCheck::NoUpdateAvailable | UpdateCheck::RemoteIsEmpty => Ok(None),
        }
    }

    pub fn install(&self, channel: UpdateChannel, arguments: &[&str]) -> Result<bool, String> {
        let waiting: Option<VelopackAsset> = self.0.get_update_pending_restart();
        let Some(update) = waiting.filter(|update| channel.offers(&update.Version)) else {
            return Ok(false);
        };
        self.0
            .wait_exit_then_apply_updates(&update, true, true, arguments)
            .map(|()| true)
            .map_err(|error| error.to_string())
    }
}

fn manager(tag: &str) -> Result<UpdateManager, Error> {
    let source = TEST_SOURCE.map_or_else(|| format!("{DOWNLOADS}/{tag}"), str::to_owned);
    UpdateManager::new(HttpSource::new(source), None, None)
}

fn describe(error: Error) -> String {
    let Error::Network(error) = error else {
        return format!("The update could not be saved: {error}.");
    };
    let error = error.to_string();
    if error.contains(NOT_FOUND) {
        "There is no release to download yet.".into()
    } else if error.contains(HTTP_STATUS) {
        "The download page answered with an error. Try again later.".into()
    } else {
        "Check your connection and try again.".into()
    }
}
