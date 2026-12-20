mod accounts;
mod calls;
mod general;
mod phone;
mod rooms;

use std::{fmt, sync::Arc, thread};

use crate::{cross::FromCore, types::Event};

const MOST_EVENTS: usize = 64;

#[derive(uniffi::Object)]
pub struct Client(kova_core::Client);

#[derive(uniffi::Record)]
pub struct Folders {
    pub data: String,
    pub cache: String,
}

#[uniffi::export(with_foreign)]
pub trait SecretStore: Send + Sync {
    fn load(&self, name: String) -> Option<String>;
    fn store(&self, name: String, value: String) -> bool;
    fn delete(&self, name: String);
}

struct Secrets(Arc<dyn SecretStore>);

impl kova_core::SecretStore for Secrets {
    fn load(&self, name: String) -> Option<String> {
        self.0.load(name)
    }

    fn store(&self, name: String, value: String) -> bool {
        self.0.store(name, value)
    }

    fn delete(&self, name: String) {
        self.0.delete(name);
    }
}

#[uniffi::export(with_foreign)]
pub trait EventListener: Send + Sync {
    fn on_events(&self, events: Vec<Event>);
}

#[derive(Debug, uniffi::Error)]
pub enum StartError {
    Failed { reason: String },
}

impl fmt::Display for StartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Failed { reason } = self;
        formatter.write_str(reason)
    }
}

impl std::error::Error for StartError {}

#[uniffi::export]
impl Client {
    #[uniffi::constructor]
    pub fn open(
        folders: Folders,
        secrets: Arc<dyn SecretStore>,
        listener: Arc<dyn EventListener>,
    ) -> Result<Arc<Self>, StartError> {
        kova_core::set_folders(folders.data.into(), folders.cache.into());
        kova_core::set_secret_store(Arc::new(Secrets(secrets)));
        let (client, mut events) =
            kova_core::Client::start().map_err(|error| StartError::Failed {
                reason: error.sentence(),
            })?;
        thread::Builder::new()
            .name("events".into())
            .spawn(move || {
                let mut batch = Vec::new();
                while events.blocking_recv_many(&mut batch, MOST_EVENTS) > 0 {
                    listener.on_events(Vec::from_core(std::mem::take(&mut batch)));
                }
            })
            .map_err(|error| StartError::Failed {
                reason: error.to_string(),
            })?;
        Ok(Arc::new(Self(client)))
    }
}
