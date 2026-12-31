//! The text of a scene while it is being written: what it says, where the
//! cursor is, and every way of changing it. The text is always plain Markdown,
//! but the cursor moves over the words as they are shown.

// Borrow Rust's way of writing a start and an end.
use std::ops::Range;

// Borrow the tools that know what a letter and a word are in any language.
use unicode_segmentation::UnicodeSegmentation;

// Borrow the code that finds bold, italics and headings.
use crate::markdown::{Line, Look, read, write};

/// A place in the words as they are shown: a line, and how far into it.
// Let it be copied, compared, put in order and printed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
// What it is made of:
pub struct Spot {
    // The number of the line, from 0.
    pub line: usize,
    // How far into the line it is.
    pub at: usize,
}

/// How far the cursor should go.
// Let it be copied and compared.
#[derive(Clone, Copy, PartialEq, Eq)]
// The choices:
pub enum Step {
    // One letter back,
    Left,
    // one letter on,
    Right,
    // to the start of the word,
    WordLeft,
    // to the end of the word,
    WordRight,
    // to the start of the scene,
    Start,
    // or to the end of it.
    End,
}

/// What Cmd-B and Cmd-I switch on and off.
// Let it be copied and compared.
#[derive(Clone, Copy, PartialEq, Eq)]
// The choices:
pub enum Format {
    // Bold,
    Bold,
    // or italic.
    Italic,
}

// One change, with what is needed to undo it.
struct Change {
    // Where it is.
    start: usize,
    // What was there before.
    old: String,
    // What is there now.
    new: String,
    // What was selected before,
    before: (usize, usize),
    // and after.
    after: (usize, usize),
}

/// The text of a scene, the cursor in it, and what can be undone.
// Let it be started empty.
#[derive(Default)]
// What we keep:
pub struct Story {
    // The scene as it is saved.
    text: String,
    // The same scene, line by line, as it is shown.
    lines: Vec<Line>,
    // Whether the symbols are shown.
    symbols: bool,
    // Where the selection starts in the saved text.
    anchor: usize,
    // Where the cursor is in the saved text.
    head: usize,
    // How the next letters should look, if that was chosen with a shortcut.
    look: Option<Look>,
    // The words that are being put together, like か while typing Japanese.
    composing: Option<(Spot, Spot)>,
    // What can be undone, newest last.
    undo: Vec<Change>,
    // What can be done again, newest last.
    redo: Vec<Change>,
    // Whether the next letter belongs with the last change.
    typing: bool,
    // How often the text has changed.
    edits: u64,
}

// What it can do.
impl Story {
    /// Starts with this text, and the cursor at the end.
    pub fn new(text: String) -> Self {
        // Make a new one with:
        Self {
            // the text, line by line,
            lines: read(&text, false),
            // the cursor at the end,
            head: text.len(),
            // nothing selected,
            anchor: text.len(),
            // the text itself,
            text,
            // and everything else empty.
            ..Self::default()
        }
    }

    /// The scene as it is saved.
    pub fn text(&self) -> &str {
        // Hand it over.
        &self.text
    }

    /// How often the text has changed, to see whether something changed it.
    pub fn edits(&self) -> u64 {
        // Hand over the number.
        self.edits
    }

    /// The scene line by line.
    pub fn lines(&self) -> &[Line] {
        // Hand them over.
        &self.lines
    }

    /// Whether the symbols are shown.
    pub fn symbols(&self) -> bool {
        // Hand over the answer.
        self.symbols
    }

    /// Shows or hides the symbols. The text and the cursor stay as they are.
    pub fn show_symbols(&mut self, symbols: bool) {
        // Remember the choice.
        self.symbols = symbols;
        // Read the scene again.
        self.lines = read(&self.text, symbols);
        // The next letter starts a new change.
        self.settle();
    }

    /// Where the cursor is.
    pub fn cursor(&self) -> Spot {
        // Find it among the words that are shown.
        self.spot(self.head)
    }

    /// What is selected, from start to end. Both are the same if nothing is.
    pub fn selection(&self) -> Range<Spot> {
        // Find both ends.
        let (a, b) = (self.spot(self.anchor), self.spot(self.head));
        // Put them in order.
        a.min(b)..a.max(b)
    }

    /// The words that are being put together.
    pub fn composing(&self) -> Option<Range<Spot>> {
        // Hand over the start and the end.
        self.composing.map(|(start, end)| start..end)
    }

    /// The words between two places, as they are shown.
    pub fn words(&self, range: Range<Spot>) -> String {
        // Go through the lines:
        let words = (range.start.line..=range.end.line).map(|line| {
            // take what the line shows,
            let shown = &self.lines[line].body.shown;
            // start at the place, if it is in this line,
            let from = if line == range.start.line {
                // start at the place,
                range.start.at
            } else {
                // or at the start of the line.
                0
            };
            // stop at the other place, if it is in this line,
            let to = if line == range.end.line {
                // stop at the place,
                range.end.at
            } else {
                // or at the end of the line.
                shown.len()
            };
            // and take what is between them.
            &shown[from..to]
        });
        // Join them all.
        words.collect::<Vec<_>>().join("\n")
    }

