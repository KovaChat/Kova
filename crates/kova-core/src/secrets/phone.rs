use std::sync::{Arc, OnceLock};

use super::SecretKind;

pub trait SecretStore: Send + Sync {
    fn load(&self, name: String) -> Option<String>;
    fn store(&self, name: String, value: String) -> bool;
    fn delete(&self, name: String);
}

static STORE: OnceLock<Arc<dyn SecretStore>> = OnceLock::new();

pub fn set_store(store: Arc<dyn SecretStore>) {
    let _ = STORE.set(store);
}

fn name(kind: SecretKind, account: &str) -> String {
    let kind = match kind {
        SecretKind::Session => "session",
        SecretKind::RecoveryKey => "recovery-key",
        SecretKind::KlipyKey => "klipy-key",
    };
    format!("{kind}/{account}")
}

async fn with_store<T: Default + Send + 'static>(
    work: impl FnOnce(&dyn SecretStore) -> T + Send + 'static,
) -> T {
    let Some(store) = STORE.get().cloned() else {
        return T::default();
    };
    kova_platform::task::spawn_blocking(move || work(&*store))
        .await
        .unwrap_or_default()
}

pub(crate) async fn are_available() -> bool {
    STORE.get().is_some()
}

pub(crate) async fn load(kind: SecretKind, account: &str) -> Option<String> {
    let name = name(kind, account);
    with_store(move |store| store.load(name)).await
}

pub(crate) async fn store(kind: SecretKind, account: &str, value: &str) -> bool {
    let (name, value) = (name(kind, account), value.to_owned());
    with_store(move |store| store.store(name, value)).await
}

pub(crate) async fn delete(kind: SecretKind, account: &str) {
    let name = name(kind, account);
    with_store(move |store| store.delete(name)).await;
}
