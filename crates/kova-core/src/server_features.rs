use matrix_sdk::{
    Client,
    ruma::api::{FeatureFlag, MatrixVersion, SupportedVersions},
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Event, sync::Reachable};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServerFeatures {
    pub jump_to_date: bool,
    pub login_codes: bool,
    pub policy_servers: bool,
}

pub(crate) async fn announce(
    client: Client,
    mut reachable: Reachable,
    events: UnboundedSender<Event>,
) {
    let _ = events.send(Event::ServerFeatures(ServerFeatures::default()));
    if reachable.wait().await.is_none() {
        return;
    }
    let Ok(versions) = client.supported_versions().await else {
        return;
    };
    let offers = |version: MatrixVersion, feature: &str| offers(&versions, &version, feature);
    let login_codes = client
        .homeserver_capabilities()
        .can_get_login_token()
        .await
        .unwrap_or(false);
    let _ = events.send(Event::ServerFeatures(ServerFeatures {
        jump_to_date: offers(MatrixVersion::V1_6, "org.matrix.msc3030"),
        login_codes,
        policy_servers: offers(MatrixVersion::V1_18, "org.matrix.msc4284"),
    }));
}

fn offers(versions: &SupportedVersions, since: &MatrixVersion, feature: &str) -> bool {
    versions.versions.iter().any(|version| version >= since)
        || versions.features.contains(&FeatureFlag::from(feature))
}
