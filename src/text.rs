//! Small questions about a piece of writing.

/// Counts words. Markdown marks such as `#` and `*` on their own don't count,
/// and a dash joins two words without making them one: `wait—what` is two.
pub fn count_words(text: &str) -> usize {
    text.split(|c: char| c.is_whitespace() || c == '—')
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
}

/// The last sentence written, to help the writer pick up where they left off.
pub fn last_sentence(text: &str) -> &str {
    let Some(paragraph) = text.lines().map(str::trim).rfind(|line| !line.is_empty()) else {
        return "";
    };
    let mut start = 0;
    let mut ended = false;
    for (i, c) in paragraph.char_indices() {
        match c {
            '.' | '!' | '?' | '…' => ended = true,
            // Closing quotes belong to the sentence they end.
            '"' | '\'' | '”' | '’' | ')' if ended => {}
            c if c.is_whitespace() && ended => {
                start = i;
                ended = false;
            }
            _ => ended = false,
        }
    }
    paragraph[start..].trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("  one\n\ntwo   three "), 3);
        assert_eq!(count_words("# The *end* - or not"), 4);
        assert_eq!(count_words("wait—what"), 2);
        assert_eq!(count_words("don't Привет 12"), 3);
    }

    #[test]
    fn finds_the_last_sentence() {
        assert_eq!(last_sentence(""), "");
        assert_eq!(last_sentence("Just this"), "Just this");
        assert_eq!(last_sentence("One. Two!\n\n"), "Two!");
        assert_eq!(
            last_sentence("First.\n\nIt was unfair. She got twelve."),
            "She got twelve."
        );
        assert_eq!(last_sentence("“Go.” He left"), "He left");
        assert_eq!(last_sentence("It cost 3.50 then"), "It cost 3.50 then");
    }
}
