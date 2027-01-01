use crate::{js, object::Object, prelude::ParticipantIdentity, room::Room};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncryptionType {
    Gcm,
}

#[derive(Clone, Debug)]
pub struct E2eeOptions {
    pub encryption_type: EncryptionType,
    pub key_provider: key_provider::KeyProvider,
}

pub struct E2eeManager {
    pub(crate) room: Room,
}

impl E2eeManager {
    pub fn frame_cryptors(&self) -> Vec<((ParticipantIdentity, String), FrameCryptor)> {
        let identity = self.room.local_participant().identity();
        let keys = self.room.keys().cloned();
        keys.map(|keys| {
            let cryptor = FrameCryptor {
                keys,
                identity: identity.clone(),
            };
            ((identity, String::new()), cryptor)
        })
        .into_iter()
        .collect()
    }
}

pub struct FrameCryptor {
    keys: Object,
    identity: ParticipantIdentity,
}

impl FrameCryptor {
    pub fn set_key_index(&self, index: i32) {
        js::use_key(self.keys.id(), self.identity.as_str(), index);
    }
}

pub mod key_provider {
    use crate::{js, object::Object, prelude::ParticipantIdentity};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum KeyDerivationAlgorithm {
        HKDF,
    }

    #[derive(Clone, Debug)]
    pub struct KeyProviderOptions {
        pub ratchet_window_size: i32,
        pub key_ring_size: i32,
        pub failure_tolerance: i32,
        pub key_derivation_algorithm: KeyDerivationAlgorithm,
    }

    impl Default for KeyProviderOptions {
        fn default() -> Self {
            Self {
                ratchet_window_size: 16,
                key_ring_size: 16,
                failure_tolerance: -1,
                key_derivation_algorithm: KeyDerivationAlgorithm::HKDF,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct KeyProvider(pub(crate) Object);

    impl KeyProvider {
        pub fn new(options: KeyProviderOptions) -> Self {
            Self(Object::new(js::create_keys(
                options.key_ring_size,
                options.ratchet_window_size,
                options.failure_tolerance,
            )))
        }

        pub fn set_key(&self, identity: &ParticipantIdentity, index: i32, key: Vec<u8>) -> bool {
            js::set_key(self.0.id(), identity.as_str(), index, &key);
            true
        }
    }
}
