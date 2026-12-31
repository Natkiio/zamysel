//! What the home page knows about a project.

// Borrow Rust's way of keeping a place on the disk.
use std::path::PathBuf;

/// The home page shows this many projects in total, counting the main card.
pub const RECENT_LIMIT: usize = 5;

// Let a project be copied, printed and started empty.
#[derive(Clone, Debug, Default)]
// What the home page knows about a project.
pub struct Project {
    // The folder it is in.
    pub folder: PathBuf,
    // Its title.
    pub title: String,
    // The chapter that was open last.
    pub chapter: String,
    // The scene that was open last.
    pub scene: String,
    // The last sentence written there.
    pub last_line: String,
    // How many words it has.
    pub words: u32,
    /// `None` when the writer hasn't set a goal.
    pub goal: Option<u32>,
    // How many days ago it was opened.
    pub days_since_opened: u32,
    /// Where it is kept, like `Documents / Novels`. Empty for `~/Zamysel`.
    pub place: String,
    /// Its folder was moved, or is on a drive that isn't plugged in.
    pub missing: bool,
}

// What a project can tell about itself.
impl Project {
    /// The word count as shown on the card: `8,035 / 10,000 words`.
    pub fn words_label(&self) -> String {
        // It depends on whether there is a goal:
        match self.goal {
            // With one, write
            Some(goal) => format!(
                // “words / goal words”, from
                "{} / {} {}",
                // the words so far,
                with_commas(self.words),
                // the goal,
                with_commas(goal),
                // and “word” or “words”.
                plural(goal, "word")
            ),
            // Without one, just write how many words.
            None => format!("{} {}", with_commas(self.words), plural(self.words, "word")),
        }
    }

    /// When the project was last opened, in rough human terms: `2 weeks ago`.
    pub fn opened_label(&self) -> String {
        // Turn the days into a number and a unit:
        let (count, unit) = match self.days_since_opened {
            // none is “Today”,
            0 => return "Today".into(),
            // one is “Yesterday”,
            1 => return "Yesterday".into(),
            // less than a week is in days,
            days @ 2..=6 => (days, "day"),
            // less than a month is in weeks,
            days @ 7..=29 => (days / 7, "week"),
            // less than a year is in months,
            days @ 30..=364 => (days / 30, "month"),
            // and the rest is in years.
            days => (days / 365, "year"),
        };
        // Write it, like “3 days ago”.
        format!("{count} {} ago", plural(count, unit))
    }
}

// Adds an s when there isn't exactly one.
fn plural(count: u32, word: &str) -> String {
    // If there is one,
    if count == 1 {
        // leave the word alone.
        word.into()
    } else {
        // Otherwise add an s.
        format!("{word}s")
    }
}

/// Puts a comma between every three digits: `10000` becomes `10,000`.
pub fn with_commas(number: u32) -> String {
    // Write the number down.
    let digits = number.to_string();
    // Start with an empty text.
    let mut out = String::new();
    // For each digit, numbered:
    for (i, digit) in digits.chars().enumerate() {
        // If a group of three starts here,
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            // put a comma first.
            out.push(',');
        }
        // Add the digit.
        out.push(digit);
    }
    // Hand back the result.
    out
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // A quick way to make a project for a test.
    fn project(words: u32, goal: Option<u32>, days_since_opened: u32) -> Project {
        // Make one with:
        Project {
            // these words,
            words,
            // this goal,
            goal,
            // this many days,
            days_since_opened,
            // Leave everything else as it normally is.
            ..Default::default()
        }
    }

    // The next function is a test.
    #[test]
    // Checks how word counts are written.
    fn word_counts_read_naturally() {
        // Check that these two are the same:
        assert_eq!(
            // With a goal,
            project(8_035, Some(10_000), 0).words_label(),
            // both numbers are shown.
            "8,035 / 10,000 words"
        );
        // A goal of one is “word”.
        assert_eq!(project(0, Some(1), 0).words_label(), "0 / 1 word");
        // No words is “words”.
        assert_eq!(project(0, None, 0).words_label(), "0 words");
        // One is “word”.
        assert_eq!(project(1, None, 0).words_label(), "1 word");
        // Under a thousand has no comma.
        assert_eq!(project(999, None, 0).words_label(), "999 words");
        // A million has two.
        assert_eq!(project(1_234_567, None, 0).words_label(), "1,234,567 words");
    }

    // The next function is a test.
    #[test]
    // Checks how the last time is written.
    fn last_opened_reads_naturally() {
        // Try each of these:
        for (days, expected) in [
            // the same day,
            (0, "Today"),
            // one day,
            (1, "Yesterday"),
            // a few days,
            (3, "3 days ago"),
            // exactly a week,
            (7, "1 week ago"),
            // almost a month,
            (29, "4 weeks ago"),
            // exactly a month,
            (30, "1 month ago"),
            // two months,
            (60, "2 months ago"),
            // almost a year,
            (364, "12 months ago"),
            // exactly a year,
            (365, "1 year ago"),
            // and more than two.
            (800, "2 years ago"),
        ] {
            // For each one:
            // See that the words are right.
            assert_eq!(project(0, None, days).opened_label(), expected);
        }
    }
}
