use std::ops::Range;

use matrix_sdk_ui::eyeball_im::VectorDiff;

use crate::Error;

#[derive(Clone, Debug)]
pub enum ListChange<T> {
    Append(Vec<T>),
    Clear,
    PushFront(T),
    PushBack(T),
    PopFront,
    PopBack,
    Insert { index: usize, value: T },
    Set { index: usize, value: T },
    Remove { index: usize },
    Truncate { length: usize },
    Reset(Vec<T>),
}

impl<T> ListChange<T> {
    pub(crate) fn from_diff<S: Clone>(diff: VectorDiff<S>, convert: impl Fn(S) -> T) -> Self {
        match diff {
            VectorDiff::Append { values } => {
                Self::Append(values.into_iter().map(convert).collect())
            }
            VectorDiff::Clear => Self::Clear,
            VectorDiff::PushFront { value } => Self::PushFront(convert(value)),
            VectorDiff::PushBack { value } => Self::PushBack(convert(value)),
            VectorDiff::PopFront => Self::PopFront,
            VectorDiff::PopBack => Self::PopBack,
            VectorDiff::Insert { index, value } => Self::Insert {
                index,
                value: convert(value),
            },
            VectorDiff::Set { index, value } => Self::Set {
                index,
                value: convert(value),
            },
            VectorDiff::Remove { index } => Self::Remove { index },
            VectorDiff::Truncate { length } => Self::Truncate { length },
            VectorDiff::Reset { values } => Self::Reset(values.into_iter().map(convert).collect()),
        }
    }

    pub(crate) fn map_ref<U>(&self, convert: impl Fn(&T) -> U) -> ListChange<U> {
        match self {
            Self::Append(values) => ListChange::Append(values.iter().map(convert).collect()),
            Self::Clear => ListChange::Clear,
            Self::PushFront(value) => ListChange::PushFront(convert(value)),
            Self::PushBack(value) => ListChange::PushBack(convert(value)),
            Self::PopFront => ListChange::PopFront,
            Self::PopBack => ListChange::PopBack,
            Self::Insert { index, value } => ListChange::Insert {
                index: *index,
                value: convert(value),
            },
            Self::Set { index, value } => ListChange::Set {
                index: *index,
                value: convert(value),
            },
            Self::Remove { index } => ListChange::Remove { index: *index },
            Self::Truncate { length } => ListChange::Truncate { length: *length },
            Self::Reset(values) => ListChange::Reset(values.iter().map(convert).collect()),
        }
    }

    pub fn map<U>(self, convert: impl Fn(T) -> U) -> ListChange<U> {
        match self {
            Self::Append(values) => ListChange::Append(values.into_iter().map(convert).collect()),
            Self::Clear => ListChange::Clear,
            Self::PushFront(value) => ListChange::PushFront(convert(value)),
            Self::PushBack(value) => ListChange::PushBack(convert(value)),
            Self::PopFront => ListChange::PopFront,
            Self::PopBack => ListChange::PopBack,
            Self::Insert { index, value } => ListChange::Insert {
                index,
                value: convert(value),
            },
            Self::Set { index, value } => ListChange::Set {
                index,
                value: convert(value),
            },
            Self::Remove { index } => ListChange::Remove { index },
            Self::Truncate { length } => ListChange::Truncate { length },
            Self::Reset(values) => ListChange::Reset(values.into_iter().map(convert).collect()),
        }
    }

    fn fits(&self, length: usize) -> bool {
        match self {
            Self::PopFront | Self::PopBack => length > 0,
            Self::Insert { index, .. } => *index <= length,
            Self::Set { index, .. } | Self::Remove { index } => *index < length,
            Self::Truncate { length: shorter } => *shorter <= length,
            Self::Append(_)
            | Self::Clear
            | Self::PushFront(_)
            | Self::PushBack(_)
            | Self::Reset(_) => true,
        }
    }

