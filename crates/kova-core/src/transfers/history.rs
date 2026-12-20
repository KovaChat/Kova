use std::path::PathBuf;

use matrix_sdk::Client;
use serde::{Deserialize, Serialize};

use super::{Transfer, TransferStage};
use crate::Error;

const STORE_KEY: &[u8] = b"dev.kova.transfers";
const ACTION: &str = "remember the file transfer";
const MOST_REMEMBERED: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Saved {
    id: String,
    user: String,
    name: String,
    size: u64,
    incoming: bool,
    at_ms: u64,
    end: End,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum End {
    Finished(PathBuf),
    Declined,
    Cancelled,
    Expired,
    Failed(String),
}

impl End {
    fn of(stage: &TransferStage) -> Option<Self> {
        match stage {
            TransferStage::Offered | TransferStage::Connecting | TransferStage::Running { .. } => {
                None
            }
            TransferStage::Finished { path } => Some(Self::Finished(path.clone())),
            TransferStage::Declined => Some(Self::Declined),
            TransferStage::Cancelled => Some(Self::Cancelled),
            TransferStage::Expired => Some(Self::Expired),
            TransferStage::Failed(reason) => Some(Self::Failed(reason.to_string())),
        }
    }

    fn stage(self) -> TransferStage {
        match self {
            Self::Finished(path) => TransferStage::Finished { path },
            Self::Declined => TransferStage::Declined,
            Self::Cancelled => TransferStage::Cancelled,
            Self::Expired => TransferStage::Expired,
            Self::Failed(reason) => TransferStage::Failed(reason.into()),
        }
    }
}

#[derive(Default)]
pub(super) struct History(Vec<Saved>);

impl History {
    pub async fn load(client: &Client) -> Self {
        let saved = client.state_store().get_custom_value(STORE_KEY).await;
        Self(
            saved
                .ok()
                .flatten()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
        )
    }

    pub fn transfers(&self) -> Vec<Transfer> {
        self.0
            .iter()
            .cloned()
            .map(|saved| Transfer {
                id: saved.id.into(),
                user_id: saved.user.into(),
                name: saved.name.into(),
                size: saved.size,
                incoming: saved.incoming,
                at_ms: saved.at_ms,
                stage: saved.end.stage(),
            })
            .collect()
    }

    pub fn add(&mut self, transfer: &Transfer) -> bool {
        let Some(end) = End::of(&transfer.stage) else {
            return false;
        };
        self.0.push(Saved {
            id: transfer.id.to_string(),
            user: transfer.user_id.to_string(),
            name: transfer.name.to_string(),
            size: transfer.size,
            incoming: transfer.incoming,
            at_ms: transfer.at_ms,
            end,
        });
        let extra = self.0.len().saturating_sub(MOST_REMEMBERED);
        self.0.drain(..extra);
        true
    }

    pub fn forget(&mut self, id: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|saved| saved.id != id);
        self.0.len() != before
    }

    pub async fn save(&self, client: &Client) -> Result<(), Error> {
        let bytes = serde_json::to_vec(&self.0).map_err(|error| Error::matrix(ACTION)(&error))?;
        client
            .state_store()
            .set_custom_value(STORE_KEY, bytes)
            .await
            .map(drop)
            .map_err(|error| Error::matrix(ACTION)(&error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transfer(id: usize, stage: TransferStage) -> Transfer {
        Transfer {
            id: id.to_string().into(),
            user_id: "@bob:localhost".into(),
            name: "cat.zip".into(),
            size: 5,
            incoming: true,
            at_ms: 7,
            stage,
        }
    }

    #[test]
    fn only_ended_transfers_are_remembered_and_the_oldest_leave_first() {
        let mut history = History::default();
        assert!(!history.add(&transfer(0, TransferStage::Running { done: 1 })));
        let saved = TransferStage::Finished {
            path: "/tmp/cat.zip".into(),
        };
        for id in 0..=MOST_REMEMBERED {
            assert!(history.add(&transfer(id, saved.clone())));
        }
        let bytes = serde_json::to_vec(&history.0).unwrap();
        let mut history = History(serde_json::from_slice(&bytes).unwrap());
        let transfers = history.transfers();
        assert_eq!(transfers.len(), MOST_REMEMBERED);
        assert_eq!(transfers[0], transfer(1, saved));
        assert!(history.forget("1") && !history.forget("1"));
    }
}
