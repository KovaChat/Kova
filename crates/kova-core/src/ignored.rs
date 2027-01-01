use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{OwnedMxcUri, OwnedUserId, UserId},
};
use tokio::sync::mpsc::UnboundedSender;

use crate::one_line::name_or;
use crate::{Error, Event, Person, avatar};

pub(crate) async fn forward(client: Client, events: UnboundedSender<Event>) {
    let mut changes = client.subscribe_to_ignore_user_list_changes();
    let mut users = changes.get();
    loop {
        let list = users.iter().map(|user| Arc::from(user.as_str())).collect();
        if events.send(Event::IgnoredUsers(list)).is_err() {
            return;
        }
        match changes.next().await {
            Some(next) => users = next,
            None => return,
        }
    }
}

pub(crate) async fn load_people(client: &Client) -> Vec<Person> {
    let users = client.subscribe_to_ignore_user_list_changes().get();
    let mut people = Vec::with_capacity(users.len());
    for user in users {
        let profile = match UserId::parse(user.as_str()) {
            Ok(id) => client.account().fetch_user_profile_of(&id).await.ok(),
            Err(_) => None,
        };
        let text = |key: &str| {
            profile
                .as_ref()
                .and_then(|profile| profile.get(key)?.as_str().map(str::to_owned))
        };
        people.push(Person {
            name: name_or(&text("displayname").unwrap_or_default(), user.as_str()),
            avatar: text("avatar_url")
                .and_then(|uri| avatar::media_ref(Some(&OwnedMxcUri::from(uri)))),
            user_id: user.as_str().into(),
        });
    }
    people
}

pub(crate) fn set(
    client: &Client,
    user_id: Arc<str>,
    ignored: bool,
    events: &UnboundedSender<Event>,
) {
    let (client, events) = (client.clone(), events.clone());
    kova_platform::task::spawn(async move {
        let action = if ignored {
            "ignore the user"
        } else {
            "stop ignoring the user"
        };
        let Ok(user) = OwnedUserId::try_from(&*user_id) else {
            return;
        };
        let account = client.account();
        let result = if ignored {
            account.ignore_user(&user).await
        } else {
            account.unignore_user(&user).await
        };
        if let Err(error) = result {
            let _ = events.send(Event::Failed(Error::matrix(action)(&error)));
        }
    });
}
