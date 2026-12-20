use std::ops::Range;

use gpui::SharedString;
use kova_core::Verb;
use rustc_hash::FxHashSet;

use super::Row;
use super::notice::{NoticeRow, Run};

fn member(row: &Row) -> Option<&NoticeRow> {
    match row {
        Row::Notice(notice) if notice.member.is_some() => Some(notice),
        _ => None,
    }
}

fn member_mut(row: &mut Row) -> Option<&mut NoticeRow> {
    match row {
        Row::Notice(notice) if notice.member.is_some() => Some(notice),
        _ => None,
    }
}

pub fn collapse(rows: &mut [Row], dirty: Range<usize>) -> Option<Range<usize>> {
    let mut index = dirty.start.saturating_sub(1).min(rows.len());
    while index > 0 && member(&rows[index]).is_some() && member(&rows[index - 1]).is_some() {
        index -= 1;
    }
    let mut changed: Option<Range<usize>> = None;
    while index < rows.len() && index <= dirty.end {
        if member(&rows[index]).is_none() {
            index += 1;
            continue;
        }
        let start = index;
        while index < rows.len() && member(&rows[index]).is_some() {
            index += 1;
        }
        if let Some(run) = apply_run(&mut rows[start..index]) {
            let run = start + run.start..start + run.end;
            changed = Some(match changed {
                Some(changed) => changed.start.min(run.start)..changed.end.max(run.end),
                None => run,
            });
        }
    }
    changed
}

fn apply_run(run: &mut [Row]) -> Option<Range<usize>> {
    let expanded = run
        .iter()
        .filter_map(member)
        .any(|notice| notice.expanded());
    let summary = (run.len() > 1).then(|| summary(run.iter().filter_map(member)));
    let mut changed: Option<Range<usize>> = None;
    for (position, row) in run.iter_mut().enumerate() {
        let notice = member_mut(row).expect("run holds member notices");
        let was_visible = notice.visible();
        notice.run = match (&summary, position) {
            (None, _) => Run::Single,
            (Some(summary), 0) => Run::Head {
                summary: summary.clone(),
                expanded,
            },
            (Some(_), _) => Run::Member { shown: expanded },
        };
        if was_visible != notice.visible() || position == 0 {
            changed = Some(match changed {
                Some(changed) => changed.start..position + 1,
                None => position..position + 1,
            });
        }
    }
    changed
}

fn summary<'a>(notices: impl Iterator<Item = &'a NoticeRow>) -> SharedString {
    let mut groups: Vec<(Verb, &SharedString, usize)> = Vec::new();
    let mut seen: FxHashSet<(Verb, &str)> = FxHashSet::default();
    for notice in notices {
        let member = notice.member.as_ref().expect("run holds member notices");
        if !seen.insert((member.verb, &member.name)) {
            continue;
        }
        match groups.iter_mut().find(|group| group.0 == member.verb) {
            Some(group) => group.2 += 1,
            None => groups.push((member.verb, &member.name, 1)),
        }
    }
    groups
        .iter()
        .map(|(verb, name, count)| match count {
            1 => format!("{name} {}", verb.one),
            2 => format!("{name} and 1 other {}", verb.many),
            count => format!("{name} and {} others {}", count - 1, verb.many),
        })
        .collect::<Vec<_>>()
        .join(", ")
        .into()
}

