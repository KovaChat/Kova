#[cfg(feature = "mobile")]
mod phone;

#[derive(Clone, Copy)]
pub(crate) enum SecretKind {
    Session,
    RecoveryKey,
    KlipyKey,
}

#[cfg(all(target_os = "linux", not(feature = "mobile")))]
mod platform {
    use super::SecretKind;

    const APPLICATION: &str = "kova";

    impl SecretKind {
        fn name(self) -> &'static str {
            match self {
                Self::Session => "session",
                Self::RecoveryKey => "recovery-key",
                Self::KlipyKey => "klipy-key",
            }
        }

        fn label(self) -> &'static str {
            match self {
                Self::Session => "Kova session",
                Self::RecoveryKey => "Kova recovery key",
                Self::KlipyKey => "Kova Klipy API key",
            }
        }
    }

    fn attributes(kind: SecretKind, account: &str) -> [(&'static str, &str); 3] {
        [
            ("application", APPLICATION),
            ("kind", kind.name()),
            ("account", account),
        ]
    }

    pub(crate) async fn are_available() -> bool {
        oo7::Keyring::new().await.is_ok()
    }

    pub(crate) async fn load(kind: SecretKind, account: &str) -> Option<String> {
        let keyring = oo7::Keyring::new().await.ok()?;
        let _ = keyring.unlock().await;
        let items = keyring
            .search_items(&attributes(kind, account))
            .await
            .ok()?;
        let secret = items.first()?.secret().await.ok()?;
        String::from_utf8(secret.as_bytes().to_vec()).ok()
    }

    pub(crate) async fn store(kind: SecretKind, account: &str, value: &str) -> bool {
        let Ok(keyring) = oo7::Keyring::new().await else {
            return false;
        };
        let _ = keyring.unlock().await;
        keyring
            .create_item(kind.label(), &attributes(kind, account), value, true)
            .await
            .is_ok()
    }

    pub(crate) async fn delete(kind: SecretKind, account: &str) {
        if let Ok(keyring) = oo7::Keyring::new().await {
            let _ = keyring.delete(&attributes(kind, account)).await;
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn service(kind: SecretKind) -> &'static str {
    match kind {
        SecretKind::Session => "kova session",
        SecretKind::RecoveryKey => "kova recovery key",
        SecretKind::KlipyKey => "kova klipy key",
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };

    use super::{SecretKind, service};

    pub(crate) async fn are_available() -> bool {
        true
    }

    pub(crate) async fn load(kind: SecretKind, account: &str) -> Option<String> {
        String::from_utf8(get_generic_password(service(kind), account).ok()?).ok()
    }

    pub(crate) async fn store(kind: SecretKind, account: &str, value: &str) -> bool {
        set_generic_password(service(kind), account, value.as_bytes()).is_ok()
    }

    pub(crate) async fn delete(kind: SecretKind, account: &str) {
        let _ = delete_generic_password(service(kind), account);
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::sync::Once;

    use keyring_core::{Entry, set_default_store};
    use windows_native_keyring_store::Store;

    use super::{SecretKind, service};

    static STORE: Once = Once::new();

    fn entry(kind: SecretKind, account: &str) -> Option<Entry> {
        STORE.call_once(|| {
            if let Ok(store) = Store::new() {
                set_default_store(store);
            }
        });
        Entry::new(service(kind), account).ok()
    }

    pub(crate) async fn are_available() -> bool {
        true
    }

    pub(crate) async fn load(kind: SecretKind, account: &str) -> Option<String> {
        String::from_utf8(entry(kind, account)?.get_secret().ok()?).ok()
    }

    pub(crate) async fn store(kind: SecretKind, account: &str, value: &str) -> bool {
        entry(kind, account).is_some_and(|entry| entry.set_secret(value.as_bytes()).is_ok())
    }

    pub(crate) async fn delete(kind: SecretKind, account: &str) {
        if let Some(entry) = entry(kind, account) {
            let _ = entry.delete_credential();
        }
    }
}

#[cfg(all(
    not(feature = "mobile"),
    not(any(target_os = "linux", target_os = "windows", target_os = "macos"))
))]
compile_error!("this system needs the mobile feature, which brings a store for secrets");

#[cfg(feature = "mobile")]
pub use phone::{SecretStore, set_store};
#[cfg(feature = "mobile")]
pub(crate) use phone::{are_available, delete, load, store};
#[cfg(not(feature = "mobile"))]
pub(crate) use platform::{are_available, delete, load, store};
