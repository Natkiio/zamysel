//! Finds words in a scene. It only looks: the text is never changed here.

// Borrow these from Rust itself: a stretch between two places, and sharing.
use std::{ops::Range, rc::Rc};

// Borrow two tools for letters made of several parts:
use unicode_normalization::{UnicodeNormalization, is_nfc};
// one writes é in one way only, and the other splits text into whole letters.
use unicode_segmentation::UnicodeSegmentation;

// Borrow our own lines and places.
use crate::{
    // the lines of a scene,
    markdown::{Body, Line},
    // and places in it.
    story::Spot,
};

/// Finds words, and remembers where they were, so that after a change it only
/// has to look at the lines that are different.
pub struct Finder {
    // The words, made easy to compare.
    words: String,
    // Whether capitals matter.
    match_case: bool,
    // The lines it has looked at.
    seen: Vec<Rc<Body>>,
    // Every place with the words, from the top down.
    found: Vec<Range<Spot>>,
}

// What it can do.
impl Finder {
    /// Gets ready to find these words. Capitals only matter with `match_case`.
    pub fn new(words: &str, match_case: bool) -> Self {
        // Put it together:
        Self {
            // the words,
            words: even(words, match_case),
            // whether capitals matter,
            match_case,
            // and no lines,
            seen: Vec::new(),
            // so no places yet.
            found: Vec::new(),
        }
    }

    /// Every place with the words.
    pub fn found(&self) -> &[Range<Spot>] {
        // Lend the list.
        &self.found
    }

    /// Looks at the scene as it is now.
    pub fn look(&mut self, lines: &[Line]) {
        // If there is nothing to look for, nothing is ever found.
        if self.words.is_empty() {
            // Stop here.
            return;
        }
        // Tells whether a line is one it has looked at before.
        let same = |(old, new): &(&Rc<Body>, &Line)| Rc::ptr_eq(old, &new.body);
        // Count the lines at the start that are the same.
        let front = self.seen.iter().zip(lines).take_while(same).count();
        // Take the others, from the end,
        let rest = self.seen[front..].iter().rev();
        // next to the ones that are there now,
        let rest = rest.zip(lines[front..].iter().rev());
        // and count the ones that are the same there.
        let back = rest.take_while(same).count();
        // The lines between those are different. This is where they ended before,
        let old_end = self.seen.len() - back;
        // and this is where they end now.
        let new_end = lines.len() - back;
        // Find the places in the old ones: the first,
        let first = self.found.partition_point(|part| part.start.line < front);
        // and the one after the last.
        let last = self.found.partition_point(|part| part.start.line < old_end);
        // The places further down are on other lines now:
        for part in &mut self.found[last..] {
            // where they start,
            part.start.line = part.start.line - old_end + new_end;
            // and where they end.
            part.end.line = part.start.line;
        }
        // Start with no new places.
        let mut new = Vec::new();
        // Go through the different lines:
        for (line, content) in lines.iter().enumerate().take(new_end).skip(front) {
            // Look in the words that are shown.
            for part in find_in(&content.body.shown, &self.words, self.match_case) {
                // Remember where it starts and ends in the scene.
                new.push(
                    // It starts
                    Spot {
                        // on this line,
                        line,
                        // here,
                        at: part.start,
                        // and ends on the same line.
                    }..Spot { line, at: part.end },
                );
            }
        }
        // Put the new places where the old ones were,
        self.found.splice(first..last, new);
        // and remember the lines.
        let bodies = lines[front..new_end].iter().map(|line| line.body.clone());
        // They replace the old ones.
        self.seen.splice(front..old_end, bodies);
    }
}

// Writes text in one way only, so that the same words always look the same.
pub(crate) fn even(text: &str, match_case: bool) -> String {
    // The Mac can write é as one letter, or as an e with an accent after it.
    let text: String = match is_nfc(text) {
        // It is all in the first way already,
        true => text.into(),
        // or it has to be changed.
        false => text.nfc().collect(),
    };
    // Look at whether capitals matter:
    match match_case {
        // if they do, keep them,
        true => text,
        // and if not, make every letter small.
        false => text.chars().flat_map(char::to_lowercase).collect(),
    }
}

