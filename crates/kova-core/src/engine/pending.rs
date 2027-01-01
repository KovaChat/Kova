use kova_platform::task::JoinHandle;
use matrix_sdk::Client;

use crate::{
    Error, Event,
    login::{Login, LoginMethod},
    storage::AccountStorage,
};

use super::{Engine, Signal};

pub(super) struct PendingLogin {
    pub(super) account: AccountStorage,
    pub(super) new: bool,
    task: JoinHandle<()>,
}

impl Engine {
    pub(super) async fn login(&mut self, homeserver: String, method: LoginMethod) {
        let account = match self.storage.new_account() {
            Ok(account) => account,
            Err(error) => return self.send(Event::LoginFailed(error)),
        };
        let login = self.login_for(&account).await;
        self.await_login(account, true, async move {
            login.new_account(&homeserver, method).await
        });
    }

    pub(super) async fn login_again(&mut self, method: LoginMethod) {
        let Some(id) = self
            .accounts
            .active
            .clone()
            .filter(|_| self.session.is_none())
        else {
            return;
        };
        let account = self.storage.account(&id);
        let saved = match account.load().await {
            Ok(Some(saved)) => saved,
            Ok(None) => return self.send(Event::LoginRequired),
            Err(error) => return self.send(Event::LoginFailed(error)),
        };
        let login = self.login_for(&account).await;
        self.await_login(
            account,
            false,
            async move { login.again(saved, method).await },
        );
    }

    async fn login_for(&mut self, account: &AccountStorage) -> Login {
        self.cancel_login().await;
        Login {
            storage: account.clone(),
            auth: self.auth.clone(),
            qr: self.qr.clone(),
            events: self.events.clone(),
        }
    }

    fn await_login(
        &mut self,
        account: AccountStorage,
        new: bool,
        work: impl Future<Output = Result<Client, Error>> + matrix_sdk::SendOutsideWasm + 'static,
    ) {
        let (signals, storage) = (self.signals.clone(), account.clone());
        let task = kova_platform::task::spawn(async move {
            let _ = signals.send(match work.await {
                Ok(client) => Signal::LoggedIn {
                    account: storage,
                    client,
                },
                Err(error) => Signal::LoginFailed(error),
            });
        });
        self.pending = Some(PendingLogin { account, new, task });
    }

    pub(super) async fn cancel_login(&mut self) {
        self.qr.cancel();
        if let Some(pending) = self.pending.take() {
            pending.task.abort();
            let _ = pending.task.await;
            if pending.new {
                let _ = pending.account.clear().await;
            }
        }
    }
}
