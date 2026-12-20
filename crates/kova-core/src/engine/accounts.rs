use std::sync::Arc;

use matrix_sdk::Client;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::{
    AccountInfo, Error, Event, avatar,
    client::Command,
    login::Login,
    own_account::OwnPicture,
    session::Session,
    storage::{AccountStorage, SavedSession, Storage},
};

use super::Engine;

pub(super) async fn unlock(
    storage: &Storage,
    commands: &mut UnboundedReceiver<Command>,
    events: &UnboundedSender<Event>,
) -> bool {
    let mut wrong_password = false;
    while storage.is_locked() {
        let _ = events.send(Event::StorageLocked { wrong_password });
        let result = loop {
            match commands.recv().await {
                Some(Command::UnlockStorage(password)) => break storage.unlock(password).await,
                Some(Command::ForgetLockedStorage) => {
                    break storage.forget_locked().await.map(|()| true);
                }
                Some(Command::Shutdown(done)) => {
                    let _ = done.send(());
                    return false;
                }
                None => return false,
                Some(_) => {}
            }
        };
        match result {
            Ok(unlocked) => wrong_password = !unlocked,
            Err(error) => {
                let _ = events.send(Event::Failed(error));
            }
        }
    }
    true
}

impl Engine {
    pub(super) async fn close_session(&mut self) {
        if let Some(previous) = self.session.take() {
            previous.shutdown().await;
        }
    }

    pub(super) async fn start(
        &self,
        account: &AccountStorage,
        client: Client,
    ) -> Result<Session, Error> {
        Session::start(
            account,
            client,
            self.auth.clone(),
            &self.events,
            self.signals.clone(),
        )
        .await
    }

    pub(super) async fn restore(&mut self) {
        let Some(id) = self.accounts.active.clone() else {
            return self.send(Event::LoginRequired);
        };
        let account = self.storage.account(&id);
        let restored = match account.load().await {
            Ok(Some(saved)) => self.resume(&account, saved).await.map(Some),
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        };
        match restored {
            Ok(Some(session)) => self.session = Some(session),
            Ok(None) => self.send(Event::LoginRequired),
            Err(error) => {
                self.send(Event::Failed(error));
                self.send(Event::LoginRequired);
            }
        }
    }

    async fn resume(
        &self,
        account: &AccountStorage,
        saved: SavedSession,
    ) -> Result<Session, Error> {
        let login = Login {
            storage: account.clone(),
            auth: self.auth.clone(),
            qr: self.qr.clone(),
            events: self.events.clone(),
        };
        let client = login.restore(saved).await?;
        self.start(account, client).await
    }

    pub(super) async fn log_out(&mut self, everywhere: bool) {
        let Some(ended) = self.session.take() else {
            return;
        };
        if let Some(id) = self.accounts.active.clone() {
            if let Err(error) = ended.logout(&self.storage.account(&id), everywhere).await {
                self.send(Event::Failed(error));
            }
            self.accounts.remove(&id);
            self.save_accounts();
        }
        self.send(Event::LoggedOut);
        self.restore().await;
    }

    pub(super) fn own_profile(
        &mut self,
        id: &str,
        name: Option<Arc<str>>,
        picture: Option<OwnPicture>,
    ) {
        let Some(record) = self
            .accounts
            .accounts
            .iter_mut()
            .find(|record| record.id == id)
        else {
            return;
        };
        let name = name.as_deref().map(str::to_owned);
        let avatar = picture.as_ref().map(|picture| picture.url.to_string());
        let bytes = picture.and_then(|picture| picture.bytes);
        let same_picture = record.avatar == avatar;
        let changed = !same_picture || record.name != name;
        record.name = name;
        record.avatar = avatar;
        if (bytes.is_some() || !same_picture)
            && let Err(error) = self.storage.account(id).save_picture(bytes.as_deref())
        {
            self.send(Event::Failed(error));
        }
        if changed {
            self.save_accounts();
        }
    }

    pub(super) fn save_accounts(&self) {
        if let Err(error) = self.storage.save_accounts(&self.accounts) {
            self.send(Event::Failed(error));
        }
        self.send_accounts();
    }

    pub(super) fn send_accounts(&self) {
        self.send(Event::Accounts {
            accounts: self
                .accounts
                .accounts
                .iter()
                .map(|account| AccountInfo {
                    id: account.id.as_str().into(),
                    user_id: account.user_id.as_str().into(),
                    homeserver: account.homeserver.as_str().into(),
                    name: account.name.as_deref().map(Arc::from),
                    avatar: account
                        .avatar
                        .as_deref()
                        .and_then(|url| avatar::media_ref(Some(url.into()))),
                })
                .collect(),
            active: self.accounts.active.as_deref().map(Arc::from),
        });
    }
}
