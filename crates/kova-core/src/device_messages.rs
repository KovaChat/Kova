use std::collections::BTreeMap;

use matrix_sdk::{
    Client,
    deserialized_responses::{
        AlgorithmInfo, DeviceLinkProblem, EncryptionInfo, VerificationLevel, VerificationState,
    },
    encryption::identities::Device,
    event_handler::EventHandlerDropGuard,
    ruma::{
        DeviceId, OwnedDeviceId, OwnedUserId, UserId,
        events::{AnyToDeviceEvent, ToDeviceEventType},
        serde::Raw,
        to_device::DeviceIdOrAllDevices,
    },
};
use serde::{Serialize, de::DeserializeOwned};

use crate::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sender {
    pub user_id: OwnedUserId,
    pub device_id: OwnedDeviceId,
}

impl Sender {
    fn signed(info: &EncryptionInfo, own_id: &UserId) -> Option<Self> {
        let signed = match info.verification_state {
            VerificationState::Verified => true,
            VerificationState::Unverified(VerificationLevel::UnverifiedIdentity) => {
                info.sender != own_id
            }
            VerificationState::Unverified(_) => false,
        };
        if !signed {
            return None;
        }
        Some(Self {
            user_id: info.sender.clone(),
            device_id: info.sender_device.clone()?,
        })
    }

    async fn fetched(client: &Client, info: &EncryptionInfo) -> Option<Self> {
        let key = match &info.algorithm_info {
            AlgorithmInfo::OlmV1Curve25519AesSha2 {
                curve25519_public_key_base64,
            } => curve25519_public_key_base64,
            AlgorithmInfo::MegolmV1AesSha2 { .. } => return None,
        };
        let encryption = client.encryption();
        let identity = encryption.get_user_identity(&info.sender).await.ok()?;
        if info.sender_device.is_some() && identity.is_some() {
            return None;
        }
        encryption.request_user_identity(&info.sender).await.ok()?;
        let own = client.user_id() == Some(&info.sender);
        let devices = encryption.get_user_devices(&info.sender).await.ok()?;
        let device = devices.devices().find(|device| {
            device
                .curve25519_key()
                .is_some_and(|known| known.to_base64() == *key)
        })?;
        is_signed(&device, own).then(|| Self {
            user_id: info.sender.clone(),
            device_id: device.device_id().to_owned(),
        })
    }
}

fn may_be_signed(info: &EncryptionInfo) -> bool {
    matches!(
        info.verification_state,
        VerificationState::Unverified(
            VerificationLevel::UnsignedDevice
                | VerificationLevel::None(DeviceLinkProblem::MissingDevice)
        )
    )
}

pub(crate) fn watch<T: DeserializeOwned + Send + 'static>(
    client: &Client,
    event_type: &'static str,
    received: impl Fn(Sender, T)
    + Clone
    + matrix_sdk::SendOutsideWasm
    + matrix_sdk::SyncOutsideWasm
    + 'static,
) -> EventHandlerDropGuard {
    let handler = client.add_event_handler(
        move |event: Raw<AnyToDeviceEvent>, info: Option<EncryptionInfo>, client: Client| {
            if event.get_field::<String>("type").ok().flatten().as_deref() == Some(event_type)
                && let (Some(info), Some(own_id)) = (info, client.user_id())
                && let Ok(Some(content)) = event.get_field::<T>("content")
            {
                if let Some(sender) = Sender::signed(&info, own_id) {
                    received(sender, content);
                } else if may_be_signed(&info) {
                    let (received, client) = (received.clone(), client.clone());
                    kova_platform::task::spawn(async move {
                        if let Some(sender) = Sender::fetched(&client, &info).await {
                            received(sender, content);
                        }
                    });
                }
            }
            async {}
        },
    );
    client.event_handler_drop_guard(handler)
}

pub(crate) fn watch_own<T: DeserializeOwned + Send + 'static>(
    client: &Client,
    event_type: &'static str,
    received: impl Fn(OwnedDeviceId, T)
    + Clone
    + matrix_sdk::SendOutsideWasm
    + matrix_sdk::SyncOutsideWasm
    + 'static,
) -> EventHandlerDropGuard {
    let own = client.session_meta().cloned();
    watch(client, event_type, move |sender, content| {
        if own
            .as_ref()
            .is_some_and(|own| own.user_id == sender.user_id && own.device_id != sender.device_id)
        {
            received(sender.device_id, content);
        }
    })
}

pub(crate) async fn signed_devices(
    client: &Client,
    user_id: &UserId,
    action: &'static str,
) -> Result<Vec<OwnedDeviceId>, Error> {
    let known = known_devices(client, user_id, action).await?;
    if !known.is_empty() {
        return Ok(known);
    }
    client
        .encryption()
        .request_user_identity(user_id)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    known_devices(client, user_id, action).await
}

async fn known_devices(
    client: &Client,
    user_id: &UserId,
    action: &'static str,
) -> Result<Vec<OwnedDeviceId>, Error> {
    let devices = client
        .encryption()
        .get_user_devices(user_id)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let own = client.user_id() == Some(user_id);
    Ok(devices
        .devices()
        .filter(|device| !own || client.device_id() != Some(device.device_id()))
        .filter(|device| is_signed(device, own))
        .map(|device| device.device_id().to_owned())
        .collect())
}

fn is_signed(device: &Device, own: bool) -> bool {
    device.is_verified_with_cross_signing() || !own && device.is_cross_signed_by_owner()
}

pub(crate) async fn send_own(
    client: &Client,
    event_type: &str,
    devices: &[&DeviceId],
    content: &impl Serialize,
    action: &'static str,
) -> Result<usize, Error> {
    let user_id = client.user_id().expect("session is logged in");
    let mut signed = signed_devices(client, user_id, action).await?;
    signed.retain(|id| devices.contains(&&**id));
    send(client, event_type, user_id, signed, content, action).await
}

pub(crate) async fn send(
    client: &Client,
    event_type: &str,
    user_id: &UserId,
    signed: Vec<OwnedDeviceId>,
    content: &impl Serialize,
    action: &'static str,
) -> Result<usize, Error> {
    let wanted = signed.len();
    if wanted == 0 {
        return Ok(0);
    }
    let devices = signed
        .into_iter()
        .map(DeviceIdOrAllDevices::DeviceId)
        .collect();
    let content = Raw::new(content)
        .map_err(|error| Error::matrix(action)(&error))?
        .cast_unchecked();
    let failures = client
        .send_encrypted_to_device(
            &ToDeviceEventType::from(event_type),
            BTreeMap::from([(user_id.to_owned(), devices)]),
            content,
        )
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let failed: usize = failures.values().map(Vec::len).sum();
    Ok(wanted.saturating_sub(failed))
}
