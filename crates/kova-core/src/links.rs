use std::sync::Arc;

use matrix_sdk::ruma::{
    MatrixToUri, MatrixUri, OwnedRoomOrAliasId, OwnedServerName, RoomOrAliasId, UserId,
    matrix_uri::MatrixId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Room {
        address: Arc<str>,
    },
    Message {
        address: Arc<str>,
        event_id: Arc<str>,
    },
    User(Arc<str>),
}

pub fn parse_link(link: &str) -> Option<LinkTarget> {
    let link = link.trim();
    if let Ok(user) = UserId::parse(link) {
        return Some(LinkTarget::User(user.as_str().into()));
    }
    if let Ok(room) = <&RoomOrAliasId>::try_from(link) {
        return Some(LinkTarget::Room {
            address: room.as_str().into(),
        });
    }
    let (id, _) = parse_uri(link)?;
    Some(match id {
        MatrixId::Room(room) => LinkTarget::Room {
            address: room.as_str().into(),
        },
        MatrixId::RoomAlias(alias) => LinkTarget::Room {
            address: alias.as_str().into(),
        },
        MatrixId::Event(room, event_id) => LinkTarget::Message {
            address: room.as_str().into(),
            event_id: event_id.as_str().into(),
        },
        MatrixId::User(user) => LinkTarget::User(user.as_str().into()),
        _ => return None,
    })
}

fn parse_uri(link: &str) -> Option<(MatrixId, Vec<OwnedServerName>)> {
    if let Ok(uri) = MatrixToUri::parse(link) {
        Some((uri.id().clone(), uri.via().to_vec()))
    } else if let Ok(uri) = MatrixUri::parse(link) {
        Some((uri.id().clone(), uri.via().to_vec()))
    } else {
        None
    }
}

pub(crate) fn parse_address(address: &str) -> Option<(OwnedRoomOrAliasId, Vec<OwnedServerName>)> {
    let address = address.trim();
    if let Ok(id) = <&RoomOrAliasId>::try_from(address) {
        return Some((id.to_owned(), server_of(id).into_iter().collect()));
    }
    let (id, via) = parse_uri(address)?;
    let target: OwnedRoomOrAliasId = match id {
        MatrixId::Room(room) => room.into(),
        MatrixId::RoomAlias(alias) => alias.into(),
        MatrixId::Event(room, _) => room,
        _ => return None,
    };
    let via = if via.is_empty() {
        server_of(&target).into_iter().collect()
    } else {
        via
    };
    Some((target, via))
}

fn server_of(id: &RoomOrAliasId) -> Option<OwnedServerName> {
    id.server_name().map(ToOwned::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(address: &str) -> Option<(String, Vec<String>)> {
        parse_address(address).map(|(target, via)| {
            (
                target.to_string(),
                via.into_iter().map(|server| server.to_string()).collect(),
            )
        })
    }

    #[test]
    fn addresses_links_and_uris_resolve_to_a_target_and_servers() {
        assert_eq!(
            parsed(" #matrix:matrix.org "),
            Some(("#matrix:matrix.org".into(), vec!["matrix.org".into()]))
        );
        assert_eq!(
            parsed("https://matrix.to/#/#matrix:matrix.org"),
            Some(("#matrix:matrix.org".into(), vec!["matrix.org".into()]))
        );
        assert_eq!(
            parsed("https://matrix.to/#/!abc:example.org?via=a.org&via=b.org"),
            Some((
                "!abc:example.org".into(),
                vec!["a.org".into(), "b.org".into()]
            ))
        );
        assert_eq!(
            parsed("matrix:r/matrix:matrix.org"),
            Some(("#matrix:matrix.org".into(), vec!["matrix.org".into()]))
        );
        assert_eq!(parsed("general"), None);
        assert_eq!(parsed("https://matrix.to/#/@bob:example.org"), None);
    }

    #[test]
    fn links_tell_rooms_messages_and_people_apart() {
        let room = |address: &str| {
            Some(LinkTarget::Room {
                address: address.into(),
            })
        };
        assert_eq!(parse_link("https://matrix.to/#/#a:x.org"), room("#a:x.org"));
        assert_eq!(parse_link("#a:x.org"), room("#a:x.org"));
        assert_eq!(
            parse_link("https://matrix.to/#/!a:x.org/$e?via=x.org"),
            Some(LinkTarget::Message {
                address: "!a:x.org".into(),
                event_id: "$e".into()
            })
        );
        assert_eq!(
            parse_link("matrix:u/bob:x.org"),
            Some(LinkTarget::User("@bob:x.org".into()))
        );
        assert_eq!(parse_link("https://example.org"), None);
    }
}
