use kova_platform::clock::Instant;
use std::{collections::BTreeMap, time::Duration};

use livekit::{
    Room as LiveKitRoom,
    e2ee::{
        E2eeOptions, EncryptionType,
        key_provider::{KeyDerivationAlgorithm, KeyProvider, KeyProviderOptions},
    },
    prelude::ParticipantIdentity,
};
use matrix_sdk::{
    Room,
    deserialized_responses::EncryptionInfo,
    event_handler::EventHandlerDropGuard,
    ruma::{
        OwnedDeviceId, OwnedUserId,
        events::{AnyToDeviceEvent, ToDeviceEventType},
        serde::Raw,
        to_device::DeviceIdOrAllDevices,
    },
};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::{self, UnboundedReceiver};

use super::{
    keys::{KEY_EVENT_TYPE, KEY_RING_SIZE, KeyEvent, OutboundKey, STICKY_KEY_EVENT_TYPE},
    membership::{Membership, livekit_identity, member_id},
};
use crate::Error;

pub(crate) const KEY_USE_DELAY: Duration = Duration::from_secs(1);
pub(crate) const KEY_RETRY_DELAY: Duration = Duration::from_secs(3);
const RATCHET_WINDOW_SIZE: i32 = 10;
const ACTION: &str = "share the call encryption key";

pub(crate) type IncomingKeys = UnboundedReceiver<(OwnedUserId, KeyEvent)>;

pub(crate) struct CallEncryption {
    provider: KeyProvider,
    room_id: String,
    own: Membership,
    own_identity: ParticipantIdentity,
    outbound: OutboundKey,
    in_use: u8,
    key_in_use: Vec<u8>,
    received: FxHashMap<String, u8>,
    _handler: EventHandlerDropGuard,
}

pub(crate) struct Distributed {
    pub rotated: Option<u8>,
    pub pending: bool,
}

impl CallEncryption {
    pub fn start(
        room: &Room,
        own: Membership,
        identity: String,
    ) -> Result<(Self, IncomingKeys), Error> {
        let provider = KeyProvider::new(KeyProviderOptions {
            ratchet_window_size: RATCHET_WINDOW_SIZE,
            key_ring_size: KEY_RING_SIZE.into(),
            key_derivation_algorithm: KeyDerivationAlgorithm::HKDF,
            ..KeyProviderOptions::default()
        });
        let outbound =
            OutboundKey::new(0, Instant::now()).map_err(|error| Error::matrix(ACTION)(&error))?;
        let own_identity = ParticipantIdentity(identity);
        provider.set_key(&own_identity, outbound.index.into(), outbound.key.to_vec());
        let (sender, receiver) = mpsc::unbounded_channel();
        let client = room.client();
        let handler = client.add_event_handler(
            move |event: Raw<AnyToDeviceEvent>, info: Option<EncryptionInfo>| {
                if let (Some(info), Ok(event)) = (info, event.deserialize_as_unchecked()) {
                    let _ = sender.send((info.sender, event));
                }
                async {}
            },
        );
        Ok((
            Self {
                provider,
                room_id: room.room_id().to_string(),
                own,
                own_identity,
                key_in_use: outbound.key.to_vec(),
                outbound,
                in_use: 0,
                received: FxHashMap::default(),
                _handler: client.event_handler_drop_guard(handler),
            },
            receiver,
        ))
    }

    pub fn options(&self) -> E2eeOptions {
        E2eeOptions {
            encryption_type: EncryptionType::Gcm,
            key_provider: self.provider.clone(),
        }
    }

    pub fn own_index(&self) -> u8 {
        self.in_use
    }

    pub fn received_index(&self, identity: &str) -> Option<u8> {
        self.received.get(identity).copied()
    }

