use std::{cell::RefCell, sync::Arc};

use gpui::{App, Global, SharedString};
use kova_core::Policies;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub struct BlockLists {
    policies: Arc<Policies>,
    people: RefCell<FxHashMap<Arc<str>, Option<SharedString>>>,
}

impl Global for BlockLists {}

pub fn set(policies: Arc<Policies>, cx: &mut App) {
    cx.set_global(BlockLists {
        policies,
        people: RefCell::default(),
    });
}

pub fn policies(cx: &App) -> Arc<Policies> {
    cx.try_global::<BlockLists>()
        .map(|lists| lists.policies.clone())
        .unwrap_or_default()
}

pub fn person(user_id: &Arc<str>, cx: &App) -> Option<SharedString> {
    let lists = cx.try_global::<BlockLists>()?;
    if lists.policies.rules.is_empty() {
        return None;
    }
    if let Some(known) = lists.people.borrow().get(user_id) {
        return known.clone();
    }
    let reason = lists
        .policies
        .blocked_user(user_id)
        .map(|rule| lists.policies.describe(rule).into());
    lists
        .people
        .borrow_mut()
        .insert(user_id.clone(), reason.clone());
    reason
}

pub fn room(room_id: &str, cx: &App) -> Option<SharedString> {
    let policies = policies(cx);
    let rule = policies.blocked_room(room_id)?;
    Some(policies.describe(rule).into())
}
