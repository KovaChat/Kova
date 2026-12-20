use std::sync::Arc;

use crate::emoji::{PackRef, batch::Applied};

const ALREADY_THERE: &str = "the same image is already in this pack";
const PACK_FULL: &str = "the pack is full";

#[derive(Clone, Debug)]
pub struct EditReport {
    pub pack: PackRef,
    pub added: Vec<Arc<str>>,
    pub renamed: Vec<(Arc<str>, Arc<str>)>,
    pub failed: Vec<(Arc<str>, Arc<str>)>,
    pub error: Option<Arc<str>>,
}

impl EditReport {
    pub(super) fn new(pack: PackRef) -> Self {
        Self {
            pack,
            added: Vec::new(),
            renamed: Vec::new(),
            failed: Vec::new(),
            error: None,
        }
    }

    pub(super) fn absorb(&mut self, applied: &Applied) {
        for (requested, unique) in &applied.added {
            self.added.push(unique.as_str().into());
            if requested != unique {
                self.renamed
                    .push((requested.as_str().into(), unique.as_str().into()));
            }
        }
        self.fail(&applied.skipped, ALREADY_THERE);
        self.fail(&applied.full, PACK_FULL);
    }

    pub(super) fn fail(&mut self, shortcodes: &[String], reason: &str) {
        self.failed.extend(
            shortcodes
                .iter()
                .map(|code| (code.as_str().into(), reason.into())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_list_renames_and_failures() {
        let mut report = EditReport::new(PackRef::Personal);
        report.absorb(&Applied {
            added: vec![("a".into(), "a".into()), ("b".into(), "b_2".into())],
            skipped: vec!["c".into()],
            full: vec!["d".into()],
        });
        assert_eq!(report.added, vec![Arc::from("a"), Arc::from("b_2")]);
        assert_eq!(report.renamed, vec![(Arc::from("b"), Arc::from("b_2"))]);
        let failed: Vec<(&str, &str)> = report
            .failed
            .iter()
            .map(|(code, reason)| (&**code, &**reason))
            .collect();
        assert_eq!(failed, vec![("c", ALREADY_THERE), ("d", PACK_FULL)]);
    }
}
