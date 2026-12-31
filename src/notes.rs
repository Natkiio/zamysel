//! The word goal, tags, idea and notes that belong to a scene, and how they look in a file:
//!
//! ```text
//! ## Goal
//!
//! 800
//!
//! ## Tags
//!
//! needs work, Anna
//!
//! ## The idea
//!
//! Anna confronts Pyotr.
//!
//! ## Note
//!
//! Whose is the twelfth clock?
//! ```

use crate::{goals::parse_goal, tags};

const GOAL: &str = "## Goal";
const TAGS: &str = "## Tags";
const IDEA: &str = "## The idea";
const NOTE: &str = "## Note";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneNotes {
    /// Words to write in this scene.
    pub goal: Option<u32>,
    pub tags: Vec<String>,
    pub idea: String,
    pub notes: Vec<String>,
}

impl SceneNotes {
    /// Reads a file. Text before any heading counts as the idea, so nothing in
    /// a file edited by hand is dropped.
    pub fn parse(text: &str) -> Self {
        let mut found = Self::default();
        let mut idea = Vec::new();
        let mut notes: Vec<Vec<&str>> = Vec::new();
        let text = match text.trim_start().strip_prefix(GOAL).map(split_goal) {
            Some(Some((goal, rest))) => {
                found.goal = Some(goal);
                rest
            }
            _ => text,
        };
        let text = match text.trim_start().strip_prefix(TAGS).and_then(split_tags) {
            Some((tags, rest)) => {
                found.tags = tags;
                rest
            }
            None => text,
        };
        for line in text.lines() {
            match line.trim_end() {
                IDEA => idea.push(""),
                NOTE => notes.push(Vec::new()),
                _ => notes.last_mut().unwrap_or(&mut idea).push(line),
            }
        }
        found.idea = join(&idea);
        found.notes = notes
            .iter()
            .map(|lines| join(lines))
            .filter(|note| !note.is_empty())
            .collect();
        found
    }

    /// The text for the file. Empty notes are left out.
    pub fn to_text(&self) -> String {
        let goal = self.goal.map(|goal| goal.to_string()).unwrap_or_default();
        let goal = std::iter::once((GOAL, &goal));
        let tags = self.tags.join(", ");
        let tags = std::iter::once((TAGS, &tags));
        let idea = std::iter::once((IDEA, &self.idea));
        let notes = self.notes.iter().map(|note| (NOTE, note));
        goal.chain(tags)
            .chain(idea)
            .chain(notes)
            .filter(|(_, text)| !text.trim().is_empty())
            .map(|(heading, text)| format!("{heading}\n\n{}\n", text.trim()))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Splits what follows the goal heading into the goal and the rest of the file.
/// `None` if there's no number there, so that the text is kept as it is.
fn split_goal(text: &str) -> Option<(u32, &str)> {
    let text = text.trim_start();
    let (line, rest) = text.split_once('\n').unwrap_or((text, ""));
    Some((parse_goal(line).ok()??, rest))
}

/// The same for tags, which are on one line. Anything after it is kept.
fn split_tags(text: &str) -> Option<(Vec<String>, &str)> {
    // The heading has to end here, so that “## Tagsomething” isn't one.
    let (end_of_heading, text) = text.split_once('\n')?;
    if !end_of_heading.trim().is_empty() {
        return None;
    }
    let text = text.trim_start();
    let (line, rest) = text.split_once('\n').unwrap_or((text, ""));
    let tags = tags::split(line);
    (!line.starts_with("## ") && !tags.is_empty()).then_some((tags, rest))
}

fn join(lines: &[&str]) -> String {
    lines.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(idea: &str, notes: &[&str]) -> SceneNotes {
        SceneNotes {
            goal: None,
            tags: Vec::new(),
            idea: idea.into(),
            notes: notes.iter().map(|note| note.to_string()).collect(),
        }
    }

    #[test]
    fn what_goes_in_comes_back_out() {
        for example in [
            notes("", &[]),
            notes("Anna is angry.\n\nShe leaves.", &[]),
            notes("", &["Whose clock?"]),
            notes("Идея 🕰️", &["One\n- two\n\n# three", "Four"]),
        ] {
            assert_eq!(SceneNotes::parse(&example.to_text()), example);
        }
    }

    #[test]
    fn a_goal_sits_at_the_top() {
        let mut example = notes("Anna is angry.", &["Whose clock?"]);
        example.goal = Some(800);
        assert!(
            example
                .to_text()
                .starts_with("## Goal\n\n800\n\n## The idea\n")
        );
        assert_eq!(SceneNotes::parse(&example.to_text()), example);
        let only = SceneNotes::parse("## Goal\r\n\r\n1,500\r\n");
        assert_eq!(only.goal, Some(1_500));
        // Words instead of a number are the writer's, so they stay.
        let words = SceneNotes::parse("## Goal\n\nmake them cry\n");
        assert_eq!(words.goal, None);
        assert_eq!(words.idea, "## Goal\n\nmake them cry");
    }

    #[test]
    fn tags_are_one_line() {
        let mut example = notes("Anna is angry.", &["Whose clock?"]);
        example.tags = vec!["needs work".into(), "Анна".into()];
        assert!(
            example
                .to_text()
                .starts_with("## Tags\n\nneeds work, Анна\n\n## The idea\n")
        );
        assert_eq!(SceneNotes::parse(&example.to_text()), example);
        example.goal = Some(800);
        assert_eq!(SceneNotes::parse(&example.to_text()), example);
        let windows = SceneNotes::parse("## Tags\r\n\r\na, b\r\n");
        assert_eq!(windows.tags, ["a", "b"]);
    }

    #[test]
    fn text_that_only_looks_like_tags_is_kept() {
        for text in ["## Tags", "## Tagsy\nmine", "## Tags\n\n## Other\nx"] {
            let found = SceneNotes::parse(text);
            assert!(found.tags.is_empty());
            assert_eq!(found.idea, text);
        }
        // An empty heading before the idea goes, and nothing else does.
        let found = SceneNotes::parse("## Tags\n\na\nloose\n\n## The idea\n\nidea");
        assert_eq!(found.tags, ["a"]);
        assert_eq!(found.idea, "loose\n\n\n\nidea");
    }

    #[test]
    fn empty_notes_leave_no_trace() {
        assert_eq!(notes(" ", &["", "\n"]).to_text(), "");
    }

    #[test]
    fn files_edited_by_hand_keep_every_line() {
        let found = SceneNotes::parse("loose\r\n## The idea\r\nidea\n## Note\nn\n## Other\nx");
        assert_eq!(found.idea, "loose\n\nidea");
        assert_eq!(found.notes, ["n\n## Other\nx"]);
    }
}
