use std::path::Path;

pub const MAX_IMAGE_BYTES: u64 = 1024 * 1024;
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "gif", "webp", "jpg", "jpeg"];
const FALLBACK_SHORTCODE: &str = "emoji";
const FIRST_SUFFIX: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcodeProblem {
    Empty,
    Invalid,
    Taken,
}

pub fn shortcode_problem(code: &str, taken: bool) -> Option<ShortcodeProblem> {
    if code.is_empty() {
        Some(ShortcodeProblem::Empty)
    } else if !code.chars().all(is_valid_char) {
        Some(ShortcodeProblem::Invalid)
    } else if taken {
        Some(ShortcodeProblem::Taken)
    } else {
        None
    }
}

pub fn shortcode_from_file_name(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name);
    slug(stem)
}

pub(super) fn slug(text: &str) -> String {
    let code: String = text
        .trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| {
            if character.is_whitespace() {
                '_'
            } else {
                character
            }
        })
        .filter(|character| is_valid_char(*character))
        .collect();
    let code = code.trim_matches('_');
    if code.is_empty() {
        FALLBACK_SHORTCODE.to_string()
    } else {
        code.to_string()
    }
}

pub fn unique_shortcode(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (FIRST_SUFFIX..)
        .map(|suffix| format!("{base}_{suffix}"))
        .find(|candidate| !taken(candidate))
        .expect("an unused suffix exists")
}

pub fn is_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn is_valid_char(character: char) -> bool {
    character.is_ascii_lowercase()
        || character.is_ascii_digit()
        || matches!(character, '_' | '-' | '+')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_become_lowercase_shortcodes() {
        assert_eq!(
            shortcode_from_file_name("Party Parrot!.gif"),
            "party_parrot"
        );
        assert_eq!(shortcode_from_file_name("blob cat (1).PNG"), "blob_cat_1");
        assert_eq!(shortcode_from_file_name("thumbs-up+1.webp"), "thumbs-up+1");
        assert_eq!(shortcode_from_file_name("archive.tar.gz"), "archivetar");
        assert_eq!(shortcode_from_file_name("\u{1f600}.png"), "emoji");
        assert_eq!(shortcode_from_file_name(" _x_ .jpg"), "x");
    }

    #[test]
    fn shortcodes_are_checked_for_shape_and_conflicts() {
        assert_eq!(shortcode_problem("blob_cat-2+", false), None);
        assert_eq!(shortcode_problem("", false), Some(ShortcodeProblem::Empty));
        assert_eq!(
            shortcode_problem("Blob", false),
            Some(ShortcodeProblem::Invalid)
        );
        assert_eq!(
            shortcode_problem("a b", false),
            Some(ShortcodeProblem::Invalid)
        );
        assert_eq!(
            shortcode_problem("blob", true),
            Some(ShortcodeProblem::Taken)
        );
    }

    #[test]
    fn duplicates_get_numbered_suffixes() {
        let taken = ["blob", "blob_2", "cat"];
        let is_taken = |code: &str| taken.contains(&code);
        assert_eq!(unique_shortcode("blob", is_taken), "blob_3");
        assert_eq!(unique_shortcode("cat", is_taken), "cat_2");
        assert_eq!(unique_shortcode("dog", is_taken), "dog");
    }

    #[test]
    fn only_supported_image_extensions_count() {
        assert!(is_image_file(Path::new("a/b/Cat.JPG")));
        assert!(is_image_file(Path::new("cat.webp")));
        assert!(!is_image_file(Path::new("cat.svg")));
        assert!(!is_image_file(Path::new("cat")));
    }
}
