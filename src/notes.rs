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

// Borrow the rules for reading goals and tags.
use crate::{goals::parse_goal, tags};

// The heading above the goal.
const GOAL: &str = "## Goal";
// The heading above the tags.
const TAGS: &str = "## Tags";
// The heading above the idea.
const IDEA: &str = "## The idea";
// The heading above each note.
const NOTE: &str = "## Note";

// Let notes be copied, printed, started empty and compared.
#[derive(Clone, Debug, Default, PartialEq)]
// Everything we keep about a scene besides its story.
pub struct SceneNotes {
    /// Words to write in this scene.
    pub goal: Option<u32>,
    // The scene's tags.
    pub tags: Vec<String>,
    // What the scene is about.
    pub idea: String,
    // The notes, in order.
    pub notes: Vec<String>,
}

// What these notes can do.
impl SceneNotes {
    /// Reads a file. Text before any heading counts as the idea, so nothing in
    /// a file edited by hand is dropped.
    pub fn parse(text: &str) -> Self {
        // Start with nothing.
        let mut found = Self::default();
        // The lines of the idea, as we find them.
        let mut idea = Vec::new();
        // The lines of each note, as we find them.
        let mut notes: Vec<Vec<&str>> = Vec::new();
        // See if the file starts with a goal:
        let text = match text.trim_start().strip_prefix(GOAL).map(split_goal) {
            // If it does,
            Some(Some((goal, rest))) => {
                // keep the goal,
                found.goal = Some(goal);
                // and go on with the rest.
                rest
            }
            // If not, go on with everything.
            _ => text,
        };
        // See if tags come next:
        let text = match text.trim_start().strip_prefix(TAGS).and_then(split_tags) {
            // If they do,
            Some((tags, rest)) => {
                // keep the tags,
                found.tags = tags;
                // and go on with the rest.
                rest
            }
            // If not, go on with everything.
            None => text,
        };
        // Read the rest line by line:
        for line in text.lines() {
            // Ignore spaces at the end when looking for headings.
            match line.trim_end() {
                // The idea's heading becomes a gap, so that text around it stays apart.
                IDEA => idea.push(""),
                // A note's heading starts a new note.
                NOTE => notes.push(Vec::new()),
                // Anything else belongs to the last note, or to the idea before there is one.
                _ => notes.last_mut().unwrap_or(&mut idea).push(line),
            }
        }
        // Turn the idea's lines into one text.
        found.idea = join(&idea);
        // Turn the notes' lines into texts:
        found.notes = notes
            // Go through them one at a time.
            .iter()
            // join the lines of each one,
            .map(|lines| join(lines))
            // and leave out empty notes.
            .filter(|note| !note.is_empty())
            // Gather the results into a list.
            .collect();
        // Hand back what we found.
        found
    }

    /// The text for the file. Empty notes are left out.
    pub fn to_text(&self) -> String {
        // Write the goal as text, or nothing if there isn't one.
        let goal = self.goal.map(|goal| goal.to_string()).unwrap_or_default();
        // Put it with its heading.
        let goal = std::iter::once((GOAL, &goal));
        // Write the tags on one line, with commas.
        let tags = self.tags.join(", ");
        // Put them with their heading.
        let tags = std::iter::once((TAGS, &tags));
        // Put the idea with its heading.
        let idea = std::iter::once((IDEA, &self.idea));
        // Put each note with a heading.
        let notes = self.notes.iter().map(|note| (NOTE, note));
        // Take the goal, then the tags,
        goal.chain(tags)
            // then the idea,
            .chain(idea)
            // then the notes.
            .chain(notes)
            // Leave out the ones with nothing in them.
            .filter(|(_, text)| !text.trim().is_empty())
            // Write each heading, an empty line, then its text.
            .map(|(heading, text)| format!("{heading}\n\n{}\n", text.trim()))
            // Gather them into a list.
            .collect::<Vec<_>>()
            // Join them with an empty line between.
            .join("\n")
    }
}

/// Splits what follows the goal heading into the goal and the rest of the file.
/// `None` if there's no number there, so that the text is kept as it is.
fn split_goal(text: &str) -> Option<(u32, &str)> {
    // Skip empty lines before the goal.
    let text = text.trim_start();
    // Take the first line, and keep the rest.
    let (line, rest) = text.split_once('\n').unwrap_or((text, ""));
    // Read the goal. If it isn't a number, this isn't a goal.
    Some((parse_goal(line).ok()??, rest))
}

/// The same for tags, which are on one line. Anything after it is kept.
fn split_tags(text: &str) -> Option<(Vec<String>, &str)> {
    // The heading has to end here, so that “## Tagsomething” isn't one.
    let (end_of_heading, text) = text.split_once('\n')?;
    // If there is more on the heading's line,
    if !end_of_heading.trim().is_empty() {
        // it isn't our heading.
        return None;
    }
    // Skip empty lines before the tags.
    let text = text.trim_start();
    // Take the first line, and keep the rest.
    let (line, rest) = text.split_once('\n').unwrap_or((text, ""));
    // Read the tags on it.
    let tags = tags::split(line);
    // Give them back, unless there are none or the line is another heading.
    (!line.starts_with("## ") && !tags.is_empty()).then_some((tags, rest))
}

