use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{EventId, UserId, api::client::reporting::report_user},
};

use crate::{Error, server::joined_room};

const ACTION: &str = "send the report";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportTarget {
    Message {
        room_id: Arc<str>,
        event_id: Arc<str>,
    },
    Room(Arc<str>),
    User(Arc<str>),
}

pub(super) async fn send(
    client: &Client,
    target: ReportTarget,
    reason: String,
) -> Result<(), Error> {
    match target {
        ReportTarget::Message { room_id, event_id } => {
            let event_id =
                EventId::parse(&*event_id).map_err(|error| Error::matrix(ACTION)(&error))?;
            joined_room(client, &room_id, ACTION)?
                .report_content(event_id, Some(reason))
                .await
                .map(drop)
                .map_err(|error| Error::matrix(ACTION)(&error))
        }
        ReportTarget::Room(room_id) => joined_room(client, &room_id, ACTION)?
            .report_room(reason)
            .await
            .map(drop)
            .map_err(|error| Error::matrix(ACTION)(&error)),
        ReportTarget::User(user_id) => {
            let user_id =
                UserId::parse(&*user_id).map_err(|error| Error::matrix(ACTION)(&error))?;
            client
                .send(report_user::v3::Request::new(user_id, reason))
                .await
                .map(drop)
                .map_err(|error| Error::matrix(ACTION)(&error))
        }
    }
}
