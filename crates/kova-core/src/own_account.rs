use std::sync::Arc;

use matrix_sdk::{Client, ruma::OwnedMxcUri};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Event, avatar, engine::Signal, one_line::line};

const OWN_NAME_KEY: &[u8] = b"dev.kova.own_name";
pub(crate) const PICTURE_SIZE: u32 = 256;

#[derive(Clone)]
pub(crate) struct OwnAccount {
    pub client: Client,
    pub account_id: String,
    pub signals: UnboundedSender<Signal>,
    pub events: UnboundedSender<Event>,
}

pub(crate) struct OwnPicture {
    pub url: OwnedMxcUri,
    pub bytes: Option<Arc<[u8]>>,
}

impl OwnAccount {
    pub async fn announce(self) {
        let account = self.client.account();
        let store = self.client.state_store();
        let known_name = store
            .get_custom_value(OWN_NAME_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|bytes| String::from_utf8(bytes).ok());
        let known_avatar = account.get_cached_avatar_url().await.ok().flatten();
        if known_name.is_some() || known_avatar.is_some() {
            self.send(known_name.as_deref(), known_avatar.as_ref());
        }
        let name = match account.get_display_name().await {
            Ok(name) => {
                let known = name.clone().unwrap_or_default().into_bytes();
                let _ = store.set_custom_value(OWN_NAME_KEY, known).await;
                name
            }
            Err(_) => known_name,
        };
        let avatar = account.get_avatar_url().await.unwrap_or(known_avatar);
        self.send(name.as_deref(), avatar.as_ref());
        let picture = match avatar {
            Some(url) => {
                let media = avatar::media_ref(Some(&url)).expect("the picture has an address");
                let loaded = avatar::thumbnail(&self.client, &media, PICTURE_SIZE).await;
                Some(OwnPicture {
                    url,
                    bytes: loaded.ok().flatten(),
                })
            }
            None => None,
        };
        let _ = self.signals.send(Signal::OwnProfile {
            account_id: self.account_id,
            name: name.as_deref().and_then(line),
            picture,
        });
    }

    fn send(&self, name: Option<&str>, avatar: Option<&OwnedMxcUri>) {
        let _ = self.events.send(Event::Profile {
            name: name.and_then(line),
            avatar: avatar::media_ref(avatar.map(|uri| &**uri)),
        });
    }
}