    /// The selected text as Markdown, for copying.
    pub fn selected_markdown(&self) -> String {
        // Find what is selected.
        let range = self.selection();
        // Go through the lines:
        let lines = (range.start.line..=range.end.line).map(|n| {
            // take this one,
            let body = &self.lines[n].body;
            // and its letters.
            let mut letters = body.letters();
            // If the selection ends in this line:
            if n == range.end.line {
                // Drop the letters after it.
                letters.truncate(body.shown[..range.end.at].chars().count());
            }
            // Start with a heading only if the line is selected from its start.
            let mut level = body.level;
            // If the selection starts in this line:
            if n == range.start.line {
                // Drop the letters before it.
                letters.drain(
                    // up to the start of the selection,
                    ..body.shown[..range.start.at]
                        // in letters,
                        .chars()
                        // counted,
                        .count()
                        // but never more than there are.
                        .min(letters.len()),
                );
                // See if anything was dropped.
                level = if range.start.at > 0 { 0 } else { level };
            }
            // If the symbols are shown, they are in the letters already:
            if self.symbols {
                // so copy the letters as they are.
                letters.iter().map(|(letter, _)| letter).collect()
            } else {
                // If not, put them back.
                write(&letters, level, false, false)
            }
        });
        // Join them all.
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Whether the next letter would be bold or italic.
    pub fn next_look(&self) -> Look {
        // Find the line that the cursor is in.
        let line = &self.lines[self.line_at(self.head)];
        // Use the chosen look, or the one at the cursor.
        let look = self
            // Use the chosen one,
            .look
            // or find the one where the cursor is.
            .unwrap_or_else(|| line.body.look_at(self.head - line.start));
        // Words are never symbols.
        Look {
            // so say that,
            symbol: false,
            // and keep the rest.
            ..look
        }
    }

    // Finds the line that a place in the saved text is in.
    fn line_at(&self, source: usize) -> usize {
        // Count the lines that start before it. The last of them is the one.
        self.lines.partition_point(|line| line.start <= source) - 1
    }

    // Turns a place in the saved text into a place among the shown words.
    fn spot(&self, source: usize) -> Spot {
        // Find its line.
        let line = self.line_at(source);
        // Then its place in that line.
        Spot {
            // that line,
            line,
            // and in it,
            at: self.lines[line]
                // among what is shown,
                .body
                // the same place.
                .to_shown(source - self.lines[line].start),
        }
    }

    // Turns a place among the shown words into a place in the saved text.
    fn source(&self, spot: Spot) -> usize {
        // Find the line.
        let line = &self.lines[spot.line];
        // Then the place in it.
        line.start + line.body.to_source(spot.at)
    }

    /// Ends the last change, so that what comes next is undone separately.
    pub fn settle(&mut self) {
        // The next letter starts a new change,
        self.typing = false;
        // looks like the letters around it,
        self.look = None;
        // and no word is being put together.
        self.composing = None;
    }

    /// Puts the cursor somewhere. With `select`, everything on the way is selected.
    pub fn go_to(&mut self, spot: Spot, select: bool) {
        // End the last change.
        self.settle();
        // Move the cursor.
        self.head = self.source(spot);
        // If nothing should be selected:
        if !select {
            // Bring the other end along.
            self.anchor = self.head;
        }
    }

    /// Selects everything between two places.
    pub fn select(&mut self, range: Range<Spot>) {
        // Go to the start,
        self.go_to(range.start, false);
        // and take the other end along to the end.
        self.go_to(range.end, true);
    }

    /// Finds the word around a place.
    pub fn word_at(&self, spot: Spot) -> Range<Spot> {
        // Take the line's words.
        let shown = &self.lines[spot.line].body.shown;
        // Go through the words, and the gaps between them:
        let mut words = shown
            // Cut it into words and gaps,
            .split_word_bound_indices()
            // and take where each starts and ends.
            .map(|(at, word)| at..at + word.len());
        // Find the one with this place in it, or the last one.
        let word = words.rfind(|word| word.start <= spot.at).unwrap_or(0..0);
        // Hand back its start and end.
        Spot {
            // the start of the word,
            at: word.start,
            // in the same line,
            ..spot // up to
        }..Spot {
            // the end of the word,
            at: word.end,
            // in the same line.
            ..spot
        }
    }

    /// Finds where a step from the cursor leads.
    pub fn step(&self, step: Step) -> Spot {
        // Start at the cursor.
        let from = self.cursor();
        // Take the line's words.
        let shown = &self.lines[from.line].body.shown;
        // The start of the scene.
        let start = Spot::default();
        // The end of the line before, if there is one.
        let line_before = from.line.checked_sub(1).map(|line| Spot {
            // It is in that line,
            line,
            // at its end.
            at: self.lines[line].body.shown.len(),
        });
        // The start of the line after.
        let line_after = Spot {
            // The next line,
            line: from.line + 1,
            // at its start.
            at: 0,
        };
        // See whether there is one.
        let line_after = (line_after.line < self.lines.len()).then_some(line_after);
        // It depends on the step:
        match step {
            // At the start of a line, go to the line before, if there is one.
            Step::Left | Step::WordLeft if from.at == 0 => line_before.unwrap_or(from),
            // At the end of a line, go to the line after, if there is one.
            Step::Right | Step::WordRight if from.at == shown.len() => line_after.unwrap_or(from),
            // One letter back:
            Step::Left => {
                // find the last whole letter before the cursor,
                let letter = shown[..from.at]
                    // Cut it into letters,
                    .graphemes(true)
                    // take the last one,
                    .next_back()
                    // or nothing if there is none.
                    .unwrap_or_default();
                // and go to the start of it.
                Spot {
                    // Go back by that letter,
                    at: from.at - letter.len(),
                    // in the same line.
                    ..from
                }
            }
            // One letter on:
            Step::Right => {
                // find the first whole letter after the cursor,
                let letter = shown[from.at..].graphemes(true).next().unwrap_or_default();
                // and go to the end of it.
                Spot {
                    // Go on by that letter,
                    at: from.at + letter.len(),
                    // in the same line.
                    ..from
                }
            }
            // To the start of the word:
            Step::WordLeft => {
                // go through the words that start before the cursor,
                let mut words = shown.unicode_word_indices().filter(|(at, _)| *at < from.at);
                // and take the last one, or the start of the line.
                Spot {
                    // Go to where that word starts, or the line,
                    at: words.next_back().map_or(0, |(at, _)| at),
                    // in the same line.
                    ..from
                }
            }
            // To the end of the word:
            Step::WordRight => {
                // go through the ends of the words,
                let mut ends = shown
                    // Take the words with their places,
                    .unicode_word_indices()
                    // and find where each one ends.
                    .map(|(at, word)| at + word.len());
                // and take the first one after the cursor, or the end of the line.
                Spot {
                    // Go to the first end after the cursor, or of the line,
                    at: ends.find(|end| *end > from.at).unwrap_or(shown.len()),
                    // in the same line.
                    ..from
                }
            }
            // To the start of the scene.
            Step::Start => start,
            // To the end of the scene.
            Step::End => self.spot(self.text.len()),
        }
    }

    /// Types some text in place of what is selected.
    pub fn insert(&mut self, text: &str) {
        // How the new letters should look.
        let look = self.next_look();
        // See if a word is being put together. If so, this is the finished one:
        let unfinished = self.composing.take().map(|(start, end)| start..end);
        // it belongs to the same change,
        let finishing = unfinished.is_some();
        // and goes in its place. If not, it replaces what is selected.
        let range = unfinished.unwrap_or_else(|| self.selection());
        // Letters typed one after another are undone together, word by word:
        let more = self.typing && range.is_empty() && !text.contains('\n') && {
            // see if we are at the start of a new word.
            let before = self.text[..self.head].chars().next_back();
            // If we are, it is a new change.
            !(before.is_some_and(char::is_whitespace) && !text.starts_with(char::is_whitespace))
        };
        // A finished word always belongs with its beginning.
        let more = more || finishing;
        // See if the text has symbols in it, or finishes a heading's sign.
        let line = &self.lines[range.start.line];
        // Look at what is before the cursor.
        let before = &line.body.shown[..range.start.at];
        // It is a heading's sign if there is nothing else.
        let sign = !before.is_empty() && before.chars().all(|letter| letter == '#');
        // Then the symbols should work, so the text has to go in as it is:
        let raw = self.symbols || text.contains(['*', '_', '\\', '#']) || (sign && text == " ");
        // If so:
        if raw {
            // Take out what was selected first.
            let first = !range.is_empty();
            // If there is anything:
            if first {
                // Take it out, with its symbols.
                self.swap(range, "", look, more);
            }
            // Put the text in at the cursor.
            let at = self.head;
            // The cursor goes after it.
            let after = at + text.len();
            // Make the change, together with taking out what was selected.
            self.edit(at..at, text.to_string(), after, more || first);
            // The next letters look like the ones around them.
            self.look = None;
        } else {
            // If not, make sure that the new letters look right.
            self.swap(range, text, look, more);
            // A space can't end a bold word, so remember what was chosen:
            let ends_in_space = text.ends_with(' ') && look != Look::default();
            // the next letter should still be bold.
            self.look = ends_in_space.then_some(look);
        }
        // The next letter belongs with this change, unless this was a new line.
        self.typing = !text.contains('\n');
        // No word is being put together any more.
        self.composing = None;
    }

    /// Shows a word that is still being put together, like か while typing
    /// Japanese or ´ before é, in place of the one before it.
    pub fn compose(&mut self, range: Option<Range<Spot>>, text: &str) {
        // How it should look.
        let look = self.next_look();
        // Go on from the last one,
        let last = self.composing.map(|(start, end)| start..end);
        // which belongs to the same change.
        let more = last.is_some();
        // Use the place we were given, the last one, or the selection.
        let range = range.or(last).unwrap_or_else(|| self.selection());
        // Remember where it starts.
        let start = range.start;
        // Put the text there.
        self.swap(range, text, look, more);
        // Remember where it is, unless there is nothing left of it.
        self.composing = (!text.is_empty()).then(|| (start, self.cursor()));
        // Go on with the same look.
        self.look = Some(look);
        // The next letter belongs with this change.
        self.typing = true;
    }

    /// Takes out what is selected, or everything up to where a step leads.
    pub fn delete(&mut self, step: Step) {
        // How the letters around it look.
        let look = self.next_look();
        // Find what is selected.
        let mut range = self.selection();
        // If nothing is:
        if range.is_empty() {
            // See where the cursor is.
            let from = range.start;
            // At the start of a heading, going back makes it ordinary text:
            if from.at == 0
                // and we are going back,
                && step == Step::Left
                // and it is a heading,
                && self.lines[from.line].body.level > 0
                // and its signs are hidden,
                && !self.symbols
            {
                // so do that,
                self.set_level(0);
                // and stop here.
                return;
            }
            // Find where the step leads.
            let to = self.step(step);
            // Take everything on the way.
            range = from.min(to)..from.max(to);
        }
        // If there is something to take out:
        if !range.is_empty() {
            // Take it out.
            self.swap(range, "", look, false);
        }
        // End this change.
        self.settle();
    }

    /// Makes what is selected bold or italic, or plain again. If nothing is
    /// selected, the next letters will be.
    pub fn format(&mut self, format: Format) {
        // A way to see whether a letter has it.
        let has = |look: &Look| {
            // For bold,
            if format == Format::Bold {
                // look at bold,
                look.bold
            } else {
                // and for italic,
                look.italic
            }
        };
        // A way to give a letter this look, or take it away.
        let give = |look: &mut Look, on: bool| match format {
            // Bold,
            Format::Bold => look.bold = on,
            // or italic.
            Format::Italic => look.italic = on,
        };
        // Find what is selected.
        let range = self.selection();
        // If nothing is:
        if range.is_empty() {
            // Take the look we have now,
            let mut look = self.next_look();
            // switch it,
            let on = !has(&look);
            // so that it is the other way round,
            give(&mut look, on);
            // and use it for the next letters.
            self.look = Some(look);
            // They are a new change.
            self.typing = false;
            // Stop here.
            return;
        }
        // Copy the lines around it.
        let (first, last) = self.around(range.start.line, range.end.line);
        // Take their letters.
        let mut wanted = self.rich(first, last);
        // A way to number the letters of a line that are selected.
        let chosen = |n: usize| {
            // Take what the line shows.
            let shown = &self.lines[n].body.shown;
            // Start at the selection, if it starts in this line.
            let from = if n == range.start.line {
                // start at the place,
                range.start.at
            } else {
                // or at the start of the line.
                0
            };
            // Stop where it ends, if it ends in this line.
            let to = if n == range.end.line {
                // stop at the place,
                range.end.at
            } else {
                // or at the end of the line.
                shown.len()
            };
            // Count letters instead of bytes.
            shown[..from].chars().count()..shown[..to].chars().count()
        };
        // Go through the selected lines,
        let mut letters = (range.start.line..=range.end.line)
            // and take the letters that are selected in each.
            .flat_map(|n| wanted[n - first].1[chosen(n)].iter());
        // Switch it on if any of them doesn't have it yet.
        let on = letters.any(|(letter, look)| !letter.is_whitespace() && !has(look));
        // Go through the lines again:
        for n in range.start.line..=range.end.line {
            // and through their letters:
            for (letter, look) in &mut wanted[n - first].1[chosen(n)] {
                // Symbols stay as they are:
                if !look.symbol && *letter != '\n' {
                    // everything else gets the new look.
                    give(look, on);
                }
            }
        }
        // Symbols that are shown would be in the way, so hide them for now.
        let symbols = std::mem::replace(&mut self.symbols, false);
        // Leave them out of the letters too.
        wanted
            // Go through the lines,
            .iter_mut()
            // and keep only the words.
            .for_each(|line| line.1.retain(|(_, look)| !look.symbol));
        // Write the lines with the new look:
        let new = self.best(&wanted, first, range.start.line..=range.end.line, None);
        // if Markdown can't write that, like italics that start in odd places,
        let Some(new) = new else {
            // leave everything as it is,
            self.symbols = symbols;
            // and stop here.
            return;
        };
        // Remember what is selected, without symbols.
        let ends = [range.start, range.end].map(|spot| {
            // Find the letters before it,
            let line = &self.lines[spot.line].body;
            // without counting symbols,
            let hidden = line
                // Take the pieces of the line,
                .pieces
                // one by one,
                .iter()
                // and keep the symbols before this place.
                .filter(|p| p.look.symbol && p.shown < spot.at);
            // which are this long.
            let hidden: usize = hidden.map(|p| p.source.len().min(spot.at - p.shown)).sum();
            // Take that away.
            Spot {
                // The same place, without those symbols,
                at: spot.at - hidden,
                // in the same line.
                ..spot
            }
        });
        // Find where the lines are.
        let place = self.lines[first].start..self.lines[last].end();
        // Make the change.
        self.edit(place.clone(), new, place.start, false);
        // Read it without symbols, to find the same words again.
        self.lines = read(&self.text, false);
        // Select them.
        self.select(ends[0]..ends[1]);
        // If symbols were shown:
        if symbols {
            // Show them again.
            self.show_symbols(true);
        }
        // Undoing and doing this again should select the same words.
        self.remember_selection();
    }

    /// Makes the selected lines headings of this size. 0 makes them ordinary.
    pub fn set_level(&mut self, level: u8) {
        // Find what is selected.
        let range = self.selection();
        // Go through its lines from the last to the first:
        for (count, n) in (range.start.line..=range.end.line).rev().enumerate() {
            // take this one,
            let line = self.lines[n].clone();
            // and see how it is saved.
            let source = &self.text[line.start..line.end()];
            // Find where its words start:
            let words = match line.body.level {
                // at the start, if it isn't a heading,
                0 => 0,
                // and after the signs and one space if it is.
                old => {
                    // Find the first sign, as there can be spaces before it.
                    let signs = source.len() - source.trim_start().len();
                    // Count from there.
                    (signs + usize::from(old) + 1).min(source.len())
                }
            };
            // Make the new signs,
            let mut signs = "#".repeat(level.into());
            // with a space after them if there are any.
            signs.push_str(if level > 0 { " " } else { "" });
            // A way to move a place in this line along with its words.
            let moved = |at: usize| match at >= line.start + words {
                // It is after the signs, so it moves,
                true => at - words + signs.len(),
                // it is in the signs, so it goes after the new ones,
                false if at >= line.start => line.start + signs.len(),
                // or it is before this line, so it stays.
                false => at,
            };
            // Find where both ends of the selection go.
            let (anchor, head) = (moved(self.anchor), moved(self.head));
            // Make the change. All the lines are one change.
            self.edit(
                // In place of the old signs,
                line.start..line.start + words,
                // put the new ones,
                signs.clone(),
                // with the cursor here,
                head,
                // and together with the lines before.
                count > 0,
            );
            // Put the other end back.
            self.anchor = anchor;
            // Remember it.
            self.remember_selection();
        }
        // End this change.
        self.settle();
    }

    /// Puts other words in place of some parts of the scene, all in one change.
    /// The parts are in order, and each is inside one line. The cursor goes
    /// after the part with this number.
    pub fn replace_parts(&mut self, parts: &[Range<Spot>], new: &str, cursor: usize) {
        // Find the part that the cursor goes after, or stop if there is none.
        let Some(here) = parts.get(cursor).cloned() else {
            // There is nothing to do.
            return;
        };
        // The parts before it on its line move it along:
        let moved = parts[..cursor]
            // go through them one at a time,
            .iter()
            // take the ones on the same line,
            .filter(|part| part.start.line == here.start.line)
            // and count how much longer or shorter each makes the line.
            .fold(here.start.at, |at, part| {
                // Add the new words, and take off the old ones.
                at + new.len() - (part.end.at - part.start.at)
            });
        // End the last change, so that this one is undone separately.
        self.settle();
        // The first paragraph that changes starts here.
        let (first, _) = self.around(parts[0].start.line, parts[0].start.line);
        // Take its first letter's place.
        let from = self.lines[first].start;
        // Everything before this place is done.
        let mut done = from;
        // Start with no text,
        let mut text = String::new();
        // and all of the parts still to do.
        let mut left = parts;
        // While there are any:
        while let Some(part) = left.first() {
            // Find the paragraph around it.
            let (first, last) = self.around(part.start.line, part.start.line);
            // Count the parts in the same paragraph.
            let count = left.partition_point(|part| part.start.line <= last);
            // Keep what is between this paragraph and the one before.
            text += &self.text[done..self.lines[first].start];
            // Add the paragraph with the new words in it.
            text += &self
                // They look like what they replace,
                .with_parts(&left[..count], new, first, last, true)
                // or, if Markdown can't write that, like ordinary words.
                .or_else(|| self.with_parts(&left[..count], new, first, last, false))
                // If that can't be written either, the words are simply swapped.
                .unwrap_or_else(|| self.swapped(&left[..count], new, first, last));
            // It is done,
            done = self.lines[last].end();
            // so go on with the rest.
            left = &left[count..];
        }
        // Make it one change.
        self.edit(from..done, text, from, false);
        // Put the cursor after the new words.
        self.go_to(
            // On its line,
            Spot {
                // after what was put in,
                at: (moved + new.len()).min(self.lines[here.start.line].body.shown.len()),
                // which is still the same line.
                line: here.start.line,
            },
            // Select nothing.
            false,
        );
        // Remember that, for redo.
        self.remember_selection();
    }

    // Swaps some parts of a paragraph without checking how it looks after.
    fn swapped(&self, parts: &[Range<Spot>], new: &str, first: usize, last: usize) -> String {
        // Copy the paragraph as it is saved.
        let mut text = self.text[self.lines[first].start..self.lines[last].end()].to_string();
        // Go through the parts from the end, so that the others stay in place:
        for part in parts.iter().rev() {
            // Find the line,
            let line = &self.lines[part.start.line];
            // and where it starts in the paragraph.
            let start = line.start - self.lines[first].start;
            // Leave symbols before the words alone.
            let look = line.body.look_at(line.body.to_source(part.start.at) + 1);
            // Find the place of the words,
            let from = line.body.to_source_with(part.start.at, look);
            // up to their end,
            let to = line.body.to_source(part.end.at).max(from);
            // and swap them.
            text.replace_range(start + from..start + to, new);
        }
        // Hand it back.
        text
    }

    // Writes a paragraph again with new words in place of some parts of it.
    // With `same`, they look like what they replace. None if it can't be written.
    fn with_parts(
        // The story as it is now,
        &self,
        // the parts to replace,
        parts: &[Range<Spot>],
        // what to put there,
        new: &str,
        // the paragraph's first line,
        first: usize,
        // its last line,
        last: usize,
        // and whether to keep the look.
        same: bool,
        // It gives back the paragraph, or nothing.
    ) -> Option<String> {
        // Take the paragraph's letters, with their looks,
        let mut wanted = self.rich(first, last);
        // and its lines as they are saved.
        let mut lines: Vec<String> = self.lines[first..=last]
            // Go through them one at a time,
            .iter()
            // and copy each.
            .map(|line| self.text[line.start..line.end()].to_string())
            // Gather them.
            .collect();
        // Go through the parts from the end, so that the others stay in place:
        for part in parts.iter().rev() {
            // Find its line,
            let n = part.start.line - first;
            // and what is on it.
            let body = &self.lines[part.start.line].body;
            // Counts the letters before a place.
            let count = |at: usize| body.shown[..at].chars().count();
            // See which letters go.
            let old = count(part.start.at)..count(part.end.at);
            // The new words look like the first letter they replace.
            let was = wanted[n].1[old.start].1;
            // or like ordinary ones, if we were asked for that.
            let look = if same { was } else { Look::default() };
            // Find where that is in the saved line,
            let start = body.to_source_with(part.start.at, was);
            // up to the last letter.
            let end = body.to_source(part.end.at).max(start);
            // Put the new words in the saved line,
            lines[n].replace_range(start..end, new);
            // and in the letters we want to see.
            let letters = new.chars().map(|letter| (letter, look));
            // The old ones go.
            wanted[n].1.splice(old, letters);
        }
        // This is the simplest way of writing it.
        let plain = lines.join("\n");
        // If the symbols are shown, or this looks right:
        if self.symbols || shows(&plain, &wanted) {
            // Use it.
            return Some(plain);
        }
        // Otherwise go through the lines that changed:
        for n in parts.iter().map(|part| part.start.line - first) {
            // See how this one should look.
            let line = &wanted[n..=n];
            // If it already does:
            if shows(&lines[n], line) {
                // Leave it.
                continue;
            }
            // If not, try to write it in each of these ways:
            let better = [(false, false), (false, true), (true, false), (true, true)]
                // one at a time,
                .into_iter()
                // with and without extra signs,
                .map(|(escape, underscore)| write(&line[0].1, line[0].0, escape, underscore))
                // until one looks right.
                .find(|text| shows(text, line));
            // If one does:
            if let Some(better) = better {
                // Use that.
                lines[n] = better;
            }
        }
        // Put the lines together.
        let text = lines.join("\n");
        // If that looks right:
        if shows(&text, &wanted) {
            // Use it.
            return Some(text);
        }
        // Lines can share a symbol, so the last try is to write them all again.
        let changed = parts[0].start.line..=parts[parts.len() - 1].start.line;
        // Hand back what works, if anything does.
        self.best(&wanted, first, changed, None)
    }

    /// Takes back the last change. False if there is nothing to take back.
    pub fn undo(&mut self) -> bool {
        // Take the last change, or stop if there isn't one.
        let Some(change) = self.undo.pop() else {
            // Say that nothing was done.
            return false;
        };
        // Put back what was there before.
        self.replace(change.start..change.start + change.new.len(), &change.old);
        // Select what was selected.
        (self.anchor, self.head) = change.before;
        // Keep the change, in case it should be done again.
        self.redo.push(change);
        // What is typed next is a new change.
        self.settle();
        // Say that it worked.
        true
    }

    /// Does the last change again that was taken back. False if there isn't one.
    pub fn redo(&mut self) -> bool {
        // Take the change, or stop if there isn't one.
        let Some(change) = self.redo.pop() else {
            // Say that nothing was done.
            return false;
        };
        // Make it again.
        self.replace(change.start..change.start + change.old.len(), &change.new);
        // Select what was selected after it.
        (self.anchor, self.head) = change.after;
        // Keep it, in case it should be taken back.
        self.undo.push(change);
        // What is typed next is a new change.
        self.settle();
        // Say that it worked.
        true
    }

    // Finds the lines whose symbols can depend on each other: everything up to
    // the nearest empty lines.
    fn around(&self, mut first: usize, mut last: usize) -> (usize, usize) {
        // A way to see whether a line is empty.
        let empty = |n: usize| {
            // Take what is saved for that line,
            self.text[self.lines[n].start..self.lines[n].end()]
                // without the spaces around it,
                .trim()
                // and see if nothing is left.
                .is_empty()
        };
        // While there is something in the line before:
        while first > 0 && !empty(first - 1) {
            // Take it too.
            first -= 1;
        }
        // While there is something in the line after:
        while last + 1 < self.lines.len() && !empty(last + 1) {
            // Take it too.
            last += 1;
        }
        // Hand back the first and the last.
        (first, last)
    }

    // Takes the size of some lines, and their letters.
    fn rich(&self, first: usize, last: usize) -> Vec<Rich> {
        // Go through the lines, and take both from each.
        self.lines[first..=last]
            // one by one,
            .iter()
            // with their size and their letters,
            .map(|l| (l.body.level, l.body.letters()))
            // and put them in a list.
            .collect()
    }

    // Puts text in place of some words, and makes sure that everything around it
    // still looks the same. The cursor goes after the new text.
    fn swap(&mut self, range: Range<Spot>, text: &str, look: Look, more: bool) {
        // Find both ends.
        let (a, b) = (range.start, range.end);
        // Take all the lines that could be touched.
        let (first, last) = self.around(a.line, b.line);
        // Find the line with the start in it.
        let line = &self.lines[a.line];
        // Find where the change starts in the saved text:
        let start = match range.is_empty() && self.spot(self.head) == a && self.look.is_none() {
            // at the cursor, if that is where it is,
            true => self.head,
            // or where new letters get the look we want.
            false => line.start + line.body.to_source_with(a.at, look),
        };
        // Find where it ends.
        let end = self.source(b).max(start);
        // Put the text there, as it is.
        let plain = self.text[self.lines[first].start..start].to_string()
            // First what was before it, then the text,
            + text
            // and then what was after it.
            + &self.text[end..self.lines[last].end()];

        // Now work out what the page should show. Start with what it shows now.
        let mut wanted = self.rich(first, last);
        // Take the last line that is touched,
        let mut tail = wanted[b.line - first].clone();
        // without the letters before the change.
        tail.1
            // Count the letters before the change, and drop them.
            .drain(..self.lines[b.line].body.shown[..b.at].chars().count());
        // Take the first line that is touched,
        let mut line = wanted[a.line - first].clone();
        // without the letters after the change.
        line.1
            // Count the letters before the change, and keep only those.
            .truncate(self.lines[a.line].body.shown[..a.at].chars().count());
        // Make the new lines:
        let mut new = Vec::new();
        // go through the lines of the text,
        for (n, words) in text.split('\n').enumerate() {
            // and after each line break:
            if n > 0 {
                // A line that breaks at its start pushes the heading down,
                let level = if line.1.is_empty() {
                    // so the new line keeps its size,
                    std::mem::take(&mut line.0)
                } else {
                    // and the rest is ordinary.
                    0
                };
                // and a new line starts.
                new.push(std::mem::replace(&mut line, (level, Vec::new())));
            }
            // Add the letters, with their look.
            line.1.extend(words.chars().map(|letter| (letter, look)));
        }
        // An empty line takes the size of what moves into it.
        if line.1.is_empty() && line.0 == 0 && a.line != b.line {
            // That is the size of the last line.
            line.0 = tail.0;
        }
        // Add what was after the change.
        line.1.extend(tail.1);
        // That is the last new line.
        new.push(line);
        // Count them.
        let count = new.len();
        // Put them in place of the old ones.
        wanted.splice(a.line - first..=b.line - first, new);

        // Find the best way to write this.
        let new = self.best(
            // This is what the page should show,
            &wanted,
            // starting from this line,
            first,
            // with these lines changed,
            a.line..=a.line + count - 1,
            // and this as the simplest way.
            Some(plain.clone()),
        );
        // If there isn't one, keep every word and let some symbols show.
        let exact = new.is_none();
        // Use the simplest way then.
        let new = new.unwrap_or(plain);
        // Find where the lines are in the scene.
        let place = self.lines[first].start..self.lines[last].end();
        // Make the change, with the cursor at the start for now.
        self.edit(place.clone(), new, place.start, more);
        // Find the line that the new text ends in.
        let line = &self.lines[a.line + count - 1];
        // Find how long the last line of the text is.
        let words = text.rsplit('\n').next().unwrap_or_default().len();
        // The cursor goes after it.
        let at = if count > 1 { words } else { a.at + words };
        // Work out where that is in the saved text:
        self.head = match exact {
            // right after the new text, if it went in as it is,
            true => start + text.len(),
            // or where the next letters will go on looking the same.
            false => line.start + line.body.to_source_with(at, look),
        };
        // Nothing is selected.
        self.anchor = self.head;
        // Remember that, for doing this again.
        self.remember_selection();
    }

    // Finds a way to write some lines that shows exactly what we want. It tries
    // the smallest change first.
    fn best(
        // This object, which stays as it is.
        &self,
        // What the lines should show.
        wanted: &[Rich],
        // The number of the first of them.
        first: usize,
        // The ones that were changed.
        changed: std::ops::RangeInclusive<usize>,
        // The simplest way to write them, if there is one.
        plain: Option<String>,
        // It gives back how to write them, or nothing if no way looks right.
    ) -> Option<String> {
        // With the symbols shown there is nothing to work out:
        if self.symbols
            // and there is a simplest way:
            && let Some(plain) = plain
        {
            // use the simplest way.
            return Some(plain);
        }
        // If the simplest way looks right:
        if let Some(plain) = &plain
            // and shows what we want:
            && shows(plain, wanted)
        {
            // Use it.
            return Some(plain.clone());
        }
        // Count how many lines were added or taken out.
        let old = self.around(*changed.start(), *changed.start());
        // Go through the other ways, from the smallest change to the biggest:
        for (all, escape, underscore) in [
            // write only the changed lines again,
            (false, false, false),
            // the same with _ for italics,
            (false, false, true),
            // the same with backslashes before signs,
            (false, true, false),
            // then all of the lines,
            (true, false, false),
            // all of them with _,
            (true, false, true),
            // with backslashes,
            (true, true, false),
            // or with both.
            (true, true, true),
        ] {
            // Write each line:
            let lines = wanted.iter().enumerate().map(|(n, (level, letters))| {
                // See which number it has.
                let n = n + first;
                // Lines before the change are saved as they were:
                if !all && n < *changed.start() && n >= old.0 {
                    // so copy it.
                    return self.text[self.lines[n].start..self.lines[n].end()].to_string();
                }
                // So are the lines after it:
                if !all && n > *changed.end() {
                    // count back from the last one,
                    let back = wanted.len() - 1 - (n - first);
                    // to find it among the old lines.
                    let last = self.lines.len() - 1;
                    // The old lines end at the next empty one.
                    let end = (n.min(last)..=last).find(|&end| {
                        // See if everything up to here matches.
                        let line = end.checked_sub(back);
                        // It has to show the same letters.
                        line.is_some_and(|l| {
                            // if it is after the change and has the same letters,
                            l >= *changed.start() && self.lines[l].body.letters() == *letters
                        })
                    });
                    // If we found it:
                    if let Some(line) = end.map(|end| end - back) {
                        // Copy it.
                        return self.text[self.lines[line].start..self.lines[line].end()]
                            // and make it a text of its own.
                            .to_string();
                    }
                }
                // Write the line again.
                write(letters, *level, escape, underscore)
            });
            // Join them.
            let text = lines.collect::<Vec<_>>().join("\n");
            // If that looks right:
            if shows(&text, wanted) {
                // Use it.
                return Some(text);
            }
        }
        // Nothing looks right. Markdown can't write this.
        None
    }

    // Changes the saved text, and remembers how to undo that. With `more`, it
    // is undone together with the change before it.
    fn edit(&mut self, range: Range<usize>, new: String, cursor: usize, more: bool) {
        // What was selected before.
        let before = (self.anchor, self.head);
        // Take what is there now.
        let old = &self.text[range.clone()];
        // Count the letters at the start that stay the same,
        let same = old.chars().zip(new.chars()).take_while(|(a, b)| a == b);
        // and how long they are.
        let front: usize = same.map(|(letter, _)| letter.len_utf8()).sum();
        // Do the same from the end, without counting anything twice.
        let same = old[front..]
            // Take the letters,
            .chars()
            // from the last to the first,
            .rev()
            // next to those of the new text,
            .zip(new[front..].chars().rev())
            // for as long as they are the same.
            .take_while(|(a, b)| a == b);
        // See how long those are.
        let back: usize = same.map(|(letter, _)| letter.len_utf8()).sum();
        // Only what is between them has changed. Describe it:
        let mut change = Change {
            // where it starts,
            start: range.start + front,
            // what was there,
            old: old[front..old.len() - back].to_string(),
            // what comes there,
            new: new[front..new.len() - back].to_string(),
            // and what is selected before
            before,
            // and after it.
            after: (cursor, cursor),
        };
        // Join it with the change before it, if it belongs to that:
        if more && let Some(last) = self.undo.pop() {
            // find where the two start,
            let start = last.start.min(change.start);
            // and where they end, in the text as it is now.
            let end = (last.start + last.new.len()).max(change.start + change.old.len());
            // What was there before both of them:
            let old = self.text[start..last.start].to_string()
                // the text before the last change, what that took out,
                + &last.old
                // and the text after it.
                + &self.text[last.start + last.new.len()..end];
            // What is there after both of them:
            let new = self.text[start..change.start].to_string()
                // the text before this change, what this puts in,
                + &change.new
                // and the text after it.
                + &self.text[change.start + change.old.len()..end];
            // Make the change to the text itself.
            self.replace(change.start..change.start + change.old.len(), &change.new);
            // Describe both as one.
            change = Change {
                // It starts here,
                start,
                // with this text before,
                old,
                // and this text now.
                new,
                // Undoing goes back to the first of the two,
                before: last.before,
                // and doing it again goes to the last.
                after: change.after,
            };
        } else {
            // If it is on its own, make the change to the text.
            self.replace(change.start..change.start + change.old.len(), &change.new);
        }
        // Remember it.
        self.undo.push(change);
        // There is nothing left to do again.
        self.redo.clear();
        // Put the cursor in its place,
        self.head = cursor;
        // with nothing selected.
        self.anchor = cursor;
    }

    // Notes what is selected after the last change, for doing it again.
    fn remember_selection(&mut self) {
        // If there is a last change:
        if let Some(change) = self.undo.last_mut() {
            // Note both ends.
            change.after = (self.anchor, self.head);
        }
    }

    // Changes the saved text, and reads only the lines around the change again.
    fn replace(&mut self, range: Range<usize>, new: &str) {
        // Count this change.
        self.edits += 1;
        // Find the lines that are touched.
        let (first, last) = self.around(self.line_at(range.start), self.line_at(range.end));
        // See where they start,
        let start = self.lines[first].start;
        // and where they end once the text has changed.
        let end = self.lines[last].end() - range.len() + new.len();
        // Change the text.
        self.text.replace_range(range.clone(), new);
        // Read the lines again.
        let mut lines = read(&self.text[start..end], self.symbols);
        // They start further on in the scene.
        lines.iter_mut().for_each(|line| line.start += start);
        // The lines after them have moved:
        for line in &mut self.lines[last + 1..] {
            // by the length of what came in, less what went out.
            line.start = line.start + new.len() - range.len();
        }
        // Put the new lines in place of the old ones.
        self.lines.splice(first..=last, lines);
    }
}

// The size of a line, and its letters with their look.
type Rich = (u8, Vec<(char, Look)>);

// Whether some Markdown shows exactly these lines. Spaces may look different, as
// nobody can see that.
fn shows(text: &str, wanted: &[Rich]) -> bool {
    // Read it.
    let lines = read(text, false);
    // There have to be as many lines,
    lines.len() == wanted.len()
        // and for each one:
        && lines.iter().zip(wanted).all(|(line, (level, letters))| {
            // take its letters.
            let shown = line.body.letters();
            // It has to be the same size,
            line.body.level == *level
                // have as many letters,
                && shown.len() == letters.len()
                // and each has to be the same, with the same look.
                && shown.iter().zip(letters).all(|(a, b)| a == b || (a.0 == b.0 && a.0.is_whitespace()))
        })
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // Starts a story from text with a | where the cursor is. With two of them,
    // everything between them is selected.
    fn story(text: &str) -> Story {
        // Find the places.
        let places: Vec<usize> = text
            // Find the lines that mark the cursor,
            .match_indices('|')
            // with their numbers,
            .enumerate()
            // without counting the marks before each,
            .map(|(n, (at, _))| at - n)
            // and put them in a list.
            .collect();
        // Start with the text itself.
        let mut story = Story::new(text.replace('|', ""));
        // The selection starts at the first one,
        story.anchor = places[0];
        // and ends at the last one.
        story.head = places[places.len() - 1];
        // Hand it back.
        story
    }

    // Writes a story down in the same way. A place next to hidden symbols can
    // be written in two ways, so this always uses the first.
    fn told(story: &Story) -> String {
        // Start with the saved text.
        let mut text = story.text.clone();
        // Find what is selected.
        let range = story.selection();
        // Put a | at the end of it.
        text.insert(story.source(range.end), '|');
        // If anything is selected:
        if !range.is_empty() {
            // Put one at the start too.
            text.insert(story.source(range.start), '|');
        }
        // Make sure that reading everything again gives the same lines:
        let again = read(&story.text, story.symbols);
        // there have to be as many,
        assert_eq!(again.len(), story.lines.len());
        // and for each one:
        for (a, b) in again.iter().zip(&story.lines) {
            // it has to be the same, in the same place.
            assert_eq!((a.start, &a.body), (b.start, &b.body));
        }
        // Hand back the text.
        text
    }

    // Does something to a story, checks the result, and that undo and redo work.
    fn check(from: &str, act: impl FnOnce(&mut Story), to: &str) {
        // Start the story.
        let mut story = story(from);
        // Do it.
        act(&mut story);
        // See that the result is right.
        assert_eq!(told(&story), told(&self::story(to)), "from {from}");
        // Take back everything.
        while story.undo() {}
        // The words should be as they were.
        assert_eq!(story.text, from.replace('|', ""), "undo from {from}");
        // Do everything again.
        while story.redo() {}
        // The result should be the same again.
        assert_eq!(told(&story), told(&self::story(to)), "redo from {from}");
    }

    // Types letters one at a time, like a person does.
    fn types(story: &mut Story, text: &str) {
        // Go through the letters:
        for letter in text.chars() {
            // and type each.
            story.insert(&letter.to_string());
        }
    }

    // The next function is a test.
    #[test]
    // Checks typing around hidden symbols.
    fn typing_keeps_the_look() {
        // Plain words stay plain.
        check("He |waited.", |s| types(s, "had "), "He had |waited.");
        // Letters after a bold word are bold,
        check("You **know|** it.", |s| types(s, "n"), "You **known|** it.");
        // and so are more words, as the symbols move along.
        check(
            // Start with this,
            "You **know|** it.",
            // do this,
            |s| types(s, " all of"),
            // and end with this.
            "You **know all of|** it.",
        );
        // Symbols that are typed work, and then the next letters are plain.
        check(
            // Start with this,
            "It was |",
            // do this,
            |s| types(s, "*unfair* now"),
            // and end with this.
            "It was *unfair* now|",
        );
        // So does a sign at the start of a line.
        check("|", |s| types(s, "## After"), "## After|");
        // Enter after a heading starts an ordinary line.
        check("# Shop|", |s| types(s, "\nHe"), "# Shop\nHe|");
        // Enter before it moves it down.
        check("|# Shop", |s| s.insert("\n"), "\n# |Shop");
        // Text that is selected is replaced.
        check(
            // Start with this,
            "You **|know|** it.",
            // do this,
            |s| types(s, "see"),
            // and end with this.
            "You **see|** it.",
        );
    }

    // The next function is a test.
    #[test]
    // Checks taking things out.
    fn deleting_leaves_no_symbols_behind() {
        // Going back into a bold word takes its last letter,
        check(
            // Start with this,
            "You **know|** it.",
            // do this,
            |s| s.delete(Step::Left),
            // and end with this.
            "You **kno|** it.",
        );
        // also from after its symbols.
        check(
            // Start with this,
            "You **know**| it.",
            // do this,
            |s| s.delete(Step::Left),
            // and end with this.
            "You **kno**| it.",
        );
        // Taking out the whole word takes its symbols too.
        check("You **|know|** it.", |s| s.delete(Step::Left), "You | it.");
        // Taking out half of it leaves the rest bold.
        check(
            // Start with this,
            "You **kn|ow** it|.",
            // do this,
            |s| s.delete(Step::Left),
            // and end with this.
            "You **kn|**.",
        );
        // The last letter takes the symbols with it.
        check("a *b|* c", |s| s.delete(Step::Left), "a | c");
        // Whole words go too.
        check(
            // Start with this,
            "She said **never again|**",
            // do this,
            |s| s.delete(Step::WordLeft),
            // and end with this.
            "She said **never** |",
        );
        // At the start of a heading, going back makes it ordinary.
        check("One\n\n## |Two", |s| s.delete(Step::Left), "One\n\n|Two");
        // An empty line before a heading can be taken out.
        check("One\n|\n## Two", |s| s.delete(Step::Right), "One\n## |Two");
        // Lines can be joined.
        check("One\n|*two*", |s| s.delete(Step::Left), "One|*two*");
        // A letter made of many parts goes in one step.
        check(
            // Start with this,
            "👩‍👩‍👧é|",
            // do this:
            |s| {
                // take out the accented letter,
                s.delete(Step::Left);
                // and then the whole family.
                s.delete(Step::Left)
            },
            // Nothing should be left.
            "|",
        );
    }

    // The next function is a test.
    #[test]
    // Checks the shortcuts for bold and italics.
    fn shortcuts_change_the_look() {
        // Bold,
        check(
            // Start with this,
            "You |know| it.",
            // do this,
            |s| s.format(Format::Bold),
            // and end with this.
            "You **|know|** it.",
        );
        // and plain again.
        check(
            // Start with this,
            "You **|know|** it.",
            // do this,
            |s| s.format(Format::Bold),
            // and end with this.
            "You |know| it.",
        );
        // Part of a word.
        check(
            // Start with this,
            "un|believ|able",
            // do this,
            |s| s.format(Format::Italic),
            // and end with this.
            "un*|believ|*able",
        );
        // Italics inside bold.
        check(
            // Start with this,
            "**one |two| three**",
            // do this,
            |s| s.format(Format::Italic),
            // and end with this.
            "**one *|two|* three**",
        );
        // Taking bold away from the middle.
        check(
            // Start with this,
            "**one |two| three**",
            // do this,
            |s| s.format(Format::Bold),
            // and end with this.
            "**one** |two| **three**",
        );
        // More than one paragraph.
        check(
            // Start with this,
            "|One.\n\nTwo.|",
            // do this,
            |s| s.format(Format::Italic),
            // and end with this.
            "*|One.*\n\n*Two.|*",
        );
        // Next to quotation marks.
        check(
            // Start with this,
            "“|No,|” she said.",
            // do this,
            |s| s.format(Format::Italic),
            // and end with this.
            "“*|No,|*” she said.",
        );
        // Typing after a shortcut, with spaces, and then going on in plain.
        check(
            // Start here,
            "She |",
            // and do this:
            |s| {
                // switch italics on,
                s.format(Format::Italic);
                // write,
                types(s, "really did");
                // switch them off,
                s.format(Format::Italic);
                // and write more.
                types(s, " it");
            },
            // Only the words between are italic.
            "She *really did* it|",
        );
    }

    // The next function is a test.
    #[test]
    // Checks the shortcuts for headings.
    fn shortcuts_make_headings() {
        // An ordinary line becomes one,
        check("The *Sh|op*", |s| s.set_level(1), "# The *Sh|op*");
        // changes size,
        check("# Shop|", |s| s.set_level(2), "## Shop|");
        // and becomes ordinary again.
        check("## Shop|", |s| s.set_level(0), "Shop|");
        // It works before there are any words.
        check(
            // Start with nothing,
            "|",
            // do this:
            |s| {
                // make a heading,
                s.set_level(1);
                // and write in it.
                types(s, "Shop")
            },
            // The sign should be there.
            "# Shop|",
        );
    }

    // The next function is a test.
    #[test]
    // Checks that the cursor never stops inside hidden symbols.
    fn the_cursor_skips_symbols() {
        // Start before a bold word.
        let mut story = story("a| **bé** c");
        // Go right six times, and note where we are:
        let mut places = Vec::new();
        // each time,
        for _ in 0..6 {
            // take one step,
            story.go_to(story.step(Step::Right), false);
            // and note the place.
            places.push(story.cursor().at);
        }
        // Every step moves by one letter, until the end.
        assert_eq!(places, [2, 3, 5, 6, 7, 7]);
        // Go back by whole words.
        story.go_to(story.step(Step::WordLeft), false);
        // We are at the start of the last word.
        assert_eq!(story.cursor().at, 6);
        // Double-clicking finds the bold word without its symbols.
        assert_eq!(story.words(story.word_at(Spot { line: 0, at: 3 })), "bé");
        // Copying keeps the symbols.
        story.select(Spot { line: 0, at: 0 }..Spot { line: 0, at: 5 });
        // So that it can be pasted somewhere else.
        assert_eq!(story.selected_markdown(), "a **bé**");
    }

    // The next function is a test.
    #[test]
    // Checks that showing the symbols changes nothing else.
    fn both_ways_of_writing_share_everything() {
        // Start in a bold word.
        let mut story = story("You **kn|ow** it.");
        // Write something.
        types(&mut story, "x");
        // Show the symbols.
        story.show_symbols(true);
        // The cursor is still in the same place.
        assert_eq!(told(&story), "You **knx|ow** it.");
        // All the symbols are there to edit.
        assert_eq!(story.lines()[0].body.shown, "You **knxow** it.");
        // Shortcuts work here too.
        story.select(Spot { line: 0, at: 0 }..Spot { line: 0, at: 3 });
        // Make the first word italic.
        story.format(Format::Italic);
        // See that it is.
        assert_eq!(story.text(), "*You* **knxow** it.");
        // Hide the symbols again.
        story.show_symbols(false);
        // Take back both changes,
        assert!(story.undo() && story.undo());
        // even though one was made in the other mode.
        assert_eq!(told(&story), "You **kn|ow** it.");
    }

    // The next function is a test.
    #[test]
    // Checks accents and other alphabets that are put together from parts.
    fn words_can_be_put_together() {
        // This is how é is typed in a bold word.
        check(
            // Start with this,
            "caf|",
            // do this:
            |s| {
                // make the next letters bold,
                s.format(Format::Bold);
                // type an accent,
                s.compose(None, "´");
                // then the letter under it,
                s.compose(None, "é");
                // and finish it.
                s.insert("é")
            },
            // There should be one letter, and it should be bold.
            "caf**é|**",
        );
    }

    // The next function is a test.
    #[test]
    // Does thousands of random things, to see that no word is ever lost.
    fn nothing_is_lost_by_accident() {
        // Start with a number that decides everything, so that it can be repeated.
        let mut seed = 7_u64;
        // A way to get the next number.
        let mut next = |below: usize| {
            // Mix the number up,
            seed = seed
                // Multiply it by a big number,
                .wrapping_mul(6364136223846793005)
                // and add another.
                .wrapping_add(1442695040888963407);
            // and use the best part of it.
            (seed >> 33) as usize % below
        };
        // Do this many times:
        for _ in 0..100 {
            // start with a scene that has everything in it,
            let from = "# The *Shop*\n\nYou **know** it, *Anna **said***.\nAnd “*no*”, é👩‍👧 5 * 3.\n\n## Then";
            // and make a story of it.
            let mut story = Story::new(from.to_string());
            // Then 30 times:
            for _ in 0..30 {
                // pick a line,
                let line = next(story.lines().len());
                // and a place in it,
                let shown = &story.lines()[line].body.shown;
                // which has to be between two whole letters,
                let mut places: Vec<usize> =
                    // Take the places between its letters.
                    shown.grapheme_indices(true).map(|(at, _)| at).collect();
                // or at the end.
                places.push(shown.len());
                // Take one of them.
                let spot = Spot {
                    // In that line,
                    line,
                    // at one of those places.
                    at: places[next(places.len())],
                };
                // Go there, and sometimes select what is on the way.
                story.go_to(spot, next(3) == 0);
                // Note what is selected, and what the page shows.
                let range = story.selection();
                // Everything before it,
                let before = story.words(Spot::default()..range.start);
                // and everything after it.
                let end = story.step(Step::End);
                // Together they are all that should stay.
                let after = story.words(range.end..end);
                // Note what is in the selection too.
                let inside = story.words(range.clone());
                // Do something:
                let now = match next(6) {
                    // type a letter,
                    0 => {
                        // Type it,
                        story.insert("x");
                        // and remember it.
                        "x".to_string()
                    }
                    // type a space,
                    1 if !before.ends_with('#') => {
                        // Type it,
                        story.insert(" ");
                        // and remember it.
                        " ".to_string()
                    }
                    // start a new line,
                    2 => {
                        // Type it,
                        story.insert("\n");
                        // and remember it.
                        "\n".to_string()
                    }
                    // make it bold,
                    3 => {
                        // Switch it,
                        story.format(Format::Bold);
                        // which leaves the words as they were.
                        inside
                    }
                    // make it italic,
                    4 => {
                        // Switch it,
                        story.format(Format::Italic);
                        // which leaves the words as they were.
                        inside
                    }
                    // or take it out, if anything is selected.
                    _ if !range.is_empty() => {
                        // Do it,
                        story.delete(Step::Left);
                        // which leaves nothing in its place.
                        String::new()
                    }
                    // Otherwise do nothing.
                    _ => inside,
                };
                // See what the page shows now.
                let all = story.words(Spot::default()..story.step(Step::End));
                // Every word should be there. Only symbols may have come out.
                let bare = |text: String| text.replace(['*', '_', '\\', '#'], "");
                // Compare the two.
                assert_eq!(
                    // The words now
                    bare(all),
                    // should be the ones before, the new one and the ones after.
                    bare(before + &now + &after),
                    // If not, show
                    "in {}",
                    // the whole text.
                    story.text()
                );
                // The lines should match the text too.
                told(&story);
            }
            // Take everything back.
            while story.undo() {}
            // The scene should be exactly as it was.
            assert_eq!(story.text(), from);
        }
    }

    // The next function is a test.
    #[test]
    // Checks scenes from Windows, where lines end in another way.
    fn keeps_windows_lines() {
        // Two lines from Windows.
        let text = "# One\r\nTwo *three*\r\nFour";
        // Open them.
        let mut story = Story::new(text.into());
        // Opening changes nothing.
        assert_eq!(story.text(), text);
        // The extra sign isn't shown.
        assert_eq!(story.lines()[0].body.shown, "One");
        // Go to the end of the first line,
        story.go_to(Spot { line: 0, at: 3 }, false);
        // and write there.
        story.insert("!");
        // The word is in its place, and every line still ends as it did.
        assert_eq!(story.text(), "# One!\r\nTwo *three*\r\nFour");
        // Go to the end of the second line,
        story.go_to(Spot { line: 1, at: 9 }, false);
        // and join it with the next one.
        story.delete(Step::Right);
        // No sign is left behind in the middle of the line.
        assert_eq!(story.text(), "# One!\r\nTwo *three*Four");
        // Take back both changes,
        while story.undo() {}
        // which brings back the file as it was.
        assert_eq!(story.text(), text);
    }

    // Finds words in a story and replaces them all.
    fn replaces(story: &mut Story, words: &str, new: &str) -> usize {
        // Find them.
        let parts = crate::find::tests::find(story.lines(), words, false);
        // Replace them, with the cursor after the first.
        story.replace_parts(&parts, new, 0);
        // Say how many there were.
        parts.len()
    }

    // The next function is a test.
    #[test]
    // Checks replacing words that look different.
    fn replacing_keeps_the_look() {
        // Each of these has a text, what to find, what to put there, and the result.
        for (from, words, new, to) in [
            // Plain words.
            ("I told her. Told her!", "told her", "saw", "I saw. saw!"),
            // Words in bold stay bold,
            ("I **told her** so", "told her", "saw", "I **saw** so"),
            // and so do the letters around them.
            ("*untold herbs*", "told her", "X", "*unXbs*"),
            // Words that are partly italic follow the first letter.
            ("I *told* her so", "told her", "saw him", "I *saw him* so"),
            // Headings stay headings.
            ("# Told her\n\nShe", "told her", "Saw", "# Saw\n\nShe"),
            // Nothing is left behind when words are taken out.
            ("I **told** her", "told", "", "I  her"),
            // Signs in the new words are only signs.
            ("xbx xbx", "b", "*", "x\\*x x\\*x"),
            // Symbols that weren't touched stay as they were.
            (
                // The text,
                "_one_ two\n__three__ two",
                // what to find,
                "two",
                // what to put there,
                "2",
                // and the result.
                "_one_ 2\n__three__ 2",
            ),
        ] {
            // Open the text.
            let mut story = Story::new(from.into());
            // Replace the words.
            replaces(&mut story, words, new);
            // See if it came out right.
            assert_eq!(story.text(), to, "{from}");
            // Take it back in one step.
            assert!(story.undo());
            // It is as it was.
            assert_eq!(story.text(), from);
            // There was nothing else to take back.
            assert!(!story.undo());
            // Do it again.
            assert!(story.redo());
            // It is right again.
            assert_eq!(story.text(), to);
        }
        // While the symbols are shown, they are ordinary letters.
        let mut story = Story::new("I *told* her".into());
        // Show them.
        story.show_symbols(true);
        // Replace one with its symbols.
        replaces(&mut story, "*told*", "**saw**");
        // The new symbols count.
        assert_eq!(story.text(), "I **saw** her");
    }

    // The next function is a test.
    #[test]
    // Checks where the cursor goes.
    fn the_cursor_goes_after_the_new_words() {
        // Open a line with the same word three times.
        let mut story = Story::new("one\n\nb b b end".into());
        // Find them.
        let parts = crate::find::tests::find(story.lines(), "b", false);
        // Replace all, with the cursor after the second.
        story.replace_parts(&parts, "new", 1);
        // Type something there.
        story.insert("!");
        // It is in the right place.
        assert_eq!(story.text(), "one\n\nnew new! new end");
        // With no such part, nothing happens.
        story.replace_parts(&[], "x", 0);
        // The text is the same.
        assert_eq!(story.text(), "one\n\nnew new! new end");
    }

    // The next function is a test.
    #[test]
    // Replaces words in thousands of made-up scenes, and checks everything around them.
    fn replacing_touches_nothing_else() {
        // Pieces to build scenes from.
        let bits = "her| |told|*|**|_|\n|\n\n|# |é|👩‍👩‍👧|\\|.";
        // Cut them apart.
        let bits: Vec<_> = bits.split('|').collect();
        // What to put in.
        let news = ["", "x", "saw him", "*", "# ", "her her", "_é_"];
        // A simple way to pick things, the same on every run.
        let mut seed = 7_u64;
        // Picks a number below this one.
        let mut pick = |most: usize| {
            // Mix the last number up,
            seed = seed
                // multiply it by a big number,
                .wrapping_mul(6364136223846793005)
                // add another,
                .wrapping_add(1442695040888963407);
            // and use its best part.
            (seed >> 33) as usize % most
        };
        // Some looks can't be written in Markdown. Count those.
        let mut odd = 0;
        // Do this many times:
        for _ in 0..20_000 {
            // Build a scene.
            let text: String = (0..pick(16) + 1).map(|_| bits[pick(bits.len())]).collect();
            // Choose what to put in it,
            let new = news[pick(news.len())];
            // and whether to show the symbols.
            let symbols = pick(4) == 0;
            // Open it.
            let mut story = Story::new(text.clone());
            // Show them, or not.
            story.show_symbols(symbols);
            // Work out the words that should be there after.
            let words = story
                // take its lines,
                .lines()
                // Go through them,
                .iter()
                // and put the new words in each.
                .map(|line| line.body.shown.replace("her", new));
            // Put those lines together.
            let words = words.collect::<Vec<_>>().join("\n");
            // Replace.
            let count = replaces(&mut story, "her", new);
            // With hidden symbols, exactly those words are there.
            if !symbols {
                // Put the shown lines together.
                let shown: Vec<_> = story
                    // take its lines,
                    .lines()
                    // Go through them,
                    .iter()
                    // take the words of each,
                    .map(|line| line.body.shown.as_str())
                    // and gather them.
                    .collect();
                // They are the same, apart from the odd ones.
                odd += usize::from(shown.join("\n") != words);
            } else {
                // With shown ones, the text itself is.
                assert_eq!(story.text(), words, "{text:?} with {new:?}");
            }
            // If something was replaced:
            if count > 0 && new != "her" {
                // take it back,
                assert!(story.undo());
            }
            // and the text is exactly as it was.
            assert_eq!(story.text(), text);
        }
        // That is very rare, even in scenes as strange as these.
        assert!(odd <= 10, "{odd} came out differently");
    }
}
