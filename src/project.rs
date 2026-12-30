//! What the home page knows about a project.

use std::path::PathBuf;

/// The home page shows this many projects in total, counting the main card.
pub const RECENT_LIMIT: usize = 5;

#[derive(Clone, Debug, Default)]
pub struct Project {
    pub folder: PathBuf,
    pub title: String,
    pub chapter: String,
    pub scene: String,
    pub last_line: String,
    pub words: u32,
    /// `None` when the writer hasn't set a goal.
    pub goal: Option<u32>,
    pub days_since_opened: u32,
}

impl Project {
    /// The word count as shown on the card: `8,035 / 10,000 words`.
    pub fn words_label(&self) -> String {
        match self.goal {
            Some(goal) => format!(
                "{} / {} {}",
                with_commas(self.words),
                with_commas(goal),
                plural(goal, "word")
            ),
            None => format!("{} {}", with_commas(self.words), plural(self.words, "word")),
        }
    }

    /// When the project was last opened, in rough human terms: `2 weeks ago`.
    pub fn opened_label(&self) -> String {
        let (count, unit) = match self.days_since_opened {
            0 => return "Today".into(),
            1 => return "Yesterday".into(),
            days @ 2..=6 => (days, "day"),
            days @ 7..=29 => (days / 7, "week"),
            days @ 30..=364 => (days / 30, "month"),
            days => (days / 365, "year"),
        };
        format!("{count} {} ago", plural(count, unit))
    }
}

fn plural(count: u32, word: &str) -> String {
    if count == 1 {
        word.into()
    } else {
        format!("{word}s")
    }
}

/// Puts a comma between every three digits: `10000` becomes `10,000`.
pub fn with_commas(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(words: u32, goal: Option<u32>, days_since_opened: u32) -> Project {
        Project {
            words,
            goal,
            days_since_opened,
            ..Default::default()
        }
    }

    #[test]
    fn word_counts_read_naturally() {
        assert_eq!(
            project(8_035, Some(10_000), 0).words_label(),
            "8,035 / 10,000 words"
        );
        assert_eq!(project(0, Some(1), 0).words_label(), "0 / 1 word");
        assert_eq!(project(0, None, 0).words_label(), "0 words");
        assert_eq!(project(1, None, 0).words_label(), "1 word");
        assert_eq!(project(999, None, 0).words_label(), "999 words");
        assert_eq!(project(1_234_567, None, 0).words_label(), "1,234,567 words");
    }

    #[test]
    fn last_opened_reads_naturally() {
        for (days, expected) in [
            (0, "Today"),
            (1, "Yesterday"),
            (3, "3 days ago"),
            (7, "1 week ago"),
            (29, "4 weeks ago"),
            (30, "1 month ago"),
            (60, "2 months ago"),
            (364, "12 months ago"),
            (365, "1 year ago"),
            (800, "2 years ago"),
        ] {
            assert_eq!(project(0, None, days).opened_label(), expected);
        }
    }
}
