use std::sync::Arc;

use gpui::{App, Global, SharedString};
use kova_core::{AccountInfo, NicknameMap};

#[derive(Default)]
pub struct Nicknames(Arc<NicknameMap>);

impl Global for Nicknames {}

#[derive(Default)]
pub struct Ignored(Arc<[Arc<str>]>);

impl Global for Ignored {}

#[derive(Clone, Default)]
pub struct Accounts {
    pub list: Arc<[AccountInfo]>,
    pub active: Option<Arc<str>>,
}

impl Global for Accounts {}

pub fn accounts(cx: &App) -> Accounts {
    cx.try_global::<Accounts>().cloned().unwrap_or_default()
}

pub fn account_name(account: &AccountInfo) -> SharedString {
    account
        .name
        .clone()
        .map_or_else(|| local_part(&account.user_id), SharedString::from)
}

#[derive(Default)]
pub struct HomeserverAdmin(bool);

impl Global for HomeserverAdmin {}

pub fn set_homeserver_admin(admin: bool, cx: &mut App) {
    cx.set_global(HomeserverAdmin(admin));
}

pub fn is_homeserver_admin(cx: &App) -> bool {
    cx.try_global::<HomeserverAdmin>()
        .is_some_and(|admin| admin.0)
}

pub fn own_id(cx: &App) -> Option<Arc<str>> {
    let accounts = cx.try_global::<Accounts>()?;
    let active = accounts.active.as_ref()?;
    let account = accounts.list.iter().find(|account| &account.id == active)?;
    Some(account.user_id.clone())
}

pub fn local_part(user_id: &str) -> SharedString {
    let name = user_id.strip_prefix('@').unwrap_or(user_id);
    name.split(':').next().unwrap_or(name).to_owned().into()
}

pub fn set_ignored(users: Vec<Arc<str>>, cx: &mut App) {
    cx.set_global(Ignored(users.into()));
}

pub fn ignored(cx: &App) -> Arc<[Arc<str>]> {
    cx.try_global::<Ignored>()
        .map(|ignored| ignored.0.clone())
        .unwrap_or_else(|| Arc::new([]))
}

pub fn is_ignored(user_id: &str, cx: &App) -> bool {
    cx.try_global::<Ignored>()
        .is_some_and(|ignored| ignored.0.iter().any(|user| &**user == user_id))
}

pub fn set(nicknames: Arc<NicknameMap>, cx: &mut App) {
    cx.set_global(Nicknames(nicknames));
}

pub fn map(cx: &App) -> Arc<NicknameMap> {
    cx.try_global::<Nicknames>()
        .map(|nicknames| nicknames.0.clone())
        .unwrap_or_default()
}

pub fn nickname<'a>(user_id: &str, cx: &'a App) -> Option<&'a Arc<str>> {
    cx.try_global::<Nicknames>()?.0.get(user_id)
}

pub fn name(user_id: &str, fallback: impl Into<SharedString>, cx: &App) -> SharedString {
    resolve(nickname(user_id, cx), fallback)
}

pub fn room_name(
    direct_user: Option<&str>,
    fallback: impl Into<SharedString>,
    cx: &App,
) -> SharedString {
    resolve(direct_user.and_then(|user| nickname(user, cx)), fallback)
}

pub fn notification_title(
    sender_id: &str,
    sender_name: &str,
    room_name: &str,
    direct: bool,
    cx: &App,
) -> String {
    let sender = nickname(sender_id, cx).map_or(sender_name, |nickname| &**nickname);
    if direct {
        sender.to_owned()
    } else {
        format!("{sender} in {room_name}")
    }
}

fn resolve(nickname: Option<&Arc<str>>, fallback: impl Into<SharedString>) -> SharedString {
    nickname.map_or_else(|| fallback.into(), SharedString::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nicknames_replace_names_and_fall_back_to_the_display_name() {
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@bob:localhost".into(), "Bobby".into());
        let lookup = |user_id: &str| nicknames.get(user_id);
        assert_eq!(resolve(lookup("@bob:localhost"), "Bob").as_ref(), "Bobby");
        assert_eq!(
            resolve(lookup("@carol:localhost"), "Carol").as_ref(),
            "Carol"
        );
    }
}
