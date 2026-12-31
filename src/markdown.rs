//! Finds the bold, italics and headings in a scene, so that the page can show
//! them without their symbols. The scene itself stays plain Markdown.

// Borrow these from Rust itself: a start and an end, and sharing without copying.
use std::{ops::Range, rc::Rc};

// Borrow the Markdown reader.
use markdown::{Constructs, ParseOptions, mdast::Node, to_mdast};

/// How a letter looks.
// Let it be copied, compared, printed and started plain.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
// What it can be:
pub struct Look {
    // bold,
    pub bold: bool,
    // italic,
    pub italic: bool,
    /// or a Markdown symbol, which only shows when the writer asks for it.
    pub symbol: bool,
}

/// Some letters next to each other that look the same.
// Let it be copied, compared and printed.
#[derive(Clone, PartialEq, Eq, Debug)]
// What we know about them:
pub struct Piece {
    /// Where they are in the line as it is saved.
    pub source: Range<usize>,
    /// Where they start in the line as it is shown.
    pub shown: usize,
    /// How they look.
    pub look: Look,
}

/// What a line has in it. A paragraph is one long line.
// Let it be compared, printed and started empty.
#[derive(PartialEq, Eq, Debug, Default)]
// What we know about it:
pub struct Body {
    /// 1 for a heading, 2 or more for a subheading, 0 for the story.
    pub level: u8,
    /// The words as they are shown.
    pub shown: String,
    /// The same words, piece by piece.
    pub pieces: Vec<Piece>,
    /// How long the line is when it is saved, with its symbols.
    pub len: usize,
}

/// A line, and where it is.
// Let it be copied and printed.
#[derive(Clone, Debug)]
// What we know about it:
pub struct Line {
    /// Where it starts in the scene.
    pub start: usize,
    /// What it has in it. Shared, so that unchanged lines are easy to spot.
    pub body: Rc<Body>,
}

// What a line can tell us.
impl Line {
    /// Where it ends in the scene.
    pub fn end(&self) -> usize {
        // Its start and its length together.
        self.start + self.body.len
    }
}

// What the inside of a line can tell us.
impl Body {
    /// Turns a place in the saved line into a place in the shown one.
    pub fn to_shown(&self, source: usize) -> usize {
        // Go through the pieces:
        for piece in &self.pieces {
            // If the place is before this piece, it is in hidden symbols:
            if source < piece.source.start {
                // Use the place where the piece starts.
                return piece.shown;
            }
            // If it is inside this piece:
            if source <= piece.source.end {
                // Count from where the piece starts.
                return piece.shown + source - piece.source.start;
            }
        }
        // It is after everything, so use the end.
        self.shown.len()
    }

    /// Turns a place in the shown line into a place in the saved one. Where
    /// symbols are hidden it stays with the letter on the left, so that more
    /// letters typed after a bold word are bold too.
    pub fn to_source(&self, shown: usize) -> usize {
        // Go through the pieces,
        self.pieces
            // one at a time,
            .iter()
            // to find the first one that reaches this place,
            .find(|piece| shown <= piece.shown + piece.source.len())
            // and use the end of the line if there isn't one.
            .map_or(self.len, |piece| piece.source.start + shown - piece.shown)
    }

    /// Like `to_source`, but picks the place where typing gives this look.
    pub fn to_source_with(&self, shown: usize, look: Look) -> usize {
        // Where we normally go.
        let usual = self.to_source(shown);
        // The end of the hidden symbols after that:
        let after = self
            // look through the pieces,
            .pieces
            // one at a time,
            .iter()
            // for the last one that starts at this place,
            .rfind(|piece| piece.shown == shown && piece.source.start >= usual)
            // and take its start.
            .map(|piece| piece.source.start);
        // If no piece starts here, there may still be symbols at the end:
        let after = after.unwrap_or(match shown == self.shown.len() {
            // they are only there after the last letter,
            true => self.len,
            // and anywhere else there is only one place.
            false => usual,
        });
        // See which of the two has this look:
        match self.look_at(usual) != look && self.look_at(after) == look {
            // the one after the symbols,
            true => after,
            // or the usual one.
            false => usual,
        }
    }

    /// How a letter would look if it was typed at this place in the saved line.
    pub fn look_at(&self, source: usize) -> Look {
        // Go through the pieces,
        self.pieces
            // one at a time,
            .iter()
            // to find the one with this place in it or at its edge,
            .find(|piece| piece.source.start <= source && source <= piece.source.end)
            // and take its look. Anywhere else is plain.
            .map_or(Look::default(), |piece| piece.look)
    }

