use std::{collections::BTreeMap, rc::Rc, sync::Arc};

use gpui::{App, Global};
use kova_core::{Client, DEFAULT_VOLUME, PersonVolume};

use crate::{settings::Settings, toast};

pub type SavedVolumes = BTreeMap<String, PersonVolume>;

pub struct Volumes {
    client: Rc<Client>,
    people: SavedVolumes,
}

impl Global for Volumes {}

impl Volumes {
    fn send(&self) {
        let people = self
            .people
            .iter()
            .map(|(user_id, volume)| (Arc::from(user_id.as_str()), *volume))
            .collect();
        self.client.set_person_volumes(people);
    }
}

pub fn start(client: Rc<Client>, cx: &mut App) {
    let volumes = Volumes {
        client,
        people: cx.global::<Settings>().call_volumes.clone(),
    };
    volumes.send();
    cx.set_global(volumes);
}

pub fn of(user_id: &str, cx: &App) -> PersonVolume {
    let people = &cx.global::<Volumes>().people;
    people.get(user_id).copied().unwrap_or_default()
}

fn change(user_id: &str, change: impl FnOnce(&mut PersonVolume), cx: &mut App) {
    let before = of(user_id, cx);
    let mut volume = before;
    change(&mut volume);
    if volume == before {
        return;
    }
    let volumes = cx.global_mut::<Volumes>();
    if volume == PersonVolume::default() {
        volumes.people.remove(user_id);
    } else {
        volumes.people.insert(user_id.to_owned(), volume);
    }
    volumes.send();
}

pub fn set_voice(user_id: &str, volume: u32, cx: &mut App) {
    change(user_id, |person| person.voice = volume, cx);
}

pub fn set_stream(user_id: &str, volume: u32, cx: &mut App) {
    change(user_id, |person| person.stream = volume, cx);
}

pub fn set_soundboard(user_id: &str, volume: u32, cx: &mut App) {
    change(user_id, |person| person.soundboard = volume, cx);
}

pub fn toggle_muted(user_id: &str, cx: &mut App) {
    change(user_id, |person| person.muted = !person.muted, cx);
    save(cx);
}

pub fn toggle_stream(user_id: &str, cx: &mut App) {
    change(
        user_id,
        |person| {
            person.stream = if person.stream == 0 {
                DEFAULT_VOLUME
            } else {
                0
            }
        },
        cx,
    );
    save(cx);
}

pub fn save(cx: &mut App) {
    let mut settings = cx.global::<Settings>().clone();
    settings.call_volumes = cx.global::<Volumes>().people.clone();
    if let Err(error) = settings.save() {
        toast::report(format!("Couldn't save settings: {error}"), cx);
    }
    cx.set_global(settings);
}
