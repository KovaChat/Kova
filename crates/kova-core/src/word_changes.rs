use std::ops::Range;

const MOST_COMPARISONS: usize = 250_000;

pub(crate) fn replaced_words(old: &str, new: &str) -> Vec<Range<usize>> {
    let old_words = words(old);
    let new_words: Vec<&str> = new.split_whitespace().collect();
    let text = |index: usize| &old[old_words[index].clone()];
    let shortest = old_words.len().min(new_words.len());
    let before = (0..shortest)
        .take_while(|index| text(*index) == new_words[*index])
        .count();
    let after = (1..=shortest - before)
        .take_while(|back| text(old_words.len() - back) == new_words[new_words.len() - back])
        .count();
    let old_middle = before..old_words.len() - after;
    let new_middle = &new_words[before..new_words.len() - after];
    if old_middle.len().saturating_mul(new_middle.len()) > MOST_COMPARISONS {
        return Vec::new();
    }
    let replaced = missing(
        &old_middle.clone().map(text).collect::<Vec<_>>(),
        new_middle,
    );
    if replaced.len() * 2 > old_words.len() {
        return Vec::new();
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut previous = None;
    for index in replaced.into_iter().map(|index| before + index) {
        let word = old_words[index].clone();
        match ranges.last_mut() {
            Some(range) if previous.is_some_and(|previous| previous + 1 == index) => {
                range.end = word.end;
            }
            _ => ranges.push(word),
        }
        previous = Some(index);
    }
    ranges
}

fn words(text: &str) -> Vec<Range<usize>> {
    text.split_whitespace()
        .map(|word| {
            let start = word.as_ptr().addr() - text.as_ptr().addr();
            start..start + word.len()
        })
        .collect()
}

fn missing(old: &[&str], new: &[&str]) -> Vec<usize> {
    let width = new.len() + 1;
    let mut common = vec![0_u32; (old.len() + 1) * width];
    for row in (0..old.len()).rev() {
        for column in (0..new.len()).rev() {
            let cell = row * width + column;
            common[cell] = if old[row] == new[column] {
                common[cell + width + 1] + 1
            } else {
                common[cell + width].max(common[cell + 1])
            };
        }
    }
    let mut missing = Vec::new();
    let (mut row, mut column) = (0, 0);
    while row < old.len() {
        let cell = row * width + column;
        if column < new.len() && old[row] == new[column] {
            row += 1;
            column += 1;
        } else if column < new.len() && common[cell + 1] > common[cell + width] {
            column += 1;
        } else {
            missing.push(row);
            row += 1;
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replaced<'a>(old: &'a str, new: &str) -> Vec<&'a str> {
        replaced_words(old, new)
            .into_iter()
            .map(|range| &old[range])
            .collect()
    }

    #[test]
    fn only_words_that_are_gone_are_marked() {
        assert_eq!(
            replaced(
                "Meet at the caf\u{e9} at 8:00",
                "Meet at the station at 8:30"
            ),
            ["caf\u{e9}", "8:00"]
        );
        assert_eq!(
            replaced("we go to the\n old park today", "we go to the lake today"),
            ["old park"]
        );
        assert_eq!(replaced("one two three", "one three"), ["two"]);
        assert!(replaced("one two", "zero one and two more").is_empty());
        assert!(replaced("", "new").is_empty());
        assert!(replaced("same", "same").is_empty());
    }

    #[test]
    fn rewrites_and_endless_texts_are_not_marked() {
        assert!(replaced("helo", "hello").is_empty());
        assert!(replaced("one two three", "four five three").is_empty());
        let old = "a b ".repeat(MOST_COMPARISONS);
        assert!(replaced(&old, &"b c ".repeat(MOST_COMPARISONS)).is_empty());
    }
}
