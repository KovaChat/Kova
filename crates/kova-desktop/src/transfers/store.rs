use std::mem::discriminant;

use gpui::Global;
use kova_core::{Transfer, TransferStage};

#[derive(Default)]
pub struct Transfers {
    all: Vec<Transfer>,
    shape: u64,
}

impl Global for Transfers {}

impl Transfers {
    pub fn new(history: Vec<Transfer>) -> Self {
        let mut transfers = Self::default();
        transfers.load(history);
        transfers
    }

    pub fn load(&mut self, history: Vec<Transfer>) {
        for transfer in history {
            if self.position(&transfer.id).is_none() {
                self.all.push(transfer);
            }
        }
        self.all.sort_by_key(|transfer| transfer.at_ms);
        self.shape += 1;
    }

    pub fn apply(&mut self, transfer: Transfer) {
        let known = self.position(&transfer.id);
        let started = known.is_some_and(|index| {
            matches!(
                self.all[index].stage,
                TransferStage::Connecting | TransferStage::Running { .. }
            )
        });
        let gone = match transfer.stage {
            TransferStage::Cancelled => !started,
            TransferStage::Expired => transfer.incoming,
            _ => false,
        };
        match known {
            Some(index) if gone => {
                self.all.remove(index);
                self.shape += 1;
            }
            Some(index) => {
                if discriminant(&self.all[index].stage) != discriminant(&transfer.stage) {
                    self.shape += 1;
                }
                self.all[index] = transfer;
            }
            None if gone => {}
            None => {
                let place = self
                    .all
                    .partition_point(|other| other.at_ms <= transfer.at_ms);
                self.all.insert(place, transfer);
                self.shape += 1;
            }
        }
    }

    pub fn forget(&mut self, id: &str) {
        if let Some(index) = self.position(id) {
            self.all.remove(index);
            self.shape += 1;
        }
    }

    pub fn shape(&self) -> u64 {
        self.shape
    }

    pub fn with(&self, user_id: &str) -> impl Iterator<Item = &Transfer> {
        self.all
            .iter()
            .filter(move |transfer| *transfer.user_id == *user_id)
    }

    pub fn between<'a>(
        &'a self,
        user_id: &'a str,
        from_ms: u64,
        to_ms: u64,
    ) -> impl DoubleEndedIterator<Item = &'a Transfer> {
        let at = |ms: u64| self.all.partition_point(|transfer| transfer.at_ms < ms);
        let (from, to) = (at(from_ms), at(to_ms));
        self.all[from..to.max(from)]
            .iter()
            .filter(move |transfer| *transfer.user_id == *user_id)
    }

    pub fn waits(&self, user_id: &str) -> bool {
        self.with(user_id)
            .any(|transfer| transfer.incoming && transfer.stage == TransferStage::Offered)
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.all.iter().position(|transfer| *transfer.id == *id)
    }
}

#[cfg(test)]
mod tests {
    use TransferStage::{Cancelled, Connecting, Expired, Offered, Running};

    use super::*;

    const BOB: &str = "@bob:localhost";

    fn transfer(id: &str, at_ms: u64, incoming: bool, stage: TransferStage) -> Transfer {
        Transfer {
            id: id.into(),
            user_id: BOB.into(),
            name: "cat.zip".into(),
            size: 5,
            incoming,
            at_ms,
            stage,
        }
    }

    fn shown(incoming: bool, stages: &[TransferStage]) -> usize {
        let mut transfers = Transfers::default();
        for stage in stages {
            transfers.apply(transfer("a", 1, incoming, stage.clone()));
        }
        transfers.all.len()
    }

    #[test]
    fn an_offer_that_never_started_leaves_without_a_trace() {
        assert_eq!(shown(true, &[Offered]), 1);
        assert_eq!(shown(true, &[Offered, Cancelled]), 0);
        assert_eq!(shown(true, &[Offered, Expired]), 0);
        assert_eq!(shown(false, &[Offered, Expired]), 1);
        assert_eq!(shown(true, &[Offered, Connecting, Cancelled]), 1);
    }

    #[test]
    fn every_transfer_belongs_to_one_gap_between_messages() {
        let mut transfers = Transfers::new(vec![transfer("c", 30, true, Cancelled)]);
        transfers.apply(transfer("a", 10, true, Offered));
        transfers.apply(transfer("b", 20, false, Offered));
        let ids = |from, to| {
            transfers
                .between(BOB, from, to)
                .map(|found| found.id.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(0, 10), Vec::<String>::new());
        assert_eq!(ids(10, 30), ["a", "b"]);
        assert_eq!(ids(30, u64::MAX), ["c"]);
        assert!(
            transfers
                .between("@eve:localhost", 0, u64::MAX)
                .next()
                .is_none()
        );
    }

    #[test]
    fn only_a_new_stage_changes_the_shape() {
        let mut transfers = Transfers::default();
        transfers.apply(transfer("a", 1, true, Running { done: 1 }));
        let shape = transfers.shape();
        transfers.apply(transfer("a", 1, true, Running { done: 2 }));
        assert_eq!(transfers.shape(), shape);
        transfers.apply(transfer("a", 1, true, Cancelled));
        assert_ne!(transfers.shape(), shape);
    }
}
