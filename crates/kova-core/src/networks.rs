use std::{collections::BTreeMap, sync::Arc};

use matrix_sdk::{
    Client,
    ruma::{
        OwnedMxcUri,
        api::client::thirdparty::{
            get_location_for_protocol, get_protocols, get_user_for_protocol,
        },
    },
};

use crate::one_line;
use crate::{Error, MediaRef, avatar};

const LOAD_ACTION: &str = "load the connected networks";
const FIND_ACTION: &str = "search the network";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub protocol: Arc<str>,
    pub name: Arc<str>,
    pub directory_id: Option<Arc<str>>,
    pub icon: Option<MediaRef>,
    pub person_fields: Vec<NetworkField>,
    pub room_fields: Vec<NetworkField>,
    pub preset: Vec<(Arc<str>, Arc<str>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkField {
    pub key: Arc<str>,
    pub placeholder: Arc<str>,
}

pub(crate) async fn load(client: &Client) -> Result<Vec<Network>, Error> {
    let protocols = client
        .send(get_protocols::v3::Request::new())
        .await
        .map_err(|error| Error::matrix(LOAD_ACTION)(&error))?
        .protocols;
    let mut networks = Vec::new();
    for (protocol, details) in protocols {
        let fields = |names: &[String]| {
            names
                .iter()
                .map(|name| NetworkField {
                    key: name.as_str().into(),
                    placeholder: details
                        .field_types
                        .get(name)
                        .map_or_else(Arc::default, |field| one_line(&field.placeholder).into()),
                })
                .collect::<Vec<_>>()
        };
        let person_fields = fields(&details.user_fields);
        let room_fields = fields(&details.location_fields);
        for instance in &details.instances {
            let icon = instance.icon.as_deref().unwrap_or(&details.icon);
            networks.push(Network {
                protocol: protocol.as_str().into(),
                name: one_line(&instance.desc).into(),
                directory_id: instance.instance_id.as_deref().map(Arc::from),
                icon: Some(OwnedMxcUri::from(icon))
                    .filter(|uri| uri.is_valid())
                    .and_then(|uri| avatar::media_ref(Some(&uri))),
                person_fields: person_fields.clone(),
                room_fields: room_fields.clone(),
                preset: instance
                    .fields
                    .iter()
                    .map(|(key, value)| (key.as_str().into(), value.as_str().into()))
                    .collect(),
            });
        }
    }
    Ok(networks)
}

pub(crate) async fn find_people(
    client: &Client,
    protocol: &str,
    fields: &[(Arc<str>, String)],
) -> Result<Vec<Arc<str>>, Error> {
    let mut request = get_user_for_protocol::v3::Request::new(protocol.to_owned());
    request.fields = to_map(fields);
    let response = client
        .send(request)
        .await
        .map_err(|error| Error::matrix(FIND_ACTION)(&error))?;
    Ok(response
        .users
        .iter()
        .map(|user| user.userid.as_str().into())
        .collect())
}

pub(crate) async fn find_rooms(
    client: &Client,
    protocol: &str,
    fields: &[(Arc<str>, String)],
) -> Result<Vec<Arc<str>>, Error> {
    let mut request = get_location_for_protocol::v3::Request::new(protocol.to_owned());
    request.fields = to_map(fields);
    let response = client
        .send(request)
        .await
        .map_err(|error| Error::matrix(FIND_ACTION)(&error))?;
    Ok(response
        .locations
        .iter()
        .map(|location| location.alias.as_str().into())
        .collect())
}

fn to_map(fields: &[(Arc<str>, String)]) -> BTreeMap<String, String> {
    fields
        .iter()
        .filter(|(_, value)| !value.trim().is_empty())
        .map(|(key, value)| (key.to_string(), value.trim().to_owned()))
        .collect()
}
