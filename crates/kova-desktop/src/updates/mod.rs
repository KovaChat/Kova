#[cfg_attr(target_family = "wasm", path = "web.rs")]
#[cfg_attr(
    not(any(target_os = "windows", target_family = "wasm")),
    path = "not_installed.rs"
)]
mod installer;
mod notice;

use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{App, FutureExt, Global, SharedString};

#[cfg(not(target_family = "wasm"))]
use kova_core::UpdateChannel;
use kova_core::{Client, NewVersion};

#[cfg(not(target_family = "wasm"))]
use crate::BACKGROUND_FLAG;
#[cfg(not(target_family = "wasm"))]
use crate::errors;
use crate::settings::Settings;

use installer::Installer;

#[cfg(not(target_family = "wasm"))]
pub use installer::run_hooks;
pub use notice::{open_download, render as render_notice};

const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const FETCH_LIMIT: Duration = Duration::from_secs(30 * 60);
const TOO_SLOW: &str = "The download took too long. Try again later.";

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    Newest,
    Ready(SharedString),
    Failed(SharedString),
}

pub struct Updates {
    client: Rc<Client>,
    installer: Option<Arc<Installer>>,
    state: State,
    newer: Option<NewVersion>,
    running: bool,
    in_call: bool,
}

impl Global for Updates {}

#[cfg(not(target_family = "wasm"))]
pub fn install_waiting(channel: UpdateChannel, background: bool) -> bool {
    let arguments: &[&str] = if background { &[BACKGROUND_FLAG] } else { &[] };
    Installer::find().is_some_and(|installer| installer.install(channel, arguments) == Ok(true))
}

pub fn start(client: Rc<Client>, cx: &mut App) {
    let installer = Installer::find().map(Arc::new);
    let installed = installer.is_some();
    cx.set_global(Updates {
        client,
        installer,
        state: State::Idle,
        newer: None,
        running: false,
        in_call: false,
    });
    cx.spawn(async move |cx| {
        loop {
            cx.update(|cx| {
                if installed || cx.global::<Settings>().version_notices {
                    fetch(cx);
                }
            });
            cx.background_executor().timer(CHECK_INTERVAL).await;
        }
    })
    .detach();
}

pub fn channel_changed(cx: &mut App) {
    let updates = cx.global_mut::<Updates>();
    updates.newer = None;
    updates.state = State::Idle;
    if updates.installer.is_some() || cx.global::<Settings>().version_notices {
        check(cx);
    }
}

pub fn state(cx: &App) -> State {
    cx.global::<Updates>().state.clone()
}

pub fn installs_itself(cx: &App) -> bool {
    cx.global::<Updates>().installer.is_some()
}

pub fn newer(cx: &App) -> Option<NewVersion> {
    cx.global::<Updates>().newer.clone()
}

pub fn can_restart(cx: &App) -> bool {
    !cx.global::<Updates>().in_call
}

pub fn set_in_call(in_call: bool, cx: &mut App) {
    if cx.global::<Updates>().in_call != in_call {
        cx.global_mut::<Updates>().in_call = in_call;
    }
}

pub fn check(cx: &mut App) {
    cx.global_mut::<Updates>().state = State::Checking;
    fetch(cx);
}

#[cfg(target_family = "wasm")]
pub fn restart(cx: &mut App) {
    if !can_restart(cx) {
        return;
    }
    cx.spawn(async move |cx| {
        if let Err(error) = kova_platform::page::reload().await {
            cx.update(|cx| cx.global_mut::<Updates>().state = State::Failed(error.into()));
        }
    })
    .detach();
}

#[cfg(not(target_family = "wasm"))]
pub fn restart(cx: &mut App) {
    let updates = cx.global::<Updates>();
    let Some(installer) = updates.installer.as_ref().filter(|_| !updates.in_call) else {
        return;
    };
    let channel = cx.global::<Settings>().update_channel;
    match installer.install(channel, &[]) {
        Ok(true) => cx.quit(),
        Ok(false) => check(cx),
        Err(error) => cx.global_mut::<Updates>().state = State::Failed(error.into()),
    }
}

fn fetch(cx: &mut App) {
    let channel = cx.global::<Settings>().update_channel;
    let updates = cx.global_mut::<Updates>();
    if std::mem::replace(&mut updates.running, true) {
        return;
    }
    let installer = updates.installer.clone();
    #[cfg(not(target_family = "wasm"))]
    let found = {
        let found = updates.client.newer_version(channel);
        async move {
            found
                .await
                .map_err(|error| errors::sentence(&error).to_string())
        }
    };
    #[cfg(target_family = "wasm")]
    let found = installer::newer_version(&updates.client);
    cx.spawn(async move |cx| {
        let found = found.await;
        let fetched = match (&found, installer) {
            (Err(error), _) => Err(error.clone()),
            (Ok(None), _) | (_, None) => Ok(None),
            (Ok(Some(newer)), Some(installer)) => {
                let tag = newer.tag.clone();
                cx.background_executor()
                    .spawn(async move { installer.fetch(&tag) })
                    .with_timeout(FETCH_LIMIT, cx.background_executor())
                    .await
                    .unwrap_or_else(|_| Err(TOO_SLOW.into()))
            }
        };
        cx.update(|cx| {
            let chosen = cx.global::<Settings>().update_channel;
            let updates = cx.global_mut::<Updates>();
            updates.running = false;
            if chosen != channel {
                return fetch(cx);
            }
            if let Ok(newer) = found {
                updates.newer = newer;
            }
            updates.state = after(updates.state.clone(), fetched);
        });
    })
    .detach();
}

fn after(before: State, fetched: Result<Option<String>, String>) -> State {
    match fetched {
        Ok(Some(version)) => State::Ready(version.into()),
        Ok(None) if before == State::Checking => State::Newest,
        Err(error) if before == State::Checking => State::Failed(error.into()),
        Ok(None) | Err(_) => before,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_check_by_hand_reports_that_nothing_was_found() {
        let ready = State::Ready("0.2.0".into());
        let failed = || Err("offline".to_owned());
        assert_eq!(after(State::Idle, Ok(Some("0.2.0".into()))), ready);
        assert_eq!(after(State::Idle, failed()), State::Idle);
        assert_eq!(after(ready.clone(), failed()), ready);
        assert_eq!(
            after(State::Checking, failed()),
            State::Failed("offline".into())
        );
        assert_eq!(after(State::Checking, Ok(None)), State::Newest);
    }
}
