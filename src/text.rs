//! Small questions about a piece of writing.

/// Counts words. Markdown marks such as `#` and `*` on their own don't count,
/// and a dash joins two words without making them one: `wait—what` is two.
pub fn count_words(text: &str) -> usize {
    // Cut the text at spaces, new lines and long dashes.
    text.split(|c: char| c.is_whitespace() || c == '—')
        // Keep the pieces with a letter or a number in them.
        .filter(|word| word.chars().any(char::is_alphanumeric))
        // Count them.
        .count()
}

/// The last sentence written, to help the writer pick up where they left off.
pub fn last_sentence(text: &str) -> &str {
    // Find the last line that isn't empty. If there is none,
    let Some(paragraph) = text.lines().map(str::trim).rfind(|line| !line.is_empty()) else {
        // there is no sentence either.
        return "";
    };
    // Where the last sentence starts. So far, at the beginning.
    let mut start = 0;
    // Whether a sentence has just ended.
    let mut ended = false;
    // Go through the paragraph letter by letter:
    for (i, c) in paragraph.char_indices() {
        // It depends on the letter:
        match c {
            // these end a sentence.
            '.' | '!' | '?' | '…' => ended = true,
            // Closing quotes belong to the sentence they end.
            '"' | '\'' | '”' | '’' | ')' if ended => {}
            // A space after the end:
            c if c.is_whitespace() && ended => {
                // the next sentence starts here,
                start = i;
                // and hasn't ended yet.
                ended = false;
            }
            // Anything else means that the sentence goes on.
            _ => ended = false,
        }
    }
    // Give everything from there to the end.
    paragraph[start..].trim()
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // The next function is a test.
    #[test]
    // Checks how words are counted.
    fn counts_words() {
        // Nothing has no words.
        assert_eq!(count_words(""), 0);
        // Extra spaces and lines don't matter.
        assert_eq!(count_words("  one\n\ntwo   three "), 3);
        // Signs by themselves aren't words.
        assert_eq!(count_words("# The *end* - or not"), 4);
        // A long dash separates two words.
        assert_eq!(count_words("wait—what"), 2);
        // Short forms, other alphabets and numbers count as one each.
        assert_eq!(count_words("don't Привет 12"), 3);
    }

    // The next function is a test.
    #[test]
    // Checks how the last sentence is found.
    fn finds_the_last_sentence() {
        // Nothing gives nothing.
        assert_eq!(last_sentence(""), "");
        // A text with no full stop is one sentence.
        assert_eq!(last_sentence("Just this"), "Just this");
        // Empty lines at the end don't matter.
        assert_eq!(last_sentence("One. Two!\n\n"), "Two!");
        // Check that these two are the same:
        assert_eq!(
            // With more paragraphs and sentences,
            last_sentence("First.\n\nIt was unfair. She got twelve."),
            // only the very last sentence is used.
            "She got twelve."
        );
        // A sentence can end inside quotes.
        assert_eq!(last_sentence("“Go.” He left"), "He left");
        // A dot in a number doesn't end one.
        assert_eq!(last_sentence("It cost 3.50 then"), "It cost 3.50 then");
    }
}
