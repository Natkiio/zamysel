//! Works out what the Book notes page shows: every scene's notes, in the order
//! of the story, or only the ones that the writer is looking for.

// Borrow the way of comparing words, a scene, and the rules for tags.
use crate::{find::even, store::Scene, tags};

/// A chapter's name, and its scenes.
pub type Chapter = (String, Vec<Scene>);

// Let rows be copied, printed when a test fails, and compared.
#[derive(Clone, Debug, PartialEq)]
/// One row on the page.
pub enum Row {
    /// The name of a chapter.
    Chapter(String),
    /// A scene that has notes.
    Scene {
        // What it is called.
        name: String,
        // Its tags.
        tags: Vec<String>,
    },
    /// One note, under its scene.
    Note(Note),
}

// Let notes be copied, printed when a test fails, and compared.
#[derive(Clone, Debug, PartialEq)]
/// A note, and where it came from.
pub struct Note {
    /// The scene's place in the project, like “Chapter 1/Scene 1.md”.
    pub scene: String,
    /// Which of the scene's notes it is, counting from 0.
    pub index: usize,
    // What it says.
    pub text: String,
    /// It is the last one shown for its scene.
    pub last: bool,
}

/// Lists the notes with these words in them, from the scenes with this tag.
/// No words or no tag means all of them.
pub fn rows(chapters: &[Chapter], words: &str, tag: Option<&str>) -> Vec<Row> {
    // Write the words in the way that we compare them.
    let words = even(words.trim(), false);
    // Start with an empty page.
    let mut rows = Vec::new();
    // For each chapter:
    for (chapter, scenes) in chapters {
        // Its name comes first, but only if there is something under it.
        let mut heading = Some(Row::Chapter(chapter.clone()));
        // For each of its scenes:
        for scene in scenes {
            // If it doesn't have the tag, go on to the next one.
            if tag.is_some_and(|tag| !tags::has(&scene.tags, tag)) {
                // This is how to do that.
                continue;
            }
            // Number its notes,
            let notes = scene.notes.iter().enumerate();
            // and keep the ones with the words in them.
            let notes = notes.filter(|(_, note)| even(note, false).contains(&words));
            // Turn them into rows:
            let mut notes: Vec<_> = notes
                // for each one:
                .map(|(index, text)| Note {
                    // note its scene,
                    scene: scene.path.clone(),
                    // its number,
                    index,
                    // and what it says.
                    text: text.clone(),
                    // We don't know yet if it is the last one.
                    last: false,
                })
                // Gather them into a list.
                .collect();
            // Take the last one. If there are none, go on to the next scene.
            let Some(last) = notes.last_mut() else {
                // This is how to do that.
                continue;
            };
            // Mark it.
            last.last = true;
            // Add the chapter's name, if it isn't there yet.
            rows.extend(heading.take());
            // Add the scene,
            rows.push(Row::Scene {
                // with its name
                name: scene.name().into(),
                // and its tags.
                tags: scene.tags.clone(),
            });
            // Add its notes.
            rows.extend(notes.into_iter().map(Row::Note));
        }
    }
    // Hand back the page.
    rows
}

/// Counts the notes in some rows.
pub fn count(rows: &[Row]) -> usize {
    // Leave out the names of chapters and scenes.
    let notes = rows.iter().filter(|row| matches!(row, Row::Note(_)));
    // Count what is left.
    notes.count()
}

/// Every tag of a scene with notes, with how many notes it would show.
pub fn all_tags(chapters: &[Chapter]) -> Vec<(String, usize)> {
    // Take every scene.
    let scenes = chapters.iter().flat_map(|(_, scenes)| scenes);
    // Count a scene's tags once for each of its notes.
    tags::count(scenes.flat_map(|scene| scene.notes.iter().map(|_| &scene.tags[..])))
}