// Turns lines into one text.
fn join(lines: &[&str]) -> String {
    // Join them, and drop empty space at both ends.
    lines.join("\n").trim().to_string()
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // A quick way to make notes for a test.
    fn notes(idea: &str, notes: &[&str]) -> SceneNotes {
        // Make some with:
        SceneNotes {
            // no goal,
            goal: None,
            // no tags,
            tags: Vec::new(),
            // this idea,
            idea: idea.into(),
            // and these notes.
            notes: notes.iter().map(|note| note.to_string()).collect(),
        }
    }

    // The next function is a test.
    #[test]
    // Checks that notes are the same after saving and opening.
    fn what_goes_in_comes_back_out() {
        // Try each of these:
        for example in [
            // nothing at all,
            notes("", &[]),
            // only an idea,
            notes("Anna is angry.\n\nShe leaves.", &[]),
            // only a note,
            notes("", &["Whose clock?"]),
            // and both, with other alphabets, pictures and lists.
            notes("Идея 🕰️", &["One\n- two\n\n# three", "Four"]),
        ] {
            // For each one:
            // Turn it into a file's text and back. It should be the same.
            assert_eq!(SceneNotes::parse(&example.to_text()), example);
        }
    }

    // The next function is a test.
    #[test]
    // Checks where the goal is written.
    fn a_goal_sits_at_the_top() {
        // Start with an idea and a note.
        let mut example = notes("Anna is angry.", &["Whose clock?"]);
        // Give the scene a goal.
        example.goal = Some(800);
        // Check that this is true:
        assert!(
            // Take the example,
            example
                // turn it into a file's text,
                .to_text()
                // and see that the goal comes first.
                .starts_with("## Goal\n\n800\n\n## The idea\n")
        );
        // It should be the same after saving and opening.
        assert_eq!(SceneNotes::parse(&example.to_text()), example);
        // Read a file made on Windows, with only a goal in it.
        let only = SceneNotes::parse("## Goal\r\n\r\n1,500\r\n");
        // The goal is still found.
        assert_eq!(only.goal, Some(1_500));
        // Words instead of a number are the writer's, so they stay.
        let words = SceneNotes::parse("## Goal\n\nmake them cry\n");
        // Words under the heading aren't a goal,
        assert_eq!(words.goal, None);
        // so they are kept as part of the idea.
        assert_eq!(words.idea, "## Goal\n\nmake them cry");
    }

    // The next function is a test.
    #[test]
    // Checks how tags are written.
    fn tags_are_one_line() {
        // Start with an idea and a note.
        let mut example = notes("Anna is angry.", &["Whose clock?"]);
        // Give the scene two tags.
        example.tags = vec!["needs work".into(), "Анна".into()];
        // Check that this is true:
        assert!(
            // Take the example,
            example
                // turn it into a file's text,
                .to_text()
                // and see that the tags are on one line at the top.
                .starts_with("## Tags\n\nneeds work, Анна\n\n## The idea\n")
        );
        // It should be the same after saving and opening.
        assert_eq!(SceneNotes::parse(&example.to_text()), example);
        // Add a goal too.
        example.goal = Some(800);
        // It should still be the same.
        assert_eq!(SceneNotes::parse(&example.to_text()), example);
        // Read a file made on Windows.
        let windows = SceneNotes::parse("## Tags\r\n\r\na, b\r\n");
        // Its tags are found.
        assert_eq!(windows.tags, ["a", "b"]);
    }

    // The next function is a test.
    #[test]
    // Checks that we never swallow the writer's own words.
    fn text_that_only_looks_like_tags_is_kept() {
        // Try some that are nearly tags:
        for text in ["## Tags", "## Tagsy\nmine", "## Tags\n\n## Other\nx"] {
            // Read each one.
            let found = SceneNotes::parse(text);
            // No tags should be found,
            assert!(found.tags.is_empty());
            // and every word should still be there.
            assert_eq!(found.idea, text);
        }
        // An empty heading before the idea goes, and nothing else does.
        let found = SceneNotes::parse("## Tags\n\na\nloose\n\n## The idea\n\nidea");
        // The tag is found,
        assert_eq!(found.tags, ["a"]);
        // and the loose line is kept with the idea.
        assert_eq!(found.idea, "loose\n\n\n\nidea");
    }

    // The next function is a test.
    #[test]
    // Checks that empty notes aren't written down.
    fn empty_notes_leave_no_trace() {
        // With nothing in them, the text is empty.
        assert_eq!(notes(" ", &["", "\n"]).to_text(), "");
    }

    // The next function is a test.
    #[test]
    // Checks that lines typed in another app are kept.
    fn files_edited_by_hand_keep_every_line() {
        // Read a file with extra lines and an extra heading.
        let found = SceneNotes::parse("loose\r\n## The idea\r\nidea\n## Note\nn\n## Other\nx");
        // The loose line is kept with the idea.
        assert_eq!(found.idea, "loose\n\nidea");
        // The other heading is kept with the note.
        assert_eq!(found.notes, ["n\n## Other\nx"]);
    }
}
