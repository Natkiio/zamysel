//! The idea and notes that belong to a scene, and how they look in a file:
//!
//! ```text
//! ## The idea
//!
//! Anna confronts Pyotr.
//!
//! ## Note
//!
//! Whose is the twelfth clock?
//! ```

const IDEA: &str = "## The idea";
const NOTE: &str = "## Note";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneNotes {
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
        let idea = std::iter::once((IDEA, &self.idea));
        let notes = self.notes.iter().map(|note| (NOTE, note));
        idea.chain(notes)
            .filter(|(_, text)| !text.trim().is_empty())
            .map(|(heading, text)| format!("{heading}\n\n{}\n", text.trim()))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn join(lines: &[&str]) -> String {
    lines.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(idea: &str, notes: &[&str]) -> SceneNotes {
        SceneNotes {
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
