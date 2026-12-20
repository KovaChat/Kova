use std::{sync::Arc, time::Duration};

use matrix_sdk::reqwest;
use semver::Version;
use serde::{Deserialize, Serialize};

const RELEASES: &str = "https://api.github.com/repos/KovaChat/Kova/releases?per_page=100";
const TEST_RELEASES: Option<&str> = option_env!("KOVA_TEST_RELEASES");
const THIS_VERSION: &str = env!("CARGO_PKG_VERSION");
const AGENT: &str = "Kova";
const DEV_TAG: &str = "dev";
const DEV_NAME: &str = "Kova ";
const CANDIDATE: &str = "rc";
const LONGEST_REQUEST: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateChannel {
    Stable,
    ReleaseCandidate,
    Dev,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    pub version: Arc<str>,
    pub tag: Arc<str>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    name: Option<String>,
    #[serde(default)]
    draft: bool,
}

impl Default for UpdateChannel {
    fn default() -> Self {
        Version::parse(THIS_VERSION).map_or(Self::Stable, |version| Self::of(&version))
    }
}

impl UpdateChannel {
    fn of(version: &Version) -> Self {
        let mut labels = version.pre.split('.');
        if version.pre.is_empty() {
            Self::Stable
        } else if labels.any(|label| label == DEV_TAG) {
            Self::Dev
        } else {
            Self::ReleaseCandidate
        }
    }

    pub fn offers(self, version: &str) -> bool {
        Version::parse(version).is_ok_and(|version| self.accepts(&version))
    }

    fn accepts(self, version: &Version) -> bool {
        match (self, Self::of(version)) {
            (Self::Dev, _) | (_, Self::Stable) => true,
            (Self::ReleaseCandidate, Self::ReleaseCandidate) => version.pre.starts_with(CANDIDATE),
            (Self::Stable | Self::ReleaseCandidate, _) => false,
        }
    }
}

impl Release {
    fn version(&self) -> Option<Version> {
        let version = if self.tag_name == DEV_TAG {
            self.name.as_deref()?.strip_prefix(DEV_NAME)?
        } else {
            self.tag_name.strip_prefix('v')?
        };
        Version::parse(version).ok()
    }
}

pub(crate) async fn find(channel: UpdateChannel) -> Result<Option<NewVersion>, reqwest::Error> {
    let client = reqwest::Client::builder()
        .user_agent(AGENT)
        .timeout(LONGEST_REQUEST)
        .build()?;
    let releases = client
        .get(TEST_RELEASES.unwrap_or(RELEASES))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let releases: Vec<Release> = serde_json::from_str(&releases).unwrap_or_default();
    Ok(newest(&releases, channel, THIS_VERSION))
}

fn newest(releases: &[Release], channel: UpdateChannel, current: &str) -> Option<NewVersion> {
    let current = Version::parse(current).ok()?;
    releases
        .iter()
        .filter(|release| !release.draft)
        .filter_map(|release| Some((release.version()?, release)))
        .filter(|(version, _)| channel.accepts(version) && *version > current)
        .max_by(|(one, _), (two, _)| one.cmp(two))
        .map(|(version, release)| NewVersion {
            version: version.to_string().into(),
            tag: release.tag_name.as_str().into(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(channel: UpdateChannel, current: &str, releases: &[&str]) -> Option<String> {
        let releases: Vec<Release> = releases
            .iter()
            .map(|release| match release.strip_prefix(DEV_NAME) {
                Some(_) => Release {
                    tag_name: DEV_TAG.into(),
                    name: Some((*release).into()),
                    draft: false,
                },
                None => Release {
                    tag_name: (*release).into(),
                    name: None,
                    draft: false,
                },
            })
            .collect();
        newest(&releases, channel, current).map(|found| found.version.to_string())
    }

    #[test]
    fn every_channel_offers_only_its_own_releases() {
        let releases = [
            "Kova 1.1.0-rc.2.dev.7",
            "v1.1.0-rc.2",
            "v1.1.0-rc.1",
            "v1.0.0",
        ];
        let offered = |channel| offered(channel, "0.9.0", &releases).unwrap();
        assert_eq!(offered(UpdateChannel::Stable), "1.0.0");
        assert_eq!(offered(UpdateChannel::ReleaseCandidate), "1.1.0-rc.2");
        assert_eq!(offered(UpdateChannel::Dev), "1.1.0-rc.2.dev.7");
    }

    #[test]
    fn a_candidate_is_replaced_by_its_release() {
        let releases = ["v1.0.0", "v1.0.0-rc.10", "v1.0.0-rc.9"];
        let candidate = UpdateChannel::ReleaseCandidate;
        assert_eq!(
            offered(candidate, "1.0.0-rc.9", &releases).as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            offered(candidate, "1.0.0-rc.9", &releases[1..]).as_deref(),
            Some("1.0.0-rc.10")
        );
        assert_eq!(offered(candidate, "1.0.0", &releases), None);
    }

    #[test]
    fn a_lower_channel_never_goes_back_to_an_older_version() {
        let releases = ["v1.0.0", "v1.1.0-rc.1"];
        assert_eq!(
            offered(UpdateChannel::Stable, "1.1.0-rc.1", &releases),
            None
        );
    }

    #[test]
    fn strange_tags_and_other_previews_are_ignored() {
        let releases = [
            "2.0.0",
            "v2",
            "v2.0.0.1",
            "nightly",
            "",
            "v2.0.0-beta.1",
            "Kova x",
        ];
        assert_eq!(
            offered(UpdateChannel::ReleaseCandidate, "0.1.0", &releases),
            None
        );
    }
}