    /// The letters that are shown, each with its look.
    pub fn letters(&self) -> Vec<(char, Look)> {
        // Go through the pieces,
        self.pieces
            // one at a time,
            .iter()
            // and take the letters of each one:
            .flat_map(|piece| {
                // find its words,
                self.shown[piece.shown..piece.shown + piece.source.len()]
                    // letter by letter,
                    .chars()
                    // and put its look with each.
                    .map(|letter| (letter, piece.look))
            })
            // Gather them in a list.
            .collect()
    }
}

/// The words of a text, without the symbols.
pub fn plain(text: &str) -> String {
    // Read it with the symbols hidden.
    let lines = read(text, false);
    // Take what each line shows,
    let shown: Vec<_> = lines.iter().map(|line| line.body.shown.as_str()).collect();
    // and put them back together.
    shown.join("\n")
}

/// Reads some whole lines. With `symbols` on, the symbols are shown too.
pub fn read(text: &str, symbols: bool) -> Vec<Line> {
    // Start with every letter plain, and shown.
    let mut looks = vec![(Look::default(), false); text.len()];
    // Start with no headings.
    let mut headings = Vec::new();
    // Read the Markdown. This can't fail for the parts we use.
    if let Ok(tree) = to_mdast(text, &options()) {
        // Mark everything that it found.
        mark(&tree, text, &mut looks, &mut headings);
    }
    // Take the text as numbers, to look for signs in it.
    let bytes = text.as_bytes();
    // Start at the beginning.
    let mut i = 0;
    // Until the last letter but one:
    while i + 1 < bytes.len() {
        // A backslash before a sign means that the sign is only a sign:
        if bytes[i] == b'\\' && b"*_#\\".contains(&bytes[i + 1]) {
            // so hide the backslash,
            looks[i].1 = true;
            // and don't look at the sign.
            i += 1;
        }
        // Go to the next letter.
        i += 1;
    }

    // Start with no lines.
    let mut lines = Vec::new();
    // The first one starts at the beginning.
    let mut start = 0;
    // Take the text line by line:
    for line in text.split('\n') {
        // See whether it is a heading.
        let heading = headings
            // Look through the headings,
            .iter()
            // for one that starts in this line.
            .find(|(at, _)| (start..=start + line.len()).contains(at));
        // Make what is in the line:
        let mut body = Body {
            // how big a heading it is, if it is one,
            level: heading.map_or(0, |(_, level)| *level),
            // how long it is,
            len: line.len(),
            // and nothing else yet.
            ..Body::default()
        };
        // Take it letter by letter:
        for (at, letter) in line.char_indices() {
            // Lines from Windows end in a sign that nobody should see:
            if letter == '\r' && at + 1 == line.len() {
                // leave it out. It stays in the saved text.
                continue;
            }
            // See how it looks, and whether it is a symbol.
            let (look, symbol) = looks[start + at];
            // If it is a symbol that we shouldn't show:
            if symbol && !symbols {
                // Leave it out.
                continue;
            }
            // Say that it is a symbol, if it is.
            let look = Look { symbol, ..look };
            // Find where the letter ends.
            let end = at + letter.len_utf8();
            // Look at the piece before it:
            match body.pieces.last_mut() {
                // if it looks the same and is right before it, make it longer,
                Some(last) if last.look == look && last.source.end == at => last.source.end = end,
                // and if not, start a new piece:
                _ => body.pieces.push(Piece {
                    // with this letter,
                    source: at..end,
                    // at the end of what is shown so far,
                    shown: body.shown.len(),
                    // with its look.
                    look,
                }),
            }
            // Show the letter.
            body.shown.push(letter);
        }
        // Add the line to the list:
        lines.push(Line {
            // where it starts,
            start,
            // and what is in it, ready to be shared.
            body: Rc::new(body),
        });
        // The next one starts after the line break.
        start += line.len() + 1;
    }
    // Hand back the lines.
    lines
}

