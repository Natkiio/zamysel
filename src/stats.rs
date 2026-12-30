//! What the Stats section says about a scene.

use crate::text::count_words;

/// Roughly a printed page, and roughly what people read in a minute.
const WORDS_ON_A_PAGE: f64 = 250.;
const WORDS_READ_A_MINUTE: usize = 250;

/// Short forms whose full stop doesn't end a sentence.
const SHORT_FORMS: [&str; 6] = ["Mr.", "Mrs.", "Ms.", "Dr.", "St.", "Prof."];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub words: usize,
    /// Letters, spaces and punctuation, but not line breaks.
    pub characters: usize,
    pub sentences: usize,
    pub paragraphs: usize,
}

impl Stats {
    pub fn of(text: &str) -> Self {
        let paragraphs = text.lines().filter(|line| count_words(line) > 0);
        Self {
            words: count_words(text),
            characters: text.lines().map(|line| line.chars().count()).sum(),
            sentences: paragraphs.clone().map(count_sentences).sum(),
            paragraphs: paragraphs.count(),
        }
    }

    pub fn pages_label(&self) -> String {
        format!("{:.1}", self.words as f64 / WORDS_ON_A_PAGE)
    }

    pub fn reading_label(&self) -> String {
        match self.words / WORDS_READ_A_MINUTE {
            0 => "under 1 min".into(),
            minutes @ 1..=59 => format!("{minutes} min"),
            minutes => format!("{} h {} min", minutes / 60, minutes % 60),
        }
    }
}

/// Sentences in one paragraph. `“Stop!” he said.` is one.
fn count_sentences(paragraph: &str) -> usize {
    let mut count = 0;
    let mut open = false;
    let mut words = paragraph.split_whitespace().peekable();
    while let Some(word) = words.next() {
        open |= word.chars().any(char::is_alphanumeric);
        let bare = word.trim_end_matches(['"', '\'', '”', '’', ')', '*', '_']);
        let stops = bare.ends_with(['.', '!', '?', '…']) && !SHORT_FORMS.contains(&bare);
        let carries_on = words
            .peek()
            .and_then(|next| next.chars().find(|c| c.is_alphabetic()))
            .is_some_and(char::is_lowercase);
        if open && stops && !carries_on {
            count += 1;
            open = false;
        }
    }
    count + usize::from(open)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_a_scene() {
        let stats = Stats::of("“You told her,” Anna said. She sat.\n\n* * *\n\nNo\n");
        assert_eq!(stats.words, 8);
        assert_eq!(stats.sentences, 3);
        assert_eq!(stats.paragraphs, 2);
        assert_eq!(stats.characters, 35 + 5 + 2);
        assert_eq!(Stats::of(""), Stats::default());
    }

    #[test]
    fn sentences_read_like_fiction() {
        for (text, sentences) in [
            ("“Stop!” he said.", 1),
            ("“Stop!” He ran.", 2),
            ("Mr. Volkov waited… and waited.", 1),
            ("What?! No. 3.5 clocks", 3),
            ("Тихо. Она ждала.", 2),
        ] {
            assert_eq!(count_sentences(text), sentences, "{text}");
        }
    }

    #[test]
    fn labels() {
        let of = |words| Stats {
            words,
            ..Default::default()
        };
        assert_eq!(of(146).pages_label(), "0.6");
        assert_eq!(of(146).reading_label(), "under 1 min");
        assert_eq!(of(800).reading_label(), "3 min");
        assert_eq!(of(16_000).reading_label(), "1 h 4 min");
    }
}
