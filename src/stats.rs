//! What the Stats section says about a scene.

// Borrow our way of counting words.
use crate::text::count_words;

/// Roughly a printed page, and roughly what people read in a minute.
const WORDS_ON_A_PAGE: f64 = 250.;
// How fast people read, more or less.
const WORDS_READ_A_MINUTE: usize = 250;

/// Short forms whose full stop doesn't end a sentence.
const SHORT_FORMS: [&str; 6] = ["Mr.", "Mrs.", "Ms.", "Dr.", "St.", "Prof."];

// Let these counts be copied, compared, printed and started at 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
// The counts for a text.
pub struct Stats {
    // How many words.
    pub words: usize,
    /// Letters, spaces and punctuation, but not line breaks.
    pub characters: usize,
    // How many sentences.
    pub sentences: usize,
    // How many paragraphs.
    pub paragraphs: usize,
}

// What the counts can do.
impl Stats {
    // Counts everything in a text.
    pub fn of(text: &str) -> Self {
        // A paragraph is a line with at least one word.
        let paragraphs = text.lines().filter(|line| count_words(line) > 0);
        // Make a new one with:
        Self {
            // the words,
            words: count_words(text),
            // the letters and spaces on every line, added up,
            characters: text.lines().map(|line| line.chars().count()).sum(),
            // the sentences in every paragraph, added up,
            sentences: paragraphs.clone().map(count_sentences).sum(),
            // and the paragraphs.
            paragraphs: paragraphs.count(),
        }
    }

    // Says how many printed pages it would be.
    pub fn pages_label(&self) -> String {
        // Divide the words by a page, and show one digit after the dot.
        format!("{:.1}", self.words as f64 / WORDS_ON_A_PAGE)
    }

    // Says how long it takes to read.
    pub fn reading_label(&self) -> String {
        // Divide the words by how many are read in a minute:
        match self.words / WORDS_READ_A_MINUTE {
            // none is “under 1 min”,
            0 => "under 1 min".into(),
            // less than an hour is in minutes,
            minutes @ 1..=59 => format!("{minutes} min"),
            // and the rest is in hours and minutes.
            minutes => format!("{} h {} min", minutes / 60, minutes % 60),
        }
    }
}

/// Sentences in one paragraph. `“Stop!” he said.` is one.
fn count_sentences(paragraph: &str) -> usize {
    // No sentences yet.
    let mut count = 0;
    // We aren't inside one yet.
    let mut open = false;
    // Go through the words, with a way to look at the next one.
    let mut words = paragraph.split_whitespace().peekable();
    // For each word:
    while let Some(word) = words.next() {
        // A letter or number means a sentence has started.
        open |= word.chars().any(char::is_alphanumeric);
        // Take off quotes, brackets and stars at the end.
        let bare = word.trim_end_matches(['"', '\'', '”', '’', ')', '*', '_']);
        // See if it ends with a full stop or similar, and isn't short for something.
        let stops = bare.ends_with(['.', '!', '?', '…']) && !SHORT_FORMS.contains(&bare);
        // See if the sentence goes on:
        let carries_on = words
            // look at the next word,
            .peek()
            // find its first letter,
            .and_then(|next| next.chars().find(|c| c.is_alphabetic()))
            // and see if that is a small one.
            .is_some_and(char::is_lowercase);
        // If a sentence ends here:
        if open && stops && !carries_on {
            // count it,
            count += 1;
            // and wait for the next.
            open = false;
        }
    }
    // Count one more if the last sentence has no full stop.
    count + usize::from(open)
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // The next function is a test.
    #[test]
    // Checks the counts for a small scene.
    fn counts_a_scene() {
        // Count a scene with speech, a row of stars and a last line.
        let stats = Stats::of("“You told her,” Anna said. She sat.\n\n* * *\n\nNo\n");
        // It has 8 words.
        assert_eq!(stats.words, 8);
        // It has 3 sentences.
        assert_eq!(stats.sentences, 3);
        // It has 2 paragraphs, as the stars aren't one.
        assert_eq!(stats.paragraphs, 2);
        // It has these letters and spaces, line by line.
        assert_eq!(stats.characters, 35 + 5 + 2);
        // An empty text has none of anything.
        assert_eq!(Stats::of(""), Stats::default());
    }

    // The next function is a test.
    #[test]
    // Checks sentences the way they are in stories.
    fn sentences_read_like_fiction() {
        // Try each of these:
        for (text, sentences) in [
            // “he said” belongs to the shout before it,
            ("“Stop!” he said.", 1),
            // but “He ran” is a new sentence,
            ("“Stop!” He ran.", 2),
            // “Mr.” doesn't end one, and nor does a pause,
            ("Mr. Volkov waited… and waited.", 1),
            // but “What?!” does,
            ("What?! No. 3.5 clocks", 3),
            // and it works in Russian.
            ("Тихо. Она ждала.", 2),
        ] {
            // For each one:
            // See that the number is right.
            assert_eq!(count_sentences(text), sentences, "{text}");
        }
    }

    // The next function is a test.
    #[test]
    // Checks how pages and reading time are written.
    fn labels() {
        // A quick way to make counts:
        let of = |words| Stats {
            // with this many words,
            words,
            // Leave everything else as it normally is.
            ..Default::default()
        };
        // 146 words is about half a page,
        assert_eq!(of(146).pages_label(), "0.6");
        // and takes no time to read.
        assert_eq!(of(146).reading_label(), "under 1 min");
        // 800 words takes 3 minutes,
        assert_eq!(of(800).reading_label(), "3 min");
        // and 16,000 takes over an hour.
        assert_eq!(of(16_000).reading_label(), "1 h 4 min");
    }
}