// Goes through what the Markdown reader found, and marks it.
fn mark(
    // One thing that it found.
    node: &Node,
    // The text it is in.
    text: &str,
    // The look of every letter, and whether it is a symbol.
    looks: &mut [(Look, bool)],
    // Where the headings are, and how big.
    headings: &mut Vec<(usize, u8)>,
    // It gives back nothing.
) {
    // See where it is.
    let place = node.position().map(|p| p.start.offset..p.end.offset);
    // If we know that:
    if let Some(place) = place {
        // See what it is:
        match node {
            // bold has two symbols on each side,
            Node::Strong(_) => {
                // so make it all bold,
                looks[place.clone()]
                    // Go through these letters,
                    .iter_mut()
                    // and make each bold.
                    .for_each(|(look, _)| look.bold = true);
                // and mark the symbols.
                hide(looks, place, 2);
            }
            // italics have one on each side,
            Node::Emphasis(_) => {
                // so make it all italic,
                looks[place.clone()]
                    // Go through these letters,
                    .iter_mut()
                    // and make each italic.
                    .for_each(|(look, _)| look.italic = true);
                // and mark the symbols.
                hide(looks, place, 1);
            }
            // and a heading has them at the start:
            Node::Heading(heading) => {
                // Find the end of its line.
                let end = text[place.start..]
                    // Find the line break,
                    .find('\n')
                    // or use the end of the text.
                    .map_or(text.len(), |n| place.start + n);
                // Count its signs.
                let signs = heading.depth as usize;
                // Its words start after the signs and one space.
                let start = place.start + signs + 1;
                // If there is no space yet, it is only a sign:
                if start > end {
                    // so leave it alone.
                    return;
                }
                // Find the last thing in it.
                let last = heading.children.last().and_then(|child| child.position());
                // The words go up to there. If there are none yet, they end where they start.
                let words = start..last.map_or(end, |last| last.end.offset);
                // Remember the heading.
                headings.push((place.start, heading.depth));
                // Mark the symbols before the words.
                looks[place.start..words.start]
                    // Go through these letters,
                    .iter_mut()
                    // and say that each is a symbol.
                    .for_each(|look| look.1 = true);
                // Signs after the words are symbols too, but spaces aren't:
                if text[words.end..end].contains('#') {
                    // mark them.
                    looks[words.end..end]
                        // Go through these letters,
                        .iter_mut()
                        // and say that each is a symbol.
                        .for_each(|look| look.1 = true);
                }
            }
            // Nothing else has symbols.
            _ => {}
        }
    }
    // Go through everything inside it:
    for child in node.children().into_iter().flatten() {
        // and mark that too.
        mark(child, text, looks, headings);
    }
}

// Marks the symbols on both sides of something.
fn hide(looks: &mut [(Look, bool)], place: Range<usize>, count: usize) {
    // Mark the ones before it.
    looks[place.start..place.start + count]
        // Go through these letters,
        .iter_mut()
        // and say that each is a symbol.
        .for_each(|look| look.1 = true);
    // Mark the ones after it.
    looks[place.end - count..place.end]
        // Go through these letters,
        .iter_mut()
        // and say that each is a symbol.
        .for_each(|look| look.1 = true);
}

// Chooses which parts of Markdown we use. The rest is left as ordinary text.
fn options() -> ParseOptions {
    // Start with the usual choices, but:
    ParseOptions {
        // from everything that Markdown can do,
        constructs: Constructs {
            // use bold and italics,
            attention: true,
            // headings that start with #,
            heading_atx: true,
            // and backslashes that turn a symbol into a sign.
            character_escape: true,
            // Leave out links in angle brackets,
            autolink: false,
            // quotes,
            block_quote: false,
            // letters written as codes,
            character_reference: false,
            // three kinds of computer code,
            code_indented: false,
            // which novels
            code_fenced: false,
            // don't have,
            code_text: false,
            // link addresses,
            definition: false,
            // forced line breaks
            hard_break_escape: false,
            // of both kinds,
            hard_break_trailing: false,
            // headings made by underlining,
            heading_setext: false,
            // web page code
            html_flow: false,
            // of both kinds,
            html_text: false,
            // pictures,
            label_start_image: false,
            // links
            label_start_link: false,
            // and their ends,
            label_end: false,
            // lists,
            list_item: false,
            // and lines across the page.
            thematic_break: false,
            // Everything else is off already.
            ..Constructs::default()
        },
        // Leave the other choices as they are.
        ..ParseOptions::default()
    }
}