// Finds the words in one line. The words are already made even.
fn find_in(text: &str, words: &str, match_case: bool) -> Vec<Range<usize>> {
    // Most lines don't have the words at all, so check that first.
    if !even(text, match_case).contains(words) {
        // Find nothing.
        return Vec::new();
    }
    // Make the line even letter by letter this time,
    let mut all = String::new();
    // and remember where each letter starts, in the even line and the real one.
    let mut edges = Vec::new();
    // Go through the letters:
    for (at, letter) in text.grapheme_indices(true) {
        // note where it starts,
        edges.push((all.len(), at));
        // and add it.
        all += &even(letter, match_case);
    }
    // The end of the line counts too.
    edges.push((all.len(), text.len()));
    // Finds the real place for a place in the even line, if a letter starts there.
    let real = |at: usize| {
        // Look it up in the list.
        let edge = edges.binary_search_by_key(&at, |edge| edge.0);
        // Hand back the real place.
        edge.ok().map(|n| edges[n].1)
    };
    // Start with an empty list,
    let mut found = Vec::new();
    // at the start of the line.
    let mut from = 0;
    // While the words are somewhere further on:
    while let Some(n) = all[from..].find(words) {
        // See where they start and end.
        let (start, end) = (from + n, from + n + words.len());
        // Only whole letters count, so “e” isn't found inside é, nor 👩 in a family:
        if let (Some(a), Some(b)) = (real(start), real(end)) {
            // remember the place,
            found.push(a..b);
            // and go on after it.
            from = end;
        } else {
            // If it wasn't whole, go on one letter further.
            from = start + all[start..].chars().next().map_or(1, char::len_utf8);
        }
    }
    // Hand back the list.
    found
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
pub mod tests {
    // Let the tests use everything in this file,
    use super::*;
    // the way of reading Markdown, and the story.
    use crate::{
        // reading Markdown,
        markdown::read,
        // and the story.
        story::{Step, Story},
    };

    /// Finds every place with these words.
    pub fn find(lines: &[Line], words: &str, match_case: bool) -> Vec<Range<Spot>> {
        // Get ready,
        let mut finder = Finder::new(words, match_case);
        // look,
        finder.look(lines);
        // and hand back the places.
        finder.found
    }

    // Finds words in a text, and hands back what was found as it is written there.
    fn finds(text: &str, words: &str, match_case: bool, symbols: bool) -> Vec<String> {
        // Read the text.
        let lines = read(text, symbols);
        // Find the words in it.
        let found = find(&lines, words, match_case);
        // Take the words at each place.
        let words = found.iter().map(|part| {
            // Look in its line.
            lines[part.start.line].body.shown[part.start.at..part.end.at].to_string()
        });
        // Hand them back.
        words.collect()
    }

    // The next function is a test.
    #[test]
    // Checks capitals.
    fn capitals_only_matter_if_asked() {
        // A line with the same words written three ways.
        let text = "Told her. told HER.\n\nShe told her.";
        // All three are found,
        assert_eq!(finds(text, "told her", false, false).len(), 3);
        // however the search is written,
        assert_eq!(finds(text, "TOLD her", false, false).len(), 3);
        // but only one is exactly the same.
        assert_eq!(finds(text, "told her", true, false), ["told her"]);
        // It works for other alphabets.
        assert_eq!(finds("Пётр и ПЁТР", "пётр", false, false), ["Пётр", "ПЁТР"]);
        // A capital that is longer when small doesn't move anything.
        assert_eq!(finds("İstanbul now", "NOW", false, false), ["now"]);
    }

    // The next function is a test.
    #[test]
    // Checks letters made of several parts.
    fn only_whole_letters_count() {
        // Both ways of writing é are the same,
        assert_eq!(
            // Look for the first way,
            finds("caf\u{e9} cafe\u{301}", "café", false, false).len(),
            // and find both.
            2
        );
        // whichever is searched for,
        assert_eq!(
            // Look for the second way,
            finds("caf\u{e9} cafe\u{301}", "cafe\u{301}", true, false).len(),
            // and find both.
            2
        );
        // but an e isn't an é.
        assert_eq!(finds("cafe\u{301}", "cafe", false, false).len(), 0);
        // One person isn't found in a family,
        assert_eq!(finds("👩‍👩‍👧 👩", "👩", false, false).len(), 1);
        // but the family is.
        assert_eq!(finds("a 👩‍👩‍👧 b", "👩‍👩‍👧", false, false), ["👩‍👩‍👧"]);
    }

    // The next function is a test.
    #[test]
    // Checks Markdown.
    fn hidden_symbols_are_not_in_the_way() {
        // Words that are partly italic.
        let text = "I *told* her.\n## *Told* her";
        // They are found while the symbols are hidden,
        assert_eq!(finds(text, "told her", false, false).len(), 2);
        // and not while they are shown,
        assert_eq!(finds(text, "told her", false, true).len(), 0);
        // when the symbols can be searched for,
        assert_eq!(finds(text, "*told*", false, true).len(), 2);
        // which they can't be while hidden.
        assert_eq!(finds(text, "*", false, false).len(), 0);
    }

    // The next function is a test.
    #[test]
    // Checks a few odd cases.
    fn finds_nothing_twice() {
        // An empty search finds nothing.
        assert_eq!(finds("words", "", false, false).len(), 0);
        // What was found isn't used again.
        assert_eq!(finds("aaaaa", "aa", false, false).len(), 2);
        // Words don't run on to the next line.
        assert_eq!(finds("told\nher", "told her", false, false).len(), 0);
    }

    // The next function is a test.
    #[test]
    // Checks that looking again after a change finds the same as starting over.
    fn looking_again_misses_nothing() {
        // Start with some lines,
        let mut story = Story::new("her\n\nto her and her\n\nnothing\n\nher".repeat(3));
        // and look at them.
        let mut finder = Finder::new("her", false);
        // This is the first time.
        finder.look(story.lines());
        // Do many small changes:
        for n in 0..400_usize {
            // go to some line,
            let line = n * 7 % story.lines().len();
            // near its start or its end,
            let at = if n % 3 == 0 {
                // The start,
                0
            } else {
                // or the end.
                story.lines()[line].body.shown.len()
            };
            // like this.
            story.go_to(Spot { line, at }, false);
            // Then:
            match n % 5 {
                // write something with the word in it,
                0 => story.insert("her\n\nother "),
                // start a line,
                1 => story.insert("\n"),
                // write something else,
                2 => story.insert("x"),
                // take out a word,
                3 => story.delete(Step::WordLeft),
                // or take back a change.
                _ => drop(story.undo().then_some(())),
            }
            // Look again.
            finder.look(story.lines());
            // It is the same as finding everything from nothing.
            assert_eq!(finder.found(), find(story.lines(), "her", false));
        }
    }
}