// Only build this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Use everything from the code above.
    use super::*;

    // Makes a scene.
    fn scene(path: &str, tags: &[&str], notes: &[&str]) -> Scene {
        // A quick way to make a list of texts.
        let list = |texts: &[&str]| texts.iter().map(|text| text.to_string()).collect();
        // Put it together:
        Scene {
            // where it is,
            path: path.into(),
            // no words,
            words: 0,
            // its tags,
            tags: list(tags),
            // and its notes.
            notes: list(notes),
        }
    }

    // Makes a small project.
    fn project() -> Vec<Chapter> {
        // This is the last scene.
        let last = scene("Two/C.md", &["anna", "draft"], &["Eleven clocks."]);
        // There are two chapters.
        vec![
            // The first one
            (
                // has a name,
                "One".into(),
                // and these scenes.
                vec![
                    // This one has two notes,
                    scene("One/A.md", &["Anna"], &["The café is closed.", "Clocks?"]),
                    // and this one has none.
                    scene("One/B.md", &["draft"], &[]),
                ],
            ),
            // The second one has a scene with one note.
            ("Two".into(), vec![last]),
        ]
    }

    // Writes rows in a short way, to compare them.
    fn short(rows: &[Row]) -> String {
        // Go through them:
        let rows = rows.iter().map(|row| match row {
            // a chapter starts with #,
            Row::Chapter(name) => format!("# {name}"),
            // a scene has its tags after it,
            Row::Scene { name, tags } => format!("{name}: {}", tags.join(", ")),
            // a note has its scene and its number,
            Row::Note(note) if !note.last => format!("{} {}", note.scene, note.index),
            // and the last one has a full stop too.
            Row::Note(note) => format!("{} {}.", note.scene, note.index),
        });
        // Put them on one line.
        rows.collect::<Vec<_>>().join(" | ")
    }

    // The second chapter, which is in many of the answers.
    const TWO: &str = "# Two | C: anna, draft | Two/C.md 0.";

    // The next function is a test.
    #[test]
    // Checks that every note is there, in order.
    fn notes_are_in_the_order_of_the_story() {
        // List everything.
        let rows = rows(&project(), "", None);
        // This is the first chapter. The scene without notes is left out.
        let one = "# One | A: Anna | One/A.md 0 | One/A.md 1.";
        // Both chapters are there.
        assert_eq!(short(&rows), format!("{one} | {TWO}"));
        // There are three notes.
        assert_eq!(count(&rows), 3);
        // An empty project has nothing to list.
        assert!(super::rows(&[], "", None).is_empty());
    }

    // The next function is a test.
    #[test]
    // Checks that searching keeps only the right notes.
    fn searching_finds_words_in_notes() {
        // A quick way to search.
        let search = |words, tag| short(&rows(&project(), words, tag));
        // The first chapter has one note about clocks, which keeps its number.
        let one = "# One | A: Anna | One/A.md 1.";
        // Capitals, and spaces around the words, don't matter.
        assert_eq!(search(" CLOCKS", None), format!("{one} | {TWO}"));
        // É can be typed in two ways, and this is the other one.
        let cafe = search("CAFE\u{301}", None);
        // It is found all the same.
        assert_eq!(cafe, "# One | A: Anna | One/A.md 0.");
        // A chapter with nothing to show is left out.
        assert_eq!(search("eleven", None), TWO);
        // A tag keeps only its scenes,
        assert_eq!(search("", Some("Draft")), TWO);
        // and works together with the words.
        assert!(search("café", Some("draft")).is_empty());
        // Nothing has these words.
        assert!(search("zebra", None).is_empty());
    }

    // The next function is a test.
    #[test]
    // Checks that the numbers beside the tags are right.
    fn tags_count_their_notes() {
        // Count them. The scene without notes adds nothing.
        let tags = all_tags(&project());
        // Anna is on both scenes with notes, however it is written.
        assert_eq!(tags, [("Anna".into(), 3), ("draft".into(), 1)]);
    }
}
