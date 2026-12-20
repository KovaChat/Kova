use tokio::sync::oneshot;

use crate::{awake, browser, quiet};

use super::{Client, command::Command};

impl Client {
    pub fn set_awake(&self, awake: bool) {
        awake::set(awake);
    }

    pub fn set_quiet_beside_computer(&self, quiet: bool) {
        quiet::set_quiet_beside_computer(quiet);
    }

    pub fn reconnect(&self) {
        self.command(Command::Reconnect);
    }

    pub fn register_push(&self, token: String) {
        self.command(Command::RegisterPush(token));
    }

    pub async fn pushed(&self, room_id: String, event_id: String) -> bool {
        let (done, settled) = oneshot::channel();
        self.command(Command::Pushed {
            room_id,
            event_id,
            done,
        });
        settled.await.unwrap_or(false)
    }

    pub fn browser_returned(&self, url: &str) -> bool {
        browser::returned(url)
    }
}
