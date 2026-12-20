use matrix_sdk::ruma::OwnedUserId;

use crate::{
    Event,
    calls::{
        encryption::{IncomingKeys, KEY_RETRY_DELAY, KEY_USE_DELAY},
        keys::KeyEvent,
        state::MediaEncryption,
    },
};

use super::{Live, Timer};

pub(super) async fn next_key(keys: &mut Option<IncomingKeys>) -> Option<(OwnedUserId, KeyEvent)> {
    match keys {
        Some(keys) => keys.recv().await,
        None => std::future::pending().await,
    }
}

impl Live {
    pub(super) async fn distribute_keys(&mut self) {
        let Some(encryption) = &mut self.joined.encryption else {
            return;
        };
        match encryption
            .distribute(&self.joined.room, &self.memberships)
            .await
        {
            Ok(distributed) => {
                if let Some(index) = distributed.rotated {
                    self.schedule(KEY_USE_DELAY, Timer::UseKey(index));
                }
                if distributed.pending {
                    self.retry_keys();
                }
            }
            Err(error) => {
                let _ = self.events.send(Event::Failed(error));
                self.retry_keys();
            }
        }
    }

    fn retry_keys(&mut self) {
        if self.key_retries > 0 {
            self.key_retries -= 1;
            self.schedule(KEY_RETRY_DELAY, Timer::RetryKeys);
        }
    }

    pub(super) fn receive_key(&mut self, sender: &OwnedUserId, event: KeyEvent) {
        if let Some(encryption) = &mut self.joined.encryption
            && encryption.receive(sender, event)
        {
            self.emit();
        }
    }

    pub(super) fn encryption_state(
        &self,
        identity: &str,
        fallback: MediaEncryption,
    ) -> MediaEncryption {
        match self.joined.encryption {
            Some(_) => self
                .encryption_states
                .get(identity)
                .copied()
                .unwrap_or(fallback),
            None => MediaEncryption::Off,
        }
    }
}