pub fn toggle(rows: &mut [Row], head: usize) -> Range<usize> {
    let mut end = head + 1;
    let expanded = match rows.get_mut(head) {
        Some(Row::Notice(notice)) => match &mut notice.run {
            Run::Head { expanded, .. } => {
                *expanded = !*expanded;
                *expanded
            }
            _ => return head..head,
        },
        _ => return head..head,
    };
    while let Some(notice) = rows.get_mut(end).and_then(member_mut) {
        match &mut notice.run {
            Run::Member { shown } => *shown = expanded,
            _ => break,
        }
        end += 1;
    }
    head..end
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jiff::tz::TimeZone;
    use kova_core::{NicknameMap, Notice, RoleChange, StateChange};

    use super::*;

    fn notice(name: &str, change: StateChange) -> Row {
        let name: Arc<str> = name.into();
        Row::Notice(Box::new(NoticeRow::new(
            Notice {
                sender_id: name.clone(),
                sender_name: name.clone(),
                subject_id: name.clone(),
                subject_name: name,
                timestamp_ms: 0,
                change,
            },
            &TimeZone::UTC,
            true,
            &NicknameMap::default(),
        )))
    }

    fn head(rows: &[Row], index: usize) -> Option<String> {
        match &rows[index] {
            Row::Notice(notice) => match &notice.run {
                Run::Head { summary, .. } => Some(summary.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    fn visible(rows: &[Row]) -> Vec<bool> {
        rows.iter()
            .map(|row| match row {
                Row::Notice(notice) => notice.visible(),
                _ => true,
            })
            .collect()
    }

    #[test]
    fn consecutive_membership_changes_collapse_into_one_line() {
        let mut rows = vec![
            notice("alice", StateChange::Joined),
            notice("bob", StateChange::Joined),
            notice("carol", StateChange::Joined),
            notice("dave", StateChange::Left),
            notice("bob", StateChange::Joined),
            Row::Hidden,
            notice("erin", StateChange::Joined),
            notice("frank", StateChange::RoomName("x".into())),
        ];
        let length = rows.len();
        collapse(&mut rows, 0..length);
        assert_eq!(
            head(&rows, 0).as_deref(),
            Some("alice and 2 others joined, dave left")
        );
        assert_eq!(
            visible(&rows),
            [true, false, false, false, false, true, true, true]
        );
        assert_eq!(head(&rows, 6), None);
    }

    #[test]
    fn appending_extends_only_the_touched_run() {
        let mut rows = vec![
            notice("alice", StateChange::Joined),
            Row::Hidden,
            notice("bob", StateChange::Joined),
        ];
        collapse(&mut rows, 0..3);
        assert_eq!(head(&rows, 2), None);
        rows.push(notice("carol", StateChange::Invited));
        let changed = collapse(&mut rows, 3..4);
        assert_eq!(
            head(&rows, 2).as_deref(),
            Some("bob joined, carol was invited")
        );
        assert_eq!(changed, Some(2..4));
        assert_eq!(head(&rows, 0), None);
    }

    #[test]
    fn expanding_shows_every_member_and_survives_growth() {
        let mut rows = vec![
            notice("alice", StateChange::Joined),
            notice("bob", StateChange::Joined),
        ];
        collapse(&mut rows, 0..2);
        assert_eq!(toggle(&mut rows, 0), 0..2);
        assert_eq!(visible(&rows), [true, true]);
        rows.insert(0, notice("zoe", StateChange::Joined));
        collapse(&mut rows, 0..1);
        assert_eq!(head(&rows, 0).as_deref(), Some("zoe and 2 others joined"));
        assert_eq!(visible(&rows), [true, true, true]);
    }

    #[test]
    fn nicknames_replace_names_in_notices() {
        let Row::Notice(mut row) = notice("@bob:localhost", StateChange::Joined) else {
            panic!("a notice row");
        };
        let mut nicknames = NicknameMap::default();
        nicknames.insert("@bob:localhost".into(), "Bobby".into());
        assert!(row.refresh_names(&nicknames, &|_| None));
        assert_eq!(row.text.as_ref(), "Bobby joined");
        assert!(!row.refresh_names(&nicknames, &|_| None));
    }

    #[test]
    fn role_notices_name_the_member() {
        let change = StateChange::Roles(vec![RoleChange {
            user_id: "@ada:localhost".into(),
            level: 50,
        }]);
        let Row::Notice(mut row) = notice("bob", change) else {
            panic!("a notice row");
        };
        assert!(row.names_roles());
        assert!(row.refresh_names(&NicknameMap::default(), &|_| Some("Ada".into())));
        assert_eq!(
            row.text.as_ref(),
            "bob changed the role of Ada to Moderator"
        );
    }
}
