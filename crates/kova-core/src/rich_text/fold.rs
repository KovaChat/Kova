use crate::Fold;

const SHOWN_LINES: usize = 12;
const SHOWN_BYTES: usize = 1200;
const LEAST_HIDDEN_LINES: usize = 3;
const LEAST_HIDDEN_BYTES: usize = 1600;

pub(super) fn fold(code: &str) -> Option<Fold> {
    let mut end = 0;
    for (index, line) in code.split_inclusive('\n').take(SHOWN_LINES).enumerate() {
        let next = end + line.len();
        if next > SHOWN_BYTES {
            if index == 0 {
                end = code.floor_char_boundary(SHOWN_BYTES);
            }
            break;
        }
        end = next;
    }
    let shown = code[..end].strip_suffix('\n').map_or(end, str::len);
    let hidden_lines = code[shown..].matches('\n').count();
    let hidden_bytes = code.len() - shown;
    (hidden_lines >= LEAST_HIDDEN_LINES || hidden_bytes >= LEAST_HIDDEN_BYTES).then_some(Fold {
        end: shown,
        hidden_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_code_folds_and_never_hides_only_a_line_or_two() {
        let lines = |count: usize| vec!["line"; count].join("\n");
        assert_eq!(fold(&lines(SHOWN_LINES + 2)), None);
        let folded = fold(&lines(60)).unwrap();
        assert_eq!(folded.hidden_lines, 48);
        assert_eq!(&lines(60)[..folded.end], lines(SHOWN_LINES));
    }

    #[test]
    fn an_endless_line_folds_between_letters() {
        let folded = fold(&format!("a{}", "\u{e9}".repeat(50_000))).unwrap();
        assert_eq!((folded.end, folded.hidden_lines), (SHOWN_BYTES - 1, 0));
        let wide = vec!["x".repeat(500); 20].join("\n");
        let folded = fold(&wide).unwrap();
        assert_eq!(folded.hidden_lines, 18);
    }
}