    pub fn receive(&mut self, sender: &OwnedUserId, event: KeyEvent) -> bool {
        let Some(key) = event.into_key(sender.as_str(), &self.room_id) else {
            return false;
        };
        let identity = livekit_identity(sender.as_str(), &key.member_id);
        if identity == self.own.identity() {
            return false;
        }
        let clear = member_id(sender.as_str(), &key.device_id);
        for name in [identity.clone(), clear] {
            let name = ParticipantIdentity(name);
            let index = key.index.into();
            if !self.provider.set_key(&name, index, key.key.clone()) {
                return false;
            }
        }
        self.received.insert(identity, key.index);
        self.select_own_key_for_data();
        true
    }

    pub async fn distribute(
        &mut self,
        room: &Room,
        memberships: &[Membership],
    ) -> Result<Distributed, Error> {
        let others: Vec<Membership> = memberships
            .iter()
            .filter(|member| {
                member.user_id != self.own.user_id || member.device_id != self.own.device_id
            })
            .cloned()
            .collect();
        let rollout = self
            .outbound
            .plan(&others, Instant::now())
            .map_err(|error| Error::matrix(ACTION)(&error))?;
        let rotated = rollout.rotated.then_some(self.outbound.index);
        if rotated.is_some() {
            self.provider.set_key(
                &self.own_identity,
                self.outbound.index.into(),
                self.outbound.key.to_vec(),
            );
            self.select_own_key_for_data();
        }
        if rollout.targets.is_empty() {
            return Ok(Distributed {
                rotated,
                pending: false,
            });
        }
        let mut failures = Vec::new();
        for (sticky, event_type, content) in [
            (
                false,
                KEY_EVENT_TYPE,
                self.outbound.content(&self.room_id, &self.own),
            ),
            (
                true,
                STICKY_KEY_EVENT_TYPE,
                self.outbound.sticky_content(&self.room_id, &self.own),
            ),
        ] {
            let recipients = recipients(&rollout.targets, sticky);
            if recipients.is_empty() {
                continue;
            }
            let content = Raw::new(&content)
                .map_err(|error| Error::matrix(ACTION)(&error))?
                .cast_unchecked();
            failures.extend(
                room.client()
                    .send_encrypted_to_device(
                        &ToDeviceEventType::from(event_type),
                        recipients,
                        content,
                    )
                    .await
                    .map_err(|error| Error::matrix(ACTION)(&error))?,
            );
        }
        let total = rollout.targets.len();
        let delivered: Vec<Membership> = rollout
            .targets
            .into_iter()
            .filter(|target| {
                !failures.iter().any(|(user_id, devices)| {
                    user_id.as_str() == target.user_id
                        && devices
                            .iter()
                            .any(|device| device.as_str() == target.device_id)
                })
            })
            .collect();
        let pending = delivered.len() < total;
        self.outbound.shared(delivered);
        Ok(Distributed { rotated, pending })
    }

    pub fn use_key(&mut self, livekit: &LiveKitRoom, index: u8) {
        if index == self.outbound.index {
            self.in_use = index;
            self.key_in_use = self.outbound.key.to_vec();
            self.select_own_key_for_data();
            self.apply(livekit);
        }
    }

    fn select_own_key_for_data(&self) {
        self.provider.set_key(
            &self.own_identity,
            self.in_use.into(),
            self.key_in_use.clone(),
        );
    }

    pub fn apply(&self, livekit: &LiveKitRoom) {
        for ((identity, _), cryptor) in livekit.e2ee_manager().frame_cryptors() {
            if identity == self.own_identity {
                cryptor.set_key_index(self.in_use.into());
            }
        }
    }
}

fn recipients(
    targets: &[Membership],
    sticky: bool,
) -> BTreeMap<OwnedUserId, Vec<DeviceIdOrAllDevices>> {
    let mut recipients: BTreeMap<OwnedUserId, Vec<DeviceIdOrAllDevices>> = BTreeMap::new();
    for target in targets.iter().filter(|target| target.sticky == sticky) {
        if let Ok(user_id) = OwnedUserId::try_from(target.user_id.as_str()) {
            recipients
                .entry(user_id)
                .or_default()
                .push(DeviceIdOrAllDevices::DeviceId(OwnedDeviceId::from(
                    target.device_id.as_str(),
                )));
        }
    }
    recipients
}
