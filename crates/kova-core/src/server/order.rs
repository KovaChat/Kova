const FIRST: i16 = b' ' as i16;
const LAST: i16 = b'~' as i16;
const MAX_LENGTH: usize = 50;
const SPREAD_STEP: usize = 1000;
const SPREAD_WIDTH: usize = 6;

pub(crate) fn between(lower: Option<&str>, upper: Option<&str>) -> Option<String> {
    let lower = lower.unwrap_or_default().as_bytes();
    let mut upper = upper.map(str::as_bytes);
    if upper.is_some_and(|upper| upper <= lower) {
        return None;
    }
    let mut tied_lower = true;
    let mut key = Vec::new();
    for index in 0..MAX_LENGTH {
        let low = match lower.get(index) {
            Some(&byte) if tied_lower => i16::from(byte),
            _ => FIRST - 1,
        };
        let high = match upper {
            Some(upper) => i16::from(*upper.get(index)?),
            None => LAST + 1,
        };
        if high - low >= 2 {
            key.push(((low + high) / 2) as u8);
            return String::from_utf8(key).ok();
        }
        if high - low == 1 && low >= FIRST {
            key.push(low as u8);
            upper = None;
        } else if high - low == 1 {
            key.push(high as u8);
            tied_lower = false;
        } else {
            key.push(low as u8);
        }
    }
    None
}

pub(crate) fn reorder(orders: &[Option<&str>], from: usize, to: usize) -> Vec<(usize, String)> {
    let mut sequence: Vec<usize> = (0..orders.len()).collect();
    let moved = sequence.remove(from);
    sequence.insert(to, moved);
    let mut prefix_length = sequence.len();
    while prefix_length > 0 {
        let index = sequence[prefix_length - 1];
        let follows_next = sequence.get(prefix_length).is_none_or(|&next| index < next);
        if orders[index].is_some() || !follows_next {
            break;
        }
        prefix_length -= 1;
    }
    let prefix = &sequence[..prefix_length];
    fill(orders, prefix).unwrap_or_else(|| spread(orders, &sequence))
}

pub(crate) fn insert(orders: &[Option<&str>], to: usize) -> (Option<String>, Vec<(usize, String)>) {
    let mut all = orders.to_vec();
    all.push(None);
    let moved = orders.len();
    let mut writes = reorder(&all, moved, to.min(moved));
    let key = writes
        .iter()
        .position(|(index, _)| *index == moved)
        .map(|position| writes.remove(position).1);
    (key, writes)
}

fn fill(orders: &[Option<&str>], prefix: &[usize]) -> Option<Vec<(usize, String)>> {
    let kept = increasing_keys(orders, prefix);
    let mut writes = Vec::new();
    let mut lower: Option<String> = None;
    for (position, &index) in prefix.iter().enumerate() {
        if kept[position] {
            lower = orders[index].map(str::to_string);
            continue;
        }
        let upper = prefix[position..]
            .iter()
            .zip(&kept[position..])
            .find(|(_, keep)| **keep)
            .and_then(|(&next, _)| orders[next]);
        let key = between(lower.as_deref(), upper)?;
        writes.push((index, key.clone()));
        lower = Some(key);
    }
    Some(writes)
}

fn increasing_keys(orders: &[Option<&str>], prefix: &[usize]) -> Vec<bool> {
    let keys: Vec<Option<&str>> = prefix.iter().map(|&index| orders[index]).collect();
    let mut length = vec![0usize; keys.len()];
    let mut previous = vec![None; keys.len()];
    for current in 0..keys.len() {
        let Some(key) = keys[current] else {
            continue;
        };
        length[current] = 1;
        for before in 0..current {
            if keys[before].is_some_and(|earlier| earlier < key)
                && length[before] + 1 > length[current]
            {
                length[current] = length[before] + 1;
                previous[current] = Some(before);
            }
        }
    }
    let mut kept = vec![false; keys.len()];
    let mut cursor = (0..keys.len())
        .filter(|&index| length[index] > 0)
        .max_by_key(|&index| length[index]);
    while let Some(index) = cursor {
        kept[index] = true;
        cursor = previous[index];
    }
    kept
}

