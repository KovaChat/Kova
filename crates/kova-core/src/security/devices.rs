use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{
        OwnedDeviceId,
        api::client::discovery::get_authorization_server_metadata::v1::AccountManagementActionData,
    },
};

use crate::one_line::name_or;
use crate::{Error, account, auth::Authorizer};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub last_seen_ms: Option<u64>,
    pub last_seen_ip: Option<Arc<str>>,
    pub verified: bool,
    pub current: bool,
}

pub(crate) async fn load(client: &Client) -> Result<Vec<Device>, Error> {
    let action = "load your sessions";
    let user_id = client.user_id().expect("session is logged in");
    let response = client
        .devices()
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let known = client
        .encryption()
        .get_user_devices(user_id)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let current = client.device_id();
    let mut devices: Vec<Device> = response
        .devices
        .into_iter()
        .map(|device| Device {
            verified: known
                .get(&device.device_id)
                .is_some_and(|known| known.is_verified_with_cross_signing()),
            current: current == Some(&*device.device_id),
            name: name_or(
                device.display_name.as_deref().unwrap_or_default(),
                device.device_id.as_str(),
            ),
            id: Arc::from(device.device_id.as_str()),
            last_seen_ip: device.last_seen_ip.map(Arc::from),
            last_seen_ms: device.last_seen_ts.map(|time| time.get().into()),
        })
        .collect();
    sort(&mut devices);
    Ok(devices)
}

pub(crate) async fn sign_out(
    client: &Client,
    auth: &Authorizer,
    device_id: &str,
    password: Option<String>,
) -> Result<Option<Arc<str>>, Error> {
    let devices = [OwnedDeviceId::from(device_id)];
    if account::is_oauth(client) {
        let action = AccountManagementActionData::DeviceDelete((&*devices[0]).into());
        if let Some(url) = account::management_url(client, action).await {
            return Ok(Some(url));
        }
    }
    auth.run(client, "log out the session", password, |data| {
        client.delete_devices(&devices, data)
    })
    .await
    .map(|_| None)
}

pub(crate) async fn rename(client: &Client, device_id: &str, name: &str) -> Result<(), Error> {
    client
        .rename_device(&OwnedDeviceId::from(device_id), name)
        .await
        .map(drop)
        .map_err(|error| Error::matrix("rename the session")(&error))
}

fn sort(devices: &mut [Device]) {
    devices.sort_by(|left, right| {
        right
            .current
            .cmp(&left.current)
            .then_with(|| right.last_seen_ms.cmp(&left.last_seen_ms))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, last_seen_ms: Option<u64>, current: bool) -> Device {
        Device {
            id: id.into(),
            name: id.into(),
            last_seen_ms,
            last_seen_ip: None,
            verified: false,
            current,
        }
    }

    #[test]
    fn current_session_comes_first_then_most_recently_seen() {
        let mut devices = [
            device("old", Some(1), false),
            device("never", None, false),
            device("this", Some(0), true),
            device("recent", Some(5), false),
        ];
        sort(&mut devices);
        let ids: Vec<&str> = devices.iter().map(|device| &*device.id).collect();
        assert_eq!(ids, vec!["this", "recent", "old", "never"]);
    }
}
