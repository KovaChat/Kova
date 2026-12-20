use gpui::SharedString;
use kova_core::EditReport;

const MAX_LISTED_RENAMES: usize = 3;

pub(super) fn summary(report: &EditReport) -> (SharedString, bool) {
    if let Some(error) = &report.error {
        return (sentence(error), true);
    }
    let mut parts: Vec<String> = Vec::new();
    match report.added.len() {
        0 => {}
        1 => parts.push(format!("Added :{}:.", report.added[0])),
        count => parts.push(format!("Added {count} emoji.")),
    }
    for (requested, unique) in report.renamed.iter().take(MAX_LISTED_RENAMES) {
        parts.push(format!(":{requested}: was taken, so it is :{unique}:."));
    }
    match report.failed.as_slice() {
        [] => {}
        [(code, reason)] => parts.push(format!(":{code}: failed: {reason}.")),
        [(_, reason), rest @ ..] if rest.iter().all(|(_, other)| other == reason) => {
            parts.push(format!("{} failed: {reason}.", rest.len() + 1))
        }
        failed => parts.push(format!("{} failed.", failed.len())),
    }
    if parts.is_empty() {
        parts.push("Saved.".into());
    }
    (parts.join(" ").into(), !report.failed.is_empty())
}

fn sentence(text: &str) -> SharedString {
    let mut chars = text.trim().chars();
    let mut sentence: String = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    sentence.into()
}

#[cfg(test)]
mod tests {
    use kova_core::PackRef;

    use super::*;

    fn report() -> EditReport {
        EditReport {
            pack: PackRef::Personal,
            added: Vec::new(),
            renamed: Vec::new(),
            failed: Vec::new(),
            error: None,
        }
    }

    #[test]
    fn reports_read_as_short_sentences() {
        assert_eq!(summary(&report()), ("Saved.".into(), false));
        let mut added = report();
        added.added = vec!["a".into(), "b_2".into()];
        added.renamed = vec![("b".into(), "b_2".into())];
        added.failed = vec![("c".into(), "the pack is full".into())];
        assert_eq!(
            summary(&added),
            (
                "Added 2 emoji. :b: was taken, so it is :b_2:. :c: failed: the pack is full."
                    .into(),
                true
            )
        );
        let mut same = report();
        same.failed = vec![
            ("a".into(), "the pack is full".into()),
            ("b".into(), "the pack is full".into()),
        ];
        assert_eq!(
            summary(&same).0,
            SharedString::from("2 failed: the pack is full.")
        );
        same.failed.push(("c".into(), "not a PNG".into()));
        assert_eq!(summary(&same).0, SharedString::from("3 failed."));
        let mut failed = report();
        failed.error = Some("failed to save the emoji pack: forbidden".into());
        assert_eq!(
            summary(&failed),
            ("Failed to save the emoji pack: forbidden.".into(), true)
        );
    }
}