/// Writes a line as Markdown. `escape` keeps signs as signs, and `underscore`
/// uses `_` for italics, for the few places where `*` would be misread.
pub fn write(letters: &[(char, Look)], level: u8, escape: bool, underscore: bool) -> String {
    // Copy the letters, as some spaces may change.
    let mut letters = letters.to_vec();
    // Start at the beginning.
    let mut i = 0;
    // Until the end:
    while i < letters.len() {
        // Find where the spaces from here end.
        let end = letters[i..].iter().position(|(c, _)| !c.is_whitespace());
        // If they go on to the end of the line, use that.
        let end = end.map_or(letters.len(), |n| i + n);
        // Look at the letter before them,
        let before = i.checked_sub(1).map_or(Look::default(), |n| letters[n].1);
        // and the one after them.
        let after = letters.get(end).map_or(Look::default(), |letter| letter.1);
        // Symbols can't be next to a space on the inside, so for each space:
        for (_, look) in &mut letters[i..end] {
            // make it bold only between bold words,
            look.bold = before.bold && after.bold;
            // and italic only between italic ones.
            look.italic = before.italic && after.italic;
        }
        // Go on after the next letter.
        i = end + 1;
    }

    // Start with the symbols for a heading, if it is one.
    let mut text = "#".repeat(level.into());
    // If there are any:
    if level > 0 {
        // Put a space after them.
        text.push(' ');
    }
    // The symbol for italics.
    let italic = if underscore { "_" } else { "*" };
    // What is switched on at the moment, in order.
    let mut on: Vec<&str> = Vec::new();
    // Take the letters one by one:
    for (i, (letter, look)) in letters.iter().enumerate() {
        // A way to tell whether a symbol is wanted for a letter.
        let wants = |look: &Look, symbol: &str| {
            // For the bold symbol,
            if symbol == "**" {
                // look at bold,
                look.bold
            } else {
                // and for the other,
                look.italic
            }
        };
        // While something is on that this letter doesn't want:
        while on.iter().any(|symbol| !wants(look, symbol)) {
            // Switch off the last one, by writing its symbol again.
            text.push_str(on.pop().unwrap_or_default());
        }
        // See how far something goes on from here.
        let lasts = |symbol: &str| {
            // look at italic.
            letters[i..]
                // Take the letters from here,
                .iter()
                // one by one,
                .take_while(|l| wants(&l.1, symbol))
                // for as long as they look like this,
                .count()
        };
        // Put the two symbols in order:
        let mut new = ["**", italic];
        // the one that goes on for longer has to be on the outside.
        new.sort_by_key(|symbol| std::cmp::Reverse(lasts(symbol)));
        // Take them one by one:
        for symbol in new {
            // If the letter wants it and it isn't on:
            if wants(look, symbol) && !on.contains(&symbol) {
                // Write it,
                text.push_str(symbol);
                // and remember that it is on.
                on.push(symbol);
            }
        }
        // See if there are only spaces before it, where # would make a heading.
        let first = letters[..i]
            // Go through them,
            .iter()
            // and check that each is a space.
            .all(|(letter, _)| letter.is_whitespace());
        // See if there are only signs and spaces from here on, which headings leave out.
        let last = || {
            // Go through the rest of the letters.
            let mut rest = letters[i..].iter();
            // They are all signs or spaces.
            rest.all(|(letter, _)| *letter == '#' || letter.is_whitespace())
        };
        // If the letter could be read as a symbol:
        if escape && (matches!(letter, '*' | '_' | '\\') || (*letter == '#' && (first || last()))) {
            // Put a backslash before it.
            text.push('\\');
        }
        // Write the letter.
        text.push(*letter);
    }
    // At the end, switch off everything that is still on:
    while let Some(symbol) = on.pop() {
        // write its symbol again.
        text.push_str(symbol);
    }
    // Hand back the line.
    text
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // Shows a line with <b> and <i> around what is bold and italic.
    fn shows(text: &str) -> String {
        // Read the text, and take its lines:
        let lines = read(text, false);
        // Describe each line:
        let lines = lines.iter().map(|line| {
            // start with how big a heading it is,
            let mut out = if line.body.level > 0 {
                // write its size and a line,
                format!("{}|", line.body.level)
            } else {
                // or nothing.
                String::new()
            };
            // and for each piece:
            for piece in &line.body.pieces {
                // find its words,
                let words = &line.body.shown[piece.shown..piece.shown + piece.source.len()];
                // which should be the same in the saved text,
                assert_eq!(words, &text[line.start..][piece.source.clone()]);
                // and write them with their look.
                out += &match (piece.look.bold, piece.look.italic) {
                    // Both,
                    (true, true) => format!("<bi>{words}</>"),
                    // bold,
                    (true, false) => format!("<b>{words}</>"),
                    // italic,
                    (false, true) => format!("<i>{words}</>"),
                    // or plain.
                    (false, false) => words.to_string(),
                };
            }
            // Hand back the description.
            out
        });
        // Join them all.
        lines.collect::<Vec<_>>().join("\n")
    }

    // The next function is a test.
    #[test]
    // Checks what is found, and that its symbols are hidden.
    fn symbols_are_hidden() {
        // Try each of these:
        for (text, expected) in [
            // plain words,
            ("He waited.", "He waited."),
            // bold,
            ("You **know** it.", "You <b>know</> it."),
            // italics in both ways,
            (
                // This is the Markdown,
                "She *asked* and _asked_.",
                // and this is what it should show.
                "She <i>asked</> and <i>asked</>.",
            ),
            // both at once,
            (
                // This is the Markdown,
                "***Now*** or **never *ever* again**",
                // and this is what it should show.
                "<bi>Now</> or <b>never </><bi>ever</><b> again</>",
            ),
            // headings,
            (
                // This is the Markdown,
                "# The Shop\n## After *the* tram\nHe",
                // and this is what it should show.
                "1|The Shop\n2|After <i>the</> tram\nHe",
            ),
            // headings with symbols at the end,
            ("# The Shop #", "1|The Shop"),
            // a heading that has no words yet,
            ("# ", "1|"),
            // other alphabets, accents and emoji,
            (
                // This is the Markdown,
                "Аня *сказала* «нет» 👩‍👩‍👧 **é**ß",
                // and this is what it should show.
                "Аня <i>сказала</> «нет» 👩‍👩‍👧 <b>é</>ß",
            ),
            // signs that aren't finished or aren't symbols,
            (
                // This is the Markdown,
                "*unfair, 5 * 3, snake_case_name, #1, #",
                // and this is what it should show.
                "*unfair, 5 * 3, snake_case_name, #1, #",
            ),
            // signs with a backslash,
            (
                // This is the Markdown,
                r"\*not\* \# a \_symbol\_ C:\dir",
                // and this is what it should show.
                r"*not* # a _symbol_ C:\dir",
            ),
            // parts of Markdown that we don't use,
            (
                // This is the Markdown,
                "- one\n1. two\n> three\n---\n    four `*five*` <b>",
                // and this is what it should show.
                "- one\n1. two\n> three\n---\n    four `<i>five</>` <b>",
            ),
            // a line under another one doesn't make it a heading,
            ("Title\n===\n\n***", "Title\n===\n\n***"),
            // and nothing at all.
            ("", ""),
        ] {
            // See that it is right.
            assert_eq!(shows(text), expected, "{text}");
        }
    }

    // The next function is a test.
    #[test]
    // Checks that writing a line gives back what was read.
    fn lines_can_be_written_again() {
        // Try each of these:
        for text in [
            // Bold,
            "You **know** it.",
            // bold and italic together,
            "***Now** or* never",
            // a heading with italics,
            "## A *small* one",
            // italics inside bold,
            "**a *b* c**",
            // and bold next to italics.
            "**one two** *three*",
        ] {
            // Read it.
            let line = &read(text, false)[0];
            // Write it.
            assert_eq!(
                // Take the line apart and write it again.
                write(&line.body.letters(), line.body.level, false, false),
                // It should be the same as before.
                text
            );
        }
    }

    // The next function is a test.
    #[test]
    // Checks that symbols can be shown, and places are found among them.
    fn symbols_can_be_shown() {
        // Read a line with its symbols.
        let line = &read("You **know**", true)[0];
        // Everything is there.
        assert_eq!(line.body.shown, "You **know**");
        // Read it without them.
        let line = &read("You **know**", false)[0];
        // The end is inside the bold word,
        assert_eq!(line.body.to_source(8), 10);
        // or after it, for plain letters.
        assert_eq!(line.body.to_source_with(8, Look::default()), 12);
        // Every place in the symbols is shown in the same place.
        assert_eq!([10, 11, 12].map(|at| line.body.to_shown(at)), [8, 8, 8]);
    }

    // The next function is a test.
    #[test]
    // Checks the words without their symbols.
    fn takes_the_symbols_away() {
        // Headings, italics and bold lose theirs.
        assert_eq!(
            // Take the symbols out of this,
            plain("# One\nIt was *not* **him**."),
            // and only the words should be left.
            "One\nIt was not him."
        );
        // A sign that is only a sign stays.
        assert_eq!(plain("5 * 3 \\* 2"), "5 * 3 * 2");
    }
}