fn spread(orders: &[Option<&str>], sequence: &[usize]) -> Vec<(usize, String)> {
    sequence
        .iter()
        .enumerate()
        .map(|(position, &index)| {
            let key = format!("{:0SPREAD_WIDTH$}", (position + 1) * SPREAD_STEP);
            (index, key)
        })
        .filter(|(index, key)| orders[*index] != Some(key.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted_after(orders: &[Option<&str>], from: usize, to: usize) -> (Vec<usize>, usize) {
        let writes = reorder(orders, from, to);
        let mut keys: Vec<Option<String>> =
            orders.iter().map(|key| key.map(String::from)).collect();
        for (index, key) in &writes {
            keys[*index] = Some(key.clone());
        }
        let mut indices: Vec<usize> = (0..orders.len()).collect();
        indices.sort_by(|left, right| match (&keys[*left], &keys[*right]) {
            (Some(a), Some(b)) => a.cmp(b).then(left.cmp(right)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => left.cmp(right),
        });
        (indices, writes.len())
    }

    #[test]
    fn between_finds_a_key_inside_any_gap() {
        for (lower, upper) in [
            (None, None),
            (Some("a"), Some("b")),
            (Some("a"), Some("a!")),
            (Some("~"), None),
            (None, Some("  !")),
            (Some("ab"), Some("abc")),
        ] {
            let key = between(lower, upper).unwrap();
            assert!(lower.is_none_or(|lower| lower < key.as_str()));
            assert!(upper.is_none_or(|upper| key.as_str() < upper));
            assert!(key.bytes().all(|byte| (b' '..=b'~').contains(&byte)));
        }
    }

    #[test]
    fn between_fails_without_room() {
        assert_eq!(between(None, Some(" ")), None);
        assert_eq!(between(Some("b"), Some("a")), None);
        assert_eq!(between(Some("a"), Some("a")), None);
        assert_eq!(between(Some("a"), Some("a ")), None);
    }

    #[test]
    fn moving_within_ordered_children_rewrites_one_key() {
        let orders = [Some("a"), Some("b"), Some("c"), Some("d")];
        assert_eq!(sorted_after(&orders, 3, 1), (vec![0, 3, 1, 2], 1));
        assert_eq!(sorted_after(&orders, 0, 1), (vec![1, 0, 2, 3], 1));
    }

    #[test]
    fn moving_unordered_children_keeps_the_tail_unordered() {
        let orders = [None, None, None];
        assert_eq!(sorted_after(&orders, 0, 1), (vec![1, 0, 2], 1));
        assert_eq!(sorted_after(&orders, 2, 0), (vec![2, 0, 1], 1));
        assert_eq!(sorted_after(&orders, 1, 2), (vec![0, 2, 1], 2));
    }

    #[test]
    fn mixed_children_end_in_the_requested_order() {
        let orders = [Some("m"), None, Some("m"), None];
        assert_eq!(sorted_after(&orders, 3, 0).0, vec![3, 0, 1, 2]);
    }

    fn sorted_after_insert(orders: &[Option<&str>], to: usize) -> Vec<usize> {
        let (key, writes) = insert(orders, to);
        let mut keys: Vec<Option<String>> =
            orders.iter().map(|key| key.map(String::from)).collect();
        keys.push(key);
        for (index, key) in writes {
            assert!(index < orders.len());
            keys[index] = Some(key);
        }
        let mut indices: Vec<usize> = (0..keys.len()).collect();
        indices.sort_by(|left, right| match (&keys[*left], &keys[*right]) {
            (Some(a), Some(b)) => a.cmp(b).then(left.cmp(right)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => left.cmp(right),
        });
        indices
    }

    #[test]
    fn a_room_moved_into_another_category_lands_where_it_was_dropped() {
        let ordered = [Some("a"), Some("b"), Some("c")];
        assert_eq!(sorted_after_insert(&ordered, 0), vec![3, 0, 1, 2]);
        assert_eq!(sorted_after_insert(&ordered, 1), vec![0, 3, 1, 2]);
        assert_eq!(sorted_after_insert(&ordered, 3), vec![0, 1, 2, 3]);
        assert_eq!(insert(&ordered, 1).1.len(), 0);
        let unordered = [None, None];
        assert_eq!(sorted_after_insert(&unordered, 0), vec![2, 0, 1]);
        assert_eq!(sorted_after_insert(&unordered, 1), vec![0, 2, 1]);
        assert_eq!(insert(&unordered, 2), (None, Vec::new()));
        assert_eq!(sorted_after_insert(&[], 0), vec![0]);
        assert_eq!(sorted_after_insert(&[Some("m"), None], 2), vec![0, 1, 2]);
    }

    #[test]
    fn full_gaps_fall_back_to_spread_keys() {
        let orders = [Some(" "), Some("  "), None];
        let (indices, _) = sorted_after(&orders, 2, 0);
        assert_eq!(indices, vec![2, 0, 1]);
    }
}
