use std::{ops::Range, rc::Rc, sync::Arc};

use gpui::{App, SharedString};

use crate::people;

use super::Row;

const NAMED_READERS: usize = 10;

#[derive(Default)]
pub struct Receipts {
    readers: Rc<[(usize, Arc<str>)]>,
    last_read: Option<usize>,
    last_own: Option<usize>,
}

impl Receipts {
    pub fn update(&mut self, rows: &[Row], changed: Range<usize>, previous: usize) {
        let readers = splice(
            &self.readers,
            changed.clone(),
            previous,
            rows.len(),
            rows[changed].iter().enumerate().flat_map(|(index, row)| {
                let read_by: &[Arc<str>] = match row {
                    Row::Message(message) => &message.read_by,
                    _ => &[],
                };
                read_by.iter().map(move |reader| (index, reader.clone()))
            }),
        );
        self.last_read = readers.last().map(|(index, _)| *index);
        self.readers = readers.into();
        self.last_own = rows
            .iter()
            .rposition(|row| matches!(row, Row::Message(message) if message.own));
    }

    pub fn is_read(&self, index: usize) -> bool {
        self.last_read.is_some_and(|last| index <= last)
    }

    pub fn is_last_own(&self, index: usize) -> bool {
        self.last_own == Some(index)
    }

    pub fn readers(&self) -> Rc<[(usize, Arc<str>)]> {
        self.readers.clone()
    }
}

fn splice(
    readers: &[(usize, Arc<str>)],
    changed: Range<usize>,
    previous: usize,
    current: usize,
    found: impl Iterator<Item = (usize, Arc<str>)>,
) -> Vec<(usize, Arc<str>)> {
    let behind = current - changed.end;
    let kept_from = previous - behind;
    let before = readers.partition_point(|(index, _)| *index < changed.start);
    let after = readers.partition_point(|(index, _)| *index < kept_from);
    let mut spliced = readers[..before].to_vec();
    spliced.extend(found.map(|(index, reader)| (changed.start + index, reader)));
    spliced.extend(
        readers[after..]
            .iter()
            .map(|(index, reader)| (index - kept_from + changed.end, reader.clone())),
    );
    spliced
}

pub fn read_label(
    readers: &[(usize, Arc<str>)],
    index: usize,
    name: impl Fn(&str) -> SharedString,
) -> SharedString {
    let names: Vec<SharedString> = readers
        .iter()
        .filter(|(at, _)| *at >= index)
        .map(|(_, reader)| name(reader))
        .collect();
    let shown = names
        .iter()
        .take(NAMED_READERS)
        .map(SharedString::as_ref)
        .collect::<Vec<_>>()
        .join(", ");
    match names.len().saturating_sub(NAMED_READERS) {
        0 => format!("Read by {shown}").into(),
        1 => format!("Read by {shown} and 1 other").into(),
        others => format!("Read by {shown} and {others} others").into(),
    }
}

pub fn reader_name(user_id: &str, member: Option<SharedString>, cx: &App) -> SharedString {
    people::name(user_id, member.unwrap_or_else(|| user_id.into()), cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readers_move_with_the_rows_around_a_change() {
        let reader = |index: usize, user: &str| (index, Arc::<str>::from(user));
        let known = [reader(1, "@a:x"), reader(4, "@b:x"), reader(7, "@c:x")];
        let spliced = splice(&known, 3..6, 8, 10, [reader(0, "@d:x")].into_iter());
        assert_eq!(
            spliced,
            [
                reader(1, "@a:x"),
                reader(3, "@d:x"),
                reader(6, "@b:x"),
                reader(9, "@c:x")
            ]
        );
        let appended = splice(&known, 8..9, 8, 9, [reader(0, "@e:x")].into_iter());
        assert_eq!(appended.len(), 4);
        assert_eq!(appended[3], reader(8, "@e:x"));
    }

    #[test]
    fn read_label_names_readers_at_or_after_the_message() {
        let readers: Vec<(usize, Arc<str>)> =
            vec![(1, "@a:x".into()), (3, "@b:x".into()), (5, "@c:x".into())];
        let name = |user: &str| SharedString::from(user.to_string());
        assert_eq!(read_label(&readers, 2, name).as_ref(), "Read by @b:x, @c:x");
        let many: Vec<(usize, Arc<str>)> = (0..12).map(|i| (i, Arc::from(i.to_string()))).collect();
        assert_eq!(
            read_label(&many, 0, name).as_ref(),
            "Read by 0, 1, 2, 3, 4, 5, 6, 7, 8, 9 and 2 others"
        );
    }
}
