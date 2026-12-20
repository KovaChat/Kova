use jiff::civil::Date;

#[derive(Debug, Default, PartialEq)]
pub struct Query {
    pub terms: Vec<String>,
    pub from: Vec<String>,
    pub rooms: Vec<String>,
    pub has_image: bool,
    pub has_file: bool,
    pub has_link: bool,
    pub before: Option<Date>,
    pub after: Option<Date>,
}

impl Query {
    pub fn parse(input: &str) -> Self {
        let mut query = Self::default();
        for word in words(input) {
            if !query.apply_filter(&word) {
                query.terms.push(word.to_lowercase());
            }
        }
        query
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn apply_filter(&mut self, word: &str) -> bool {
        let Some((key, value)) = word.split_once(':') else {
            return false;
        };
        if value.is_empty() {
            return matches!(
                key.to_lowercase().as_str(),
                "from" | "in" | "has" | "before" | "after"
            );
        }
        match key.to_lowercase().as_str() {
            "from" => self.from.push(value.trim_start_matches('@').to_owned()),
            "in" => self.rooms.push(value.trim_start_matches('#').to_owned()),
            "has" => match value.to_lowercase().as_str() {
                "image" => self.has_image = true,
                "file" => self.has_file = true,
                "link" => self.has_link = true,
                _ => return false,
            },
            "before" => match value.parse() {
                Ok(date) => self.before = Some(date),
                Err(_) => return false,
            },
            "after" => match value.parse() {
                Ok(date) => self.after = Some(date),
                Err(_) => return false,
            },
            _ => return false,
        }
        true
    }
}

fn words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for letter in input.chars() {
        match letter {
            '"' => quoted = !quoted,
            _ if letter.is_whitespace() && !quoted => words.push(std::mem::take(&mut word)),
            _ => word.push(letter),
        }
    }
    words.push(word);
    words.retain(|word| !word.is_empty());
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn words_and_filters_are_split() {
        let query = Query::parse(
            "Lunch from:@bob:localhost in:#General has:image has:LINK before:2026-12-01 after:2026-11-01 Plans",
        );
        assert_eq!(query.terms, ["lunch", "plans"]);
        assert_eq!(query.from, ["bob:localhost"]);
        assert_eq!(query.rooms, ["General"]);
        assert!(query.has_image && query.has_link && !query.has_file);
        assert_eq!(query.before, Some(date(2026, 12, 1)));
        assert_eq!(query.after, Some(date(2026, 11, 1)));
    }

    #[test]
    fn quotes_keep_names_with_spaces_together() {
        let query = Query::parse("in:\"Old Workshop\" from:\"Bob B\" \"lunch plans\" today");
        assert_eq!(query.rooms, ["Old Workshop"]);
        assert_eq!(query.from, ["Bob B"]);
        assert_eq!(query.terms, ["lunch plans", "today"]);
        assert_eq!(Query::parse("in:\"open quote").rooms, ["open quote"]);
    }

    #[test]
    fn unknown_or_broken_filters_stay_words() {
        let query = Query::parse("has:video before:soon note:this from:");
        assert_eq!(query.terms, ["has:video", "before:soon", "note:this"]);
        assert!(query.from.is_empty() && query.before.is_none());
        assert!(Query::parse("  from: ").is_empty());
        assert!(!Query::parse("has:file").is_empty());
    }
}