    // Says which rows were replaced and by how many, or nothing when the change
    // belongs to another list. The list then stays as it is.
    pub(crate) fn apply(self, list: &mut Vec<T>) -> Option<(Range<usize>, usize)> {
        let length = list.len();
        if !self.fits(length) {
            return None;
        }
        let (replaced, values) = match self {
            Self::Append(values) => (length..length, values),
            Self::Clear => (0..length, Vec::new()),
            Self::PushFront(value) => (0..0, vec![value]),
            Self::PushBack(value) => (length..length, vec![value]),
            Self::PopFront => (0..1, Vec::new()),
            Self::PopBack => (length - 1..length, Vec::new()),
            Self::Insert { index, value } => (index..index, vec![value]),
            Self::Set { index, value } => (index..index + 1, vec![value]),
            Self::Remove { index } => (index..index + 1, Vec::new()),
            Self::Truncate { length: shorter } => (shorter..length, Vec::new()),
            Self::Reset(values) => (0..length, values),
        };
        let count = values.len();
        list.splice(replaced.clone(), values);
        Some((replaced, count))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Rooms,
    Messages,
    Thread,
    Pins,
}

impl ListKind {
    pub(crate) fn report(self) {
        const BROKEN: &str = "a change didn't fit";
        drop(match self {
            Self::Rooms => Error::text("keep the rooms in step", BROKEN),
            Self::Messages => Error::text("keep the messages in step", BROKEN),
            Self::Thread => Error::text("keep the thread in step", BROKEN),
            Self::Pins => Error::text("keep the pinned messages in step", BROKEN),
        });
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Applied {
    Changed(Range<usize>, usize),
    Ignored,
    Broken,
}

// Keeps a copy of a list in step. An empty or broken copy takes nothing until
// the whole list comes, because changes of an older one can still be on the way.
#[derive(Debug, Default)]
pub struct ListFollower {
    in_step: bool,
}

impl ListFollower {
    pub fn restart(&mut self) {
        self.in_step = false;
    }

    pub fn apply<T>(&mut self, change: ListChange<T>, list: &mut Vec<T>) -> Applied {
        self.in_step |= matches!(change, ListChange::Reset(_));
        if !self.in_step {
            return Applied::Ignored;
        }
        match change.apply(list) {
            Some((replaced, count)) => Applied::Changed(replaced, count),
            None => {
                self.in_step = false;
                Applied::Broken
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use matrix_sdk_ui::eyeball_im::Vector;

    use super::*;

    fn apply_all(list: &mut Vec<u8>, changes: Vec<ListChange<u8>>) -> Vec<(Range<usize>, usize)> {
        changes
            .into_iter()
            .map(|change| change.apply(list).unwrap())
            .collect()
    }

    #[test]
    fn apply_reports_replaced_range_and_new_count() {
        let mut list = vec![1, 2, 3];
        let splices = apply_all(
            &mut list,
            vec![
                ListChange::PushFront(0),
                ListChange::Set { index: 1, value: 9 },
                ListChange::Remove { index: 2 },
                ListChange::Append(vec![4, 5]),
                ListChange::Truncate { length: 3 },
                ListChange::PopBack,
            ],
        );
        assert_eq!(list, vec![0, 9]);
        assert_eq!(
            splices,
            vec![
                (0..0, 1),
                (1..2, 1),
                (2..3, 0),
                (3..3, 2),
                (3..5, 0),
                (2..3, 0)
            ]
        );
    }

    #[test]
    fn reset_replaces_everything() {
        let mut list = vec![1, 2];
        assert_eq!(
            ListChange::Reset(vec![7, 8, 9]).apply(&mut list),
            Some((0..2, 3))
        );
        assert_eq!(list, vec![7, 8, 9]);
    }

    struct Random(u32);

    impl Random {
        fn below(&mut self, most: usize) -> usize {
            self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (self.0 >> 16) as usize % most
        }

        fn diff(&mut self, length: usize) -> VectorDiff<usize> {
            let value = self.below(1000);
            let values = (0..self.below(4)).collect();
            match self.below(14) {
                0 => VectorDiff::Append { values },
                1 => VectorDiff::Clear,
                2 => VectorDiff::PushFront { value },
                3 if length > 0 => VectorDiff::PopFront,
                4 if length > 0 => VectorDiff::PopBack,
                5 | 6 if length > 0 => VectorDiff::Remove {
                    index: self.below(length),
                },
                7 | 8 if length > 0 => VectorDiff::Set {
                    index: self.below(length),
                    value,
                },
                9 if length > 20 => VectorDiff::Truncate { length: 15 },
                10 => VectorDiff::Reset { values },
                11 => VectorDiff::PushBack { value },
                _ => VectorDiff::Insert {
                    index: self.below(length + 1),
                    value,
                },
            }
        }
    }

    #[test]
    fn a_copy_stays_like_its_source() {
        let mut random = Random(7);
        let (mut source, mut copy) = (Vector::new(), Vec::new());
        for _ in 0..20_000 {
            let diff = random.diff(source.len());
            diff.clone().apply(&mut source);
            ListChange::from_diff(diff, |value| value)
                .apply(&mut copy)
                .unwrap();
            assert!(source.iter().eq(&copy));
        }
    }

    #[test]
    fn a_copy_that_is_emptied_at_any_time_comes_back_in_step() {
        let mut random = Random(3);
        let (mut source, mut copy) = (Vector::new(), Vec::new());
        let mut follower = ListFollower::default();
        let mut on_the_way = std::collections::VecDeque::from([ListChange::Reset(Vec::new())]);
        let mut reopened = 0;
        for _ in 0..50_000 {
            match random.below(40) {
                0 => {
                    copy.clear();
                    follower.restart();
                    reopened += 1;
                }
                1..20 => {
                    let diff = random.diff(source.len());
                    diff.clone().apply(&mut source);
                    let change = ListChange::from_diff(diff, |value| value);
                    on_the_way.push_back(change);
                }
                _ => {
                    if let Some(change) = on_the_way.pop_front() {
                        assert_ne!(follower.apply(change, &mut copy), Applied::Broken);
                    }
                }
            }
            if reopened > 0 && random.below(3) == 0 {
                reopened -= 1;
                let values = source.iter().copied().collect();
                on_the_way.push_back(ListChange::Reset(values));
            }
            if on_the_way.is_empty() && reopened == 0 && follower.in_step {
                assert!(source.iter().eq(&copy));
            }
        }
    }

    #[test]
    fn a_change_that_does_not_fit_waits_for_the_whole_list() {
        let mut follower = ListFollower::default();
        let mut list = Vec::new();
        assert_eq!(
            follower.apply(ListChange::PushBack(1), &mut list),
            Applied::Ignored
        );
        follower.apply(ListChange::Reset(vec![1, 2]), &mut list);
        for change in [
            ListChange::Remove { index: 2 },
            ListChange::Set { index: 2, value: 0 },
            ListChange::Insert { index: 3, value: 0 },
            ListChange::Truncate { length: 3 },
        ] {
            follower.apply(ListChange::Reset(vec![1, 2]), &mut list);
            assert_eq!(follower.apply(change, &mut list), Applied::Broken);
            assert_eq!(
                follower.apply(ListChange::PopBack, &mut list),
                Applied::Ignored
            );
            assert_eq!(list, [1, 2]);
        }
    }
}
