//! The box that the story is written in. It draws each paragraph itself, so
//! that headings can have their own font and size, and symbols can be hidden.

// Borrow these from Rust itself:
use std::{
    // a value that can be changed while it is shared,
    cell::Cell,
    // a start and an end,
    ops::Range,
    // sharing without copying,
    rc::Rc,
    // and time.
    time::Duration,
};

// Borrow the toolkit that draws the app, and its scrollbar.
use gpui_kit::{
    // The scrollbar has two parts: what we see, and what it moves.
    base::{Scrollbar, ScrollbarHandle},
    // What the Edit menu can ask for. Every text box shares these, so that the
    // menu works in all of them.
    component::input::{Copy, Cut, Paste, Redo, SelectAll, ShowCharacterPalette, Undo},
    // The everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow our own code:
use crate::{
    // the finding of words,
    find::Finder,
    // what is in a line,
    markdown::Body,
    // the text and the cursor,
    story::{Format, Spot, Step, Story},
    // and our colours.
    style::*,
};

// Everything that keys can do in this box.
gpui_kit::actions!(
    // They all belong to “story”.
    story,
    [
        // Moving the cursor,
        Left,
        // One letter to the right.
        Right,
        // One row up.
        Up,
        // One row down.
        Down,
        // One word back.
        WordLeft,
        // One word on.
        WordRight,
        // To the start of the row.
        RowStart,
        // To the end of the row.
        RowEnd,
        // To the start of the scene.
        Top,
        // To the end of the scene.
        Bottom,
        // moving it and selecting what is on the way,
        SelectLeft,
        // Select one letter on.
        SelectRight,
        // Select one row up.
        SelectUp,
        // Select one row down.
        SelectDown,
        // Select one word back.
        SelectWordLeft,
        // Select one word on.
        SelectWordRight,
        // up to the ends of rows and of the scene,
        SelectRowStart,
        // Select up to the end of the row.
        SelectRowEnd,
        // Select back to the start of the scene.
        SelectTop,
        // Select up to the end of the scene.
        SelectBottom,
        // taking things out,
        Backspace,
        // Take out the next letter.
        Delete,
        // Take out the word before.
        DeleteWordLeft,
        // Take out the next word.
        DeleteWordRight,
        // Start a new line.
        Enter,
        // how the words look,
        Bold,
        // Make words italic.
        Italic,
        // Make the biggest heading.
        Heading1,
        // Make the second heading.
        Heading2,
        // Make the smallest heading.
        Heading3,
        // Go back to normal text.
        NormalText,
        // and the small menu with all of those.
        FormatMenu,
        // Close the format menu.
        CloseMenu
    ]
);

// How tall a row of the story is.
const ROW: f32 = 29.;
// How many rows stay free below the cursor while writing.
const FREE_ROWS: f32 = 4.;
// How long the cursor stays on, and then off.
const BLINK: Duration = Duration::from_millis(500);
// How wide the format menu is.
const MENU_WIDTH: f32 = 230.;
// How tall it is.
const MENU_HEIGHT: f32 = 233.;

// Something to choose in the format menu.
// Let it be copied.
#[derive(Clone, Copy)]
// The choices:
enum Choice {
    // bold or italic,
    Look(Format),
    // or the size of a heading, where 0 is normal text.
    Level(u8),
}

// The rows of the format menu: a name for our tests, a sign, what it says, the
// keys that do the same, and what it does.
const CHOICES: [(&str, &str, &str, &str, Choice); 6] = [
    // Bold,
    (
        // its name for our tests,
        "format-bold",
        // its sign,
        "B",
        // what it says,
        "Bold",
        // its keys,
        "⌘ B",
        // and what it does.
        Choice::Look(Format::Bold),
    ),
    // italic,
    (
        // its name for our tests,
        "format-italic",
        // its sign,
        "I",
        // what it says,
        "Italic",
        // its keys,
        "⌘ I",
        // and what it does.
        Choice::Look(Format::Italic),
    ),
    // the three headings,
    ("format-1", "H1", "Heading 1", "⌘ 1", Choice::Level(1)),
    // from big
    ("format-2", "H2", "Heading 2", "⌘ 2", Choice::Level(2)),
    // to small,
    ("format-3", "H3", "Heading 3", "⌘ 3", Choice::Level(3)),
    // and back to normal.
    ("format-0", "¶", "Normal text", "⌘ 0", Choice::Level(0)),
];

/// Says which keys do what in this box.
pub fn bind_keys(cx: &mut App) {
    // They only work while the cursor is in it.
    let here = Some("Story");
    // Set all of them:
    cx.bind_keys([
        // arrows move by a letter or a row,
        KeyBinding::new("left", Left, here),
        // One letter to the right.
        KeyBinding::new("right", Right, here),
        // One row up.
        KeyBinding::new("up", Up, here),
        // One row down.
        KeyBinding::new("down", Down, here),
        // with Option by a word,
        KeyBinding::new("alt-left", WordLeft, here),
        // One word on.
        KeyBinding::new("alt-right", WordRight, here),
        // with Cmd as far as they can,
        KeyBinding::new("cmd-left", RowStart, here),
        // To the end of the row.
        KeyBinding::new("cmd-right", RowEnd, here),
        // To the start of the scene.
        KeyBinding::new("cmd-up", Top, here),
        // To the end of the scene.
        KeyBinding::new("cmd-down", Bottom, here),
        // and with Shift they select.
        KeyBinding::new("shift-left", SelectLeft, here),
        // Select one letter on.
        KeyBinding::new("shift-right", SelectRight, here),
        // Select one row up.
        KeyBinding::new("shift-up", SelectUp, here),
        // Select one row down.
        KeyBinding::new("shift-down", SelectDown, here),
        // Select one word back.
        KeyBinding::new("alt-shift-left", SelectWordLeft, here),
        // Select one word on.
        KeyBinding::new("alt-shift-right", SelectWordRight, here),
        // Select back to the start of the row.
        KeyBinding::new("cmd-shift-left", SelectRowStart, here),
        // Select up to the end of the row.
        KeyBinding::new("cmd-shift-right", SelectRowEnd, here),
        // Select back to the start of the scene.
        KeyBinding::new("cmd-shift-up", SelectTop, here),
        // Select up to the end of the scene.
        KeyBinding::new("cmd-shift-down", SelectBottom, here),
        // Select everything.
        KeyBinding::new("cmd-a", SelectAll, here),
        // These take things out,
        KeyBinding::new("backspace", Backspace, here),
        // Take out the next letter.
        KeyBinding::new("delete", Delete, here),
        // Take out the word before.
        KeyBinding::new("alt-backspace", DeleteWordLeft, here),
        // Take out the next word.
        KeyBinding::new("alt-delete", DeleteWordRight, here),
        // and this starts a new line.
        KeyBinding::new("enter", Enter, here),
        // These move text around,
        KeyBinding::new("cmd-c", Copy, here),
        // Copy and take out.
        KeyBinding::new("cmd-x", Cut, here),
        // Put in what was copied.
        KeyBinding::new("cmd-v", Paste, here),
        // Take back the last change.
        KeyBinding::new("cmd-z", Undo, here),
        // Do it again.
        KeyBinding::new("cmd-shift-z", Redo, here),
        // Show the Mac's window with emoji.
        KeyBinding::new("ctrl-cmd-space", ShowCharacterPalette, here),
        // these change how words look,
        KeyBinding::new("cmd-b", Bold, here),
        // Make words italic.
        KeyBinding::new("cmd-i", Italic, here),
        // Make the biggest heading.
        KeyBinding::new("cmd-1", Heading1, here),
        // Make the second heading.
        KeyBinding::new("cmd-2", Heading2, here),
        // Make the smallest heading.
        KeyBinding::new("cmd-3", Heading3, here),
        // Go back to normal text.
        KeyBinding::new("cmd-0", NormalText, here),
        // and these open and close the menu with all of them.
        KeyBinding::new("cmd-/", FormatMenu, here),
        // Close the format menu.
        KeyBinding::new("escape", CloseMenu, here),
    ]);
}

// A paragraph that is ready to be drawn.
struct Laid {
    // What is in it, to see whether it has changed.
    body: Rc<Body>,
    // Its letters, each with a place.
    text: WrappedLine,
    // Where each of its rows starts.
    rows: Vec<usize>,
    // How tall a row is.
    row_height: Pixels,
    // How far down in the scene it is.
    top: Pixels,
    // Whether it is faded, as another paragraph is being written.
    faded: bool,
    // The found words in it that the writer is at.
    here: Option<Range<usize>>,
}

// What is being looked for in the story.
struct Search {
    // What finds the words, and knows every place where they are.
    finder: Finder,
    // Where to look from.
    from: Spot,
    // The one the writer is at, by its number.
    current: Option<usize>,
    // Whether the page follows that one, and not the cursor.
    leads: bool,
}

// How far the story is scrolled, shared with the scrollbar.
// Let it be shared, and start at the top.
#[derive(Clone, Default)]
// It is a small box with the numbers in it.
struct Scroll(Rc<Cell<Scrolled>>);

// The numbers that a scrollbar needs.
// Let them be copied, and start at nothing.
#[derive(Clone, Copy, Default)]
// What they are:
struct Scrolled {
    // how far the story is scrolled,
    by: Pixels,
    // how tall all of it is, with the space after the end,
    height: Pixels,
    // and where the box is on the page.
    bounds: Bounds<Pixels>,
}

// What we do with them.
impl Scroll {
    // How far the story is scrolled.
    fn by(&self) -> Pixels {
        // Look in the box.
        self.0.get().by
    }

    // Scrolls to somewhere else.
    fn set(&self, by: Pixels) {
        // Change that number, and keep the others.
        self.0.set(Scrolled { by, ..self.0.get() });
    }
}

// What the scrollbar does with them.
impl ScrollbarHandle for Scroll {
    // Where the box is on the page.
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        // Look in the box.
        self.0.get().bounds
    }

    // Where the story starts, which is above the box after scrolling down.
    fn offset(&self) -> Point<Pixels> {
        // So it is a number below zero.
        point(px(0.), -self.by())
    }

    // Someone dragged the scrollbar.
    fn set_offset(&self, offset: Point<Pixels>) {
        // Scroll to there.
        self.set(-offset.y);
    }

    // How big the whole story is.
    fn content_size(&self) -> Size<Pixels> {
        // Take the numbers.
        let all = self.0.get();
        // It is as wide as the box, but it can be taller.
        size(all.bounds.size.width, all.height)
    }
}

// What a paragraph can tell us.
impl Search {
    // Every place with the words.
    fn found(&self) -> &[Range<Spot>] {
        // The finder knows them.
        self.finder.found()
    }

    // The number of the first place after where we look from. If there is none,
    // it is the number of places.
    fn after(&self) -> usize {
        // The places are in order, so skip those before it.
        self.found().partition_point(|part| part.start < self.from)
    }
}

// What a prepared paragraph can tell.
impl Laid {
    // How tall it is.
    fn height(&self) -> Pixels {
        // Every row is as tall as the others.
        self.row_height * self.rows.len() as f32
    }

    // Finds the row that a place is in.
    fn row(&self, at: usize) -> usize {
        // Count the rows that start before it. The last of them is the one.
        self.rows.partition_point(|start| *start <= at).max(1) - 1
    }

    // How far a place is from the start of the whole paragraph, before it was
    // broken into rows.
    fn along(&self, at: usize) -> Pixels {
        // The toolkit knows that.
        self.text.unwrapped_layout.x_for_index(at)
    }

    // Finds where a row starts and ends.
    fn row_range(&self, row: usize) -> Range<usize> {
        // It ends where the next one starts, or at the end of the paragraph.
        self.rows[row]
            // up to
            ..self
                // the start of a row,
                .rows
                // the one after this,
                .get(row + 1)
                // if there is one,
                .copied()
                // or the end of the paragraph.
                .unwrap_or(self.body.shown.len())
    }

    // How far from the left a row starts. Only headings are in the centre.
    fn indent(&self, row: usize, width: Pixels) -> Pixels {
        // Find the row's ends.
        let range = self.row_range(row);
        // It depends on what this is:
        match self.body.level {
            // the story starts on the left,
            0 => px(0.),
            // and a heading has as much space on both sides.
            _ => (width - (self.along(range.end) - self.along(range.start))) / 2.,
        }
    }

    // Finds how far from the left a place is.
    fn x(&self, at: usize, width: Pixels) -> Pixels {
        // Find its row.
        let row = self.row(at);
        // Count from where the row starts.
        self.indent(row, width) + self.along(at) - self.along(self.rows[row])
    }

    // Finds the place in a row that is closest to a point.
    fn closest(&self, row: usize, x: Pixels, width: Pixels) -> usize {
        // Find the row's ends.
        let range = self.row_range(row);
        // Turn the point into a distance from the start of the paragraph.
        let along = x - self.indent(row, width) + self.along(range.start);
        // Ask the toolkit for the closest letter.
        let at = self.text.unwrapped_layout.closest_index_for_x(along);
        // The end of a row belongs to the next one, so stop before the space there:
        let end = match row + 1 < self.rows.len() {
            // find where that last letter starts,
            true => {
                // Start from the end of the row,
                range.end
                    // and take off, from its words,
                    - self.body.shown[range.clone()]
                        // of all the letters,
                        .chars()
                        // the last one,
                        .next_back()
                        // as long as it is.
                        .map_or(0, char::len_utf8)
            }
            // or use the end of the paragraph.
            false => range.end,
        };
        // Stay inside the row.
        at.clamp(range.start, end.max(range.start))
    }
}

/// The box that the story is written in.
pub struct Editor {
    /// The text and the cursor.
    story: Story,
    // Lets it have the keyboard.
    focus: FocusHandle,
    // The paragraphs, ready to be drawn.
    laid: Vec<Laid>,
    // Whether they have the colours of light mode.
    light: bool,
    // Where the box is on the page.
    bounds: Bounds<Pixels>,
    // How far the story is scrolled.
    scroll: Scroll,
    // The cursor has moved, so it should be brought into view.
    follow: bool,
    // And then some rows stay free below it, which the mouse doesn't need.
    roomy: bool,
    // Typewriter mode is on: the cursor's row stays in the middle of the window.
    typewriter: bool,
    // Except after scrolling or clicking, until the next key.
    held: bool,
    // Whether the blinking cursor can be seen right now.
    lit: bool,
    // What makes it blink.
    blinking: Option<Task<()>>,
    // The row that is chosen in the format menu, if the menu is open.
    menu: Option<usize>,
    // How far from the left the cursor wants to be while going up and down.
    goal: Option<Pixels>,
    // The mouse button is held down, so moving selects.
    dragging: bool,
    // What is being looked for, while the Find bar is open.
    search: Option<Search>,
}

// What it tells the page: the text has changed.
pub struct Edited;

// Let the box tell the page about that.
impl EventEmitter<Edited> for Editor {}

// Let others give it the keyboard.
impl Focusable for Editor {
    // Hands over the thing that holds the keyboard.
    fn focus_handle(&self, _: &App) -> FocusHandle {
        // It can be shared.
        self.focus.clone()
    }
}

// What the box can do.
impl Editor {
    /// Makes a box with this text in it.
    pub fn new(text: String, cx: &mut Context<Self>) -> Self {
        // Make a new one with:
        Self {
            // the text,
            story: Story::new(text),
            // something to hold the keyboard,
            focus: cx.focus_handle(),
            // nothing ready to be drawn yet,
            laid: Vec::new(),
            // in the colours of now,
            light: is_light(),
            // no place on the page yet,
            bounds: Bounds::default(),
            // not scrolled,
            scroll: Scroll::default(),
            // but going to where the cursor is,
            follow: true,
            // with some rows free below it,
            roomy: true,
            // in the usual mode,
            typewriter: false,
            // following the cursor,
            held: false,
            // which can be seen,
            lit: true,
            // and doesn't blink yet,
            blinking: None,
            // the menu closed,
            menu: None,
            // no place to aim for,
            goal: None,
            // no mouse button held down,
            dragging: false,
            // and nothing to look for.
            search: None,
        }
    }

    /// The text and the cursor.
    pub fn story(&self) -> &Story {
        // Hand them over.
        &self.story
    }

    /// Shows or hides the Markdown symbols.
    pub fn show_symbols(&mut self, symbols: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Tell the story.
        self.story.show_symbols(symbols);
        // Show it.
        self.moved(window, cx);
        // Other words are shown now, so look again.
        self.search_again();
    }

    /// Turns typewriter mode on or off.
    pub fn set_typewriter(&mut self, on: bool, cx: &mut Context<Self>) {
        // Remember it.
        self.typewriter = on;
        // Go to the cursor.
        self.held = false;
        // Also in the usual mode,
        self.follow = true;
        // with some rows free below it.
        self.roomy = true;
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// How far down in the window the story starts, which can be above it.
    pub fn text_top(&self) -> Pixels {
        // Take off what was scrolled.
        self.bounds.top() - self.scroll.by()
    }

    /// The scrollbar, for the page to put at its own edge.
    pub fn scrollbar(&self) -> Scrollbar {
        // It shares the numbers with the story,
        Scrollbar::vertical(&self.scroll)
            // but it goes where the page puts it, and not beside the text.
            .viewport_from_layout()
    }

    /// Scrolls by hand.
    pub fn scroll_by(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        // Move the story by as much.
        self.scroll
            // by what the mouse or trackpad says.
            .set(self.scroll.by() - event.delta.pixel_delta(px(ROW)).y);
        // Stay there in typewriter mode, until the next key.
        self.held = true;
        // The menu would be in the wrong place, so close it.
        self.menu = None;
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Changes the story, and tells the page if the text is different.
    fn change(
        // This object, which we may change.
        &mut self,
        // What to do with the story.
        change: impl FnOnce(&mut Story),
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Count the changes so far.
        let before = self.story.edits();
        // Make the change.
        change(&mut self.story);
        // Forget where the cursor wanted to be.
        self.goal = None;
        // If the text is really different:
        if self.story.edits() != before {
            // Tell the page.
            cx.emit(Edited);
        }
        // Show it.
        self.moved(window, cx);
        // If the text is different and something is being looked for:
        if self.story.edits() != before {
            // Look again.
            self.search_again();
        }
    }

    /// Looks for words, and goes to the first ones after the cursor.
    pub fn search(&mut self, words: &str, match_case: bool, cx: &mut Context<Self>) {
        // Look from where the last search was,
        let from = match &self.search {
            // if there is one,
            Some(search) => search.from,
            // or from the cursor, or the start of what is selected.
            None => self.story.selection().start,
        };
        // Remember what to look for:
        self.search = Some(Search {
            // the words, and whether capitals matter,
            finder: Finder::new(words, match_case),
            // and where to start.
            from,
            // Nothing is found yet, so we are at none of it,
            current: None,
            // but the page will follow it.
            leads: true,
        });
        // Look for them.
        self.search_again();
        // Show where they are.
        self.show_found(cx);
    }

    /// Stops looking. With `select`, the words we are at are selected.
    pub fn stop_search(&mut self, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Take what was looked for, or stop if there was nothing.
        let Some(search) = self.search.take() else {
            // There is nothing to do.
            return;
        };
        // If we are at one of the places, and asked to go there:
        if select && let Some(here) = search.current {
            // Select it.
            self.story.select(search.found()[here].clone());
            // Forget where the cursor wanted to be.
            self.goal = None;
        }
        // Show it.
        self.moved(window, cx);
    }

    /// Which of the found places we are at, counted from 1, and how many there are.
    pub fn found(&self) -> Option<(usize, usize)> {
        // Take the search,
        let search = self.search.as_ref()?;
        // and count.
        Some((search.current? + 1, search.found().len()))
    }

    /// Looks from the cursor, so that the next place is the first one after it.
    /// With `back`, what is selected is skipped the other way.
    pub fn look_from_cursor(&mut self, back: bool) {
        // Take what is selected, or the cursor.
        let selected = self.story.selection();
        // If something is being looked for:
        if let Some(search) = &mut self.search {
            // Look from its start or its end,
            search.from = if back { selected.start } else { selected.end };
            // and not from the place we were at.
            search.leads = false;
        }
    }

    /// Goes to the next place, or back to the one before. After the last comes the first.
    pub fn go_to_found(&mut self, back: bool, cx: &mut Context<Self>) {
        // Take the search, and where we are in it:
        let Some((search, here)) = self.search.as_mut().and_then(|search| {
            // the number of the place,
            let here = search.current?;
            // with the search.
            Some((search, here))
        }) else {
            // If nothing was found, there is nowhere to go.
            return;
        };
        // Count the places.
        let count = search.found().len();
        // Choose the next one:
        let next = match (search.leads, back) {
            // the one after this,
            (true, false) => here + 1,
            // the one before, which is the same as nearly all the way round,
            (true, true) => here + count - 1,
            // or, if the cursor was moved since, the first one after the cursor,
            (false, false) => search.after(),
            // or the last one before it.
            (false, true) => search.after() + count - 1,
        };
        // Go round at the ends.
        let next = next % count;
        // We are there now,
        search.current = Some(next);
        // so look from there from now on,
        search.from = search.found()[next].start;
        // and let the page follow it.
        search.leads = true;
        // Show it.
        self.show_found(cx);
    }

    /// Puts other words in place of the ones we are at, or of all of them.
    /// Hands back whether anything was replaced.
    pub fn replace_found(
        // This object, which we may change.
        &mut self,
        // The new words.
        new: &str,
        // Whether to replace all of them.
        all: bool,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back yes or no.
    ) -> bool {
        // Take the search, and where we are in it:
        let Some((search, here)) = self.search.as_ref().and_then(|search| {
            // the number of the place,
            let here = search.current?;
            // with the search.
            Some((search, here))
        }) else {
            // If nothing was found, there is nothing to replace.
            return false;
        };
        // Choose what to replace:
        let (parts, cursor) = match all {
            // everything, with the cursor after the one we are at,
            true => (search.found().to_vec(), here),
            // or only that one.
            false => (vec![search.found()[here].clone()], 0),
        };
        // Do it, as one change.
        self.change(|story| story.replace_parts(&parts, new, cursor), window, cx);
        // Go on to the next place.
        self.show_found(cx);
        // Something was replaced.
        true
    }

    /// Takes back the last change.
    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Tell the story:
        self.change(
            // do it, and never mind if there is nothing to do.
            |story| {
                // Take it back.
                story.undo();
            },
            // The page needs these to show it.
            window,
            // This is the last of them.
            cx,
        );
    }

    /// Does the last change again.
    pub fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Tell the story:
        self.change(
            // do it, and never mind if there is nothing to do.
            |story| {
                // Do it again.
                story.redo();
            },
            // The page needs these to show it.
            window,
            // This is the last of them.
            cx,
        );
    }

    // Finds the words again, after the text or the search changed.
    fn search_again(&mut self) {
        // If something is being looked for:
        if let Some(search) = &mut self.search {
            // Find every place.
            search.finder.look(self.story.lines());
            // Count them.
            let count = search.found().len();
            // Be at the first one after where we look from, or at none if there are none.
            search.current = (count > 0).then(|| search.after() % count);
        }
    }

    // Brings the place we are at into view.
    fn show_found(&mut self, cx: &mut Context<Self>) {
        // If something is being looked for:
        if let Some(search) = &mut self.search {
            // Let the page follow it, if there is any.
            search.leads = search.current.is_some();
            // Bring it into view,
            self.follow = search.leads;
            // and in typewriter mode to the middle.
            self.held = false;
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // The place we are at, if the page should follow it.
    fn leading(&self) -> Option<Range<Spot>> {
        // Take the search, if it leads.
        let search = self.search.as_ref().filter(|search| search.leads)?;
        // Take the place we are at.
        Some(search.found()[search.current?].clone())
    }

    // Shows where the cursor is now.
    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Bring it into view,
        self.follow = true;
        // with some rows free below it.
        self.roomy = true;
        // In typewriter mode, back to the middle.
        self.held = false;
        // If something is being looked for:
        if let Some(search) = &mut self.search {
            // Look from the cursor from now on,
            search.from = self.story.cursor();
            // and let the page follow the cursor.
            search.leads = false;
        }
        // Close the format menu.
        self.menu = None;
        // Show the cursor, and start blinking from there.
        self.blink(window, cx);
        // Tell the Mac, so that it knows where to show accents and suggestions.
        window.notify_text_input_changed(&self.focus);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Shows where the cursor is after using the mouse.
    fn pointed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Show it.
        self.moved(window, cx);
        // In typewriter mode, the text shouldn't move away from under the mouse,
        self.held = true;
        // unless the mouse was dragged past the edge.
        self.follow = !self.typewriter || self.dragging;
        // For the same reason, a click near the bottom edge doesn't make room below it.
        self.roomy = false;
    }

    // Shows the cursor, and makes it blink from now on.
    fn blink(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // It can be seen at first.
        self.lit = true;
        // Start a job beside everything else. This stops the last one.
        self.blinking = Some(cx.spawn_in(window, async move |editor, cx| {
            // Do this again and again:
            loop {
                // wait a little,
                cx.background_executor().timer(BLINK).await;
                // then, in the box:
                let going = editor.update_in(cx, |editor, window, cx| {
                    // See if it still has the keyboard.
                    let going = editor.focus.is_focused(window);
                    // If it does:
                    if going {
                        // Switch the cursor, but leave it on behind other apps.
                        editor.lit = !editor.lit || !window.is_window_active();
                        // Ask for this to be drawn again.
                        cx.notify();
                    } else {
                        // If not, stop blinking.
                        editor.blinking = None;
                    }
                    // Say whether to go on.
                    going
                });
                // If the box is gone, or doesn't have the keyboard:
                if !going.unwrap_or(false) {
                    // Stop.
                    break;
                }
            }
        }));
    }

    // Opens the format menu, or closes it.
    fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        // Start with the first row, if it was closed.
        self.menu = match self.menu {
            // It was closed, so open it.
            None => Some(0),
            // It was open, so close it.
            Some(_) => None,
        };
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Does what was chosen in the format menu.
    fn choose(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Keep the keyboard, so that the writing can go on.
        self.focus.focus(window, cx);
        // Change the story. This closes the menu too.
        self.change(
            // It depends on what was chosen:
            |story| match CHOICES[row].4 {
                // Bold or italic,
                Choice::Look(format) => story.format(format),
                // or the size of a heading.
                Choice::Level(level) => story.set_level(level),
            },
            // This needs the window,
            window,
            // and the app.
            cx,
        );
    }

    // Moves the cursor by a step.
    fn step(&mut self, step: Step, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Find what is selected.
        let range = self.story.selection();
        // Find where to go:
        let to = match step {
            // with something selected, an arrow goes to that end of it,
            Step::Left if !select && !range.is_empty() => range.start,
            // or to the other end,
            Step::Right if !select && !range.is_empty() => range.end,
            // and anything else is a step from the cursor.
            _ => self.story.step(step),
        };
        // Go there.
        self.story.go_to(to, select);
        // Forget where the cursor wanted to be.
        self.goal = None;
        // Show it.
        self.moved(window, cx);
    }

    // Moves the cursor up or down by one row.
    fn step_row(&mut self, down: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        // If the format menu is open:
        if let Some(row) = &mut self.menu {
            // Count its rows.
            let rows = CHOICES.len();
            // Choose the next one or the one before, and go round at the ends.
            *row = (*row + if down { 1 } else { rows - 1 }) % rows;
            // Ask for this to be drawn again.
            cx.notify();
            // Leave the cursor where it is.
            return;
        }
        // See where the cursor is.
        let from = self.story.cursor();
        // Find its paragraph, or stop if nothing has been drawn yet.
        let Some(laid) = self.laid.get(from.line) else {
            // There is nowhere to go.
            return;
        };
        // The width of the box.
        let width = self.bounds.size.width;
        // Aim for the same distance from the left as before.
        let goal = self.goal.unwrap_or_else(|| laid.x(from.at, width));
        // Find the row it is in.
        let row = laid.row(from.at);
        // Find where to go:
        let to = if down && row + 1 < laid.rows.len() {
            // the next row of the same paragraph,
            Some((from.line, row + 1))
        } else if down {
            // the first row of the next one, if there is one,
            (from.line + 1 < self.laid.len()).then_some((from.line + 1, 0))
        } else if row > 0 {
            // the row before in the same paragraph,
            Some((from.line, row - 1))
        } else {
            // or the last row of the paragraph before, if there is one.
            from.line
                // Go one line up, if there is one,
                .checked_sub(1)
                // and take its last row.
                .map(|line| (line, self.laid[line].rows.len() - 1))
        };
        // Turn that into a place:
        let to = match to {
            // the closest one in that row,
            Some((line, row)) => Spot {
                // That line,
                line,
                // and the closest letter in that row.
                at: self.laid[line].closest(row, goal, width),
            },
            // the end of the scene, if there is no row below,
            None if down => self.story.step(Step::End),
            // or its start, if there is no row above.
            None => Spot::default(),
        };
        // Go there.
        self.story.go_to(to, select);
        // Remember what we aimed for.
        self.goal = Some(goal);
        // Show it.
        self.moved(window, cx);
    }

    // Moves the cursor to one end of its row.
    fn step_edge(&mut self, end: bool, select: bool, window: &mut Window, cx: &mut Context<Self>) {
        // See where the cursor is.
        let from = self.story.cursor();
        // Find its paragraph, or stop if nothing has been drawn yet.
        let Some(laid) = self.laid.get(from.line) else {
            // There is nowhere to go.
            return;
        };
        // Look as far to that side as there is.
        let x = if end { px(1e6) } else { px(-1e6) };
        // Find the last place there.
        let at = laid.closest(laid.row(from.at), x, self.bounds.size.width);
        // Go there.
        self.story.go_to(Spot { at, ..from }, select);
        // Forget where the cursor wanted to be.
        self.goal = None;
        // Show it.
        self.moved(window, cx);
    }

    // Finds the place in the story under a point on the page.
    fn spot_at(&self, point: Point<Pixels>) -> Spot {
        // Count from the top left of the story.
        let y = point.y - self.text_top();
        // Find the last paragraph that starts above the point.
        let line = self.laid.partition_point(|laid| laid.top <= y).max(1) - 1;
        // Take it, or the start of the story if nothing has been drawn yet.
        let Some(laid) = self.laid.get(line) else {
            // Use the start of the scene.
            return Spot::default();
        };
        // Find the row under the point.
        let row = ((y - laid.top).max(px(0.)) / laid.row_height) as usize;
        // Stay inside the paragraph.
        let row = row.min(laid.rows.len() - 1);
        // Find the closest letter in it.
        Spot {
            // This paragraph,
            line,
            // and the closest letter to the point.
            at: laid.closest(row, point.x - self.bounds.left(), self.bounds.size.width),
        }
    }

    // Copies what is selected. False if nothing is.
    fn copy(&self, cx: &mut Context<Self>) -> bool {
        // If nothing is selected:
        if self.story.selection().is_empty() {
            // Leave what was copied before.
            return false;
        }
        // Copy it as Markdown, so that it can be pasted with its look.
        cx.write_to_clipboard(ClipboardItem::new_string(self.story.selected_markdown()));
        // Say that it worked.
        true
    }

    // Gets the paragraphs ready to be drawn, but only the ones that changed.
    fn lay_out(&mut self, bounds: Bounds<Pixels>, window: &mut Window) {
        // If the box has another width, every row can break somewhere else.
        // If light mode was switched, every colour is different:
        if bounds.size.width != self.bounds.size.width || self.light != is_light() {
            // so start again.
            self.laid.clear();
        }
        // Remember where the box is,
        self.bounds = bounds;
        // and which colours it has.
        self.light = is_light();
        // Take the lines of the story.
        let lines = self.story.lines();
        // Count the paragraphs at the start that are the same as before.
        let same = self
            // Take the paragraphs from before,
            .laid
            // one by one,
            .iter()
            // next to the lines as they are now,
            .zip(lines)
            // for as long as they are the same,
            .take_while(|(a, b)| Rc::ptr_eq(&a.body, &b.body))
            // and count them.
            .count();
        // Take the ones after them away.
        let mut old = self.laid.split_off(same);
        // Count the ones at the end that are the same,
        let pairs = old.iter().rev().zip(lines[same..].iter().rev());
        // starting from the last one.
        let back = pairs
            // Go on for as long as they are the same,
            .take_while(|(a, b)| Rc::ptr_eq(&a.body, &b.body))
            // and count them.
            .count();
        // Go through the ones between them:
        for line in &lines[same..lines.len() - back] {
            // and get them ready.
            self.laid
                // Its colour is worked out below.
                .push(lay_out(&line.body, false, None, bounds.size.width, window));
        }
        // Put the ones at the end back.
        self.laid.extend(old.drain(old.len() - back..));
        // Find the place that the writer is at, if words are being looked for.
        let here = self.search.as_ref().and_then(|search| {
            // Take it from the list.
            Some(search.found()[search.current?].clone())
        });
        // Find what is selected.
        let selected = self.story.selection();
        // Start at the top.
        let mut top = px(0.);
        // Go through all of them:
        for (line, laid) in self.laid.iter_mut().enumerate() {
            // in typewriter mode, only the paragraph being written is bright,
            let bright = (selected.start.line..=selected.end.line).contains(&line);
            // and the others are faded.
            // but while finding words, nothing is faded.
            let faded = self.typewriter && !bright && self.search.is_none();
            // See if the found words that we are at are in this one.
            let place = here.as_ref().filter(|part| part.start.line == line);
            // If so, see where.
            let place = place.map(|part| part.start.at..part.end.at);
            // If this one has the wrong colour:
            if laid.faded != faded || laid.here != place {
                // Get it ready again.
                *laid = lay_out(&laid.body, faded, place, bounds.size.width, window);
            }
            // It starts here,
            laid.top = top;
            // and the next one after it.
            top += laid.height();
        }

        // See how far it is scrolled now.
        let mut scroll = self.scroll.by();
        // Find the row of the cursor, or of the words that were found.
        let (y, height) = self.cursor_row();
        // See if the cursor should be brought into view.
        let follow = std::mem::take(&mut self.follow);
        // Find the middle of the window, counted from the top of the box.
        let middle = window.viewport_size().height / 2. - bounds.top();
        // In typewriter mode, unless the text is held:
        if self.typewriter && !self.held {
            // Put the cursor's row in the middle.
            scroll = y + height / 2. - middle;
        } else if follow && self.leading().is_some() {
            // If found words are out of sight:
            if y < scroll || y + height > scroll + bounds.size.height {
                // Put them in the middle of the box, so that the words around them show.
                scroll = y + (height - bounds.size.height) / 2.;
            }
        } else if follow {
            // If not, see how much should stay free below the cursor:
            let room = match self.roomy {
                // a few rows, but in a low box never more than puts it in the middle,
                true => px(FREE_ROWS * ROW).min((bounds.size.height - height) / 2.),
                // or nothing after using the mouse.
                false => px(0.),
            };
            // A box lower than one row has no room at all.
            let room = room.max(px(0.));
            // Scroll up if it is above the box, or down if it is too low.
            scroll = scroll.min(y).max(y + height + room - bounds.size.height);
        }
        // Find how far it can be scrolled:
        let (least, most) = match (self.typewriter, self.laid.first(), self.laid.last()) {
            // in typewriter mode, the first and the last row can go to the middle,
            (true, Some(first), Some(last)) => (
                // the first one here,
                first.row_height / 2. - middle,
                // and the last one here,
                top - last.row_height / 2. - middle,
            ),
            // and usually it stops at the start,
            (false, _, Some(last)) => (
                // which is here,
                px(0.),
                // and when the last row is in the middle of the box,
                (top - (last.row_height + bounds.size.height) / 2.)
                    // but never before that row can be seen,
                    .max(top - bounds.size.height)
                    // and a short scene stays where it is.
                    .max(px(0.)),
            ),
            // Without any rows there is nothing to scroll.
            _ => (px(0.), px(0.)),
        };
        // Remember all of it, in whole points so that the letters stay sharp:
        self.scroll.0.set(Scrolled {
            // how far it is scrolled,
            by: scroll.min(most).max(least).round(),
            // how tall it is, with the space that can be scrolled after the end,
            height: most + bounds.size.height,
            // and where the box is.
            bounds,
        });
    }

    // Finds how far down the cursor's row is, and how tall.
    fn cursor_row(&self) -> (Pixels, Pixels) {
        // Take the start of the found words if the page follows those, or the cursor.
        let spot = self
            // if the page follows them,
            .leading()
            // or else the cursor.
            .map_or(self.story.cursor(), |part| part.start);
        // Find its paragraph.
        let laid = &self.laid[spot.line];
        // Count the rows above it.
        (
            // The paragraph starts here, and its rows are all as tall,
            laid.top + laid.row_height * laid.row(spot.at) as f32,
            // and this is how tall.
            laid.row_height,
        )
    }

    // Colours the words that were found, where they can be seen.
    fn paint_found(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        // Take the search, or stop if there is none.
        let Some(search) = &self.search else {
            // There is nothing to colour.
            return;
        };
        // See how far down the story the box starts,
        let top = self.scroll.by();
        // and which line is the first in sight.
        let first = self
            // Skip the paragraphs
            .laid
            // that end above it.
            .partition_point(|laid| laid.top + laid.height() < top);
        // Skip the places above it.
        let skip = search
            // Look in the places,
            .found()
            // and pass the ones above it.
            .partition_point(|part| part.start.line < first);
        // Go through the rest:
        for (n, part) in search.found().iter().enumerate().skip(skip) {
            // Once they are below the box,
            if self.laid[part.start.line].top > top + bounds.size.height {
                // stop.
                break;
            }
            // Choose the colour: the place we are at is stronger.
            let shade = if search.current == Some(n) {
                // The strong one,
                FOUND_HERE
            } else {
                // or the soft one.
                FOUND
            };
            // Go through the rows it covers:
            for row in self.covered(part.clone()) {
                // Where words end just as a row does, nothing is left for the next row.
                if row.size.width == px(0.) {
                    // Skip that.
                    continue;
                }
                // make it a little lower than the row and a little wider than the words,
                let place = Bounds::new(
                    // starting here,
                    row.origin + point(px(-1.), px(2.)),
                    // and this big.
                    row.size + size(px(2.), px(-4.)),
                );
                // and colour it, with round corners.
                window.paint_quad(fill(place, color(shade)).corner_radii(px(3.)));
            }
        }
    }

    // Finds the places on the page that some words cover, one for each row.
    fn covered(&self, range: Range<Spot>) -> Vec<Bounds<Pixels>> {
        // The width of the box.
        let width = self.bounds.size.width;
        // Where the story starts on the page.
        let origin = point(self.bounds.left(), self.text_top());
        // Start with nothing.
        let mut all = Vec::new();
        // Go through the paragraphs:
        for (line, laid) in self
            // Take the paragraphs
            .laid
            // one by one,
            .iter()
            // with their numbers,
            .enumerate()
            // up to the last one that is covered,
            .take(range.end.line + 1)
            // but not the ones before the first.
            .skip(range.start.line)
        {
            // start at the place, if it is in this one,
            let from = if line == range.start.line {
                // It starts at that place,
                range.start.at
            } else {
                // or at the start of the paragraph.
                0
            };
            // and stop at the other, if it is in this one.
            let to = if line == range.end.line {
                // It ends at that place,
                range.end.at
            } else {
                // or at the end of the paragraph.
                laid.body.shown.len()
            };
            // Go through the rows with something in them:
            for row in laid.row(from)..=laid.row(to) {
                // find the row's ends,
                let ends = laid.row_range(row);
                // and the part that is covered.
                let (from, to) = (from.max(ends.start), to.min(ends.end));
                // Find where the row starts on the page.
                let left = laid.indent(row, width) - laid.along(ends.start);
                // Show a little bit of an empty line, so that it can be seen.
                let extra = if line < range.end.line && ends.end == laid.body.shown.len() {
                    // A little bit for the line break,
                    px(6.)
                } else {
                    // or nothing extra.
                    px(0.)
                };
                // Put it in the list:
                all.push(Bounds::new(
                    // where it starts,
                    origin
                        // moved from the start of the story,
                        + point(
                            // this far to the right,
                            left + laid.along(from),
                            // and this far down.
                            laid.top + laid.row_height * row as f32,
                        ),
                    // and how big it is.
                    size(laid.along(to) - laid.along(from) + extra, laid.row_height),
                ));
            }
        }
        // Hand back the list.
        all
    }

    // Turns a place in the story into the number that the Mac uses for it. It
    // counts all the shown words as one long text.
    fn to_mac(&self, spot: Spot) -> usize {
        // Take the words up to there,
        let words = self.story.words(Spot::default()..spot);
        // and count them the way the Mac does.
        words.encode_utf16().count()
    }

    // Turns a number from the Mac into a place in the story.
    fn place(&self, number: usize) -> Spot {
        // Start with the whole number.
        let mut left = number;
        // Go through the lines:
        for (line, content) in self.story.lines().iter().enumerate() {
            // and through the letters in each:
            for (at, letter) in content.body.shown.char_indices() {
                // When there is nothing left to count, this is the place.
                if left == 0 {
                    // Hand it back.
                    return Spot { line, at };
                }
                // Count the letter.
                left = left.saturating_sub(letter.len_utf16());
            }
            // The same at the end of the line:
            if left == 0 {
                // this is the place.
                return Spot {
                    // this line,
                    line,
                    // after its last letter.
                    at: content.body.shown.len(),
                };
            }
            // Count the line break.
            left -= 1;
        }
        // It is after everything, so use the end.
        self.story.step(Step::End)
    }

    // Turns two numbers from the Mac into places.
    fn places(&self, range: Range<usize>) -> Range<Spot> {
        // Turn both.
        self.place(range.start)..self.place(range.end)
    }
}

// Gets one paragraph ready to be drawn.
fn lay_out(
    // What is in it,
    body: &Rc<Body>,
    // whether it is faded,
    faded: bool,
    // the found words in it that the writer is at,
    here: Option<Range<usize>>,
    // how wide it can be,
    width: Pixels,
    // and the window it is for.
    window: &mut Window,
    // It gives back the paragraph.
) -> Laid {
    // Take the font of the page. The story and its headings use it too.
    let font = window.text_style().font();
    // Choose the size of the letters and of a row:
    let (size, row_height) = match body.level {
        // the biggest heading,
        1 => (px(26.), px(38.)),
        // the one under it,
        2 => (px(22.), px(34.)),
        // and everything else is as big as the story.
        _ => (px(20.), px(ROW)),
    };
    // Choose how heavy the letters are:
    let weight = match body.level {
        // normal for the story and the second heading,
        0 | 2 => FontWeight::NORMAL,
        // and a little bold for the other headings.
        _ => FontWeight::SEMIBOLD,
    };
    // Go through the pieces:
    let runs = body.pieces.iter().flat_map(|piece| {
        // start with the usual font,
        let mut font = font.clone();
        // and make it bold,
        font.weight = if piece.look.bold {
            // if it is bold,
            FontWeight::BOLD
        } else {
            // or as heavy as the rest,
            weight
        };
        // or italic. In the second heading it is the other way round, so that it stands out.
        let italic = piece.look.italic != (body.level == 2);
        // Set that.
        font.style = if italic {
            // Lean the letters,
            FontStyle::Italic
        } else {
            // or keep them straight.
            FontStyle::Normal
        };
        // Choose its colour:
        let usual = match (faded, piece.look.symbol) {
            // it is faded if another paragraph is being written,
            (true, _) => FADED,
            // quiet for symbols,
            (_, true) => TEXT_MUTED,
            // and the main colour for words.
            _ => TEXT,
        };
        // Find where the piece starts and ends.
        let (start, end) = (piece.shown, piece.shown + piece.source.len());
        // The found words have their own colour, so find where they are in it,
        let found = here.clone().unwrap_or(end..end);
        // or put them at its end if they are somewhere else.
        let (from, to) = (found.start.clamp(start, end), found.end.clamp(start, end));
        // Cut the piece there: before them, the words themselves, and after them.
        let parts = [
            // Before them, the usual colour,
            (from - start, usual),
            // then their own,
            (to - from, ON_FOUND),
            // and the usual one again.
            (end - to, usual),
        ];
        // Leave out the empty parts,
        let parts = parts.into_iter().filter(|(len, _)| *len > 0);
        // and describe the others:
        parts.map(move |(len, shade)| TextRun {
            // how long it is,
            len,
            // its font,
            font: font.clone(),
            // its colour,
            color: color(shade).into(),
            // and no lines or colours behind it.
            background_color: None,
            // Nothing under it,
            underline: None,
            // and nothing through it.
            strikethrough: None,
        })
    });
    // Gather them in a list.
    let runs: Vec<_> = runs.collect();
    // Ask the toolkit to break the words into rows.
    let text =
        // Take the window,
        window
            // and the part that knows about letters.
            .text_system()
            // Give it the words, their size, their look and the width.
            .shape_text(body.shown.clone().into(), size, &runs, Some(width), None);
    // Take the only line there is, or an empty one.
    let text = text
        // If it worked,
        .ok()
        // take the first line,
        .and_then(|lines| lines.into_iter().next())
        // or an empty one.
        .unwrap_or_default();
    // The first row starts at the beginning,
    let mut rows = vec![0];
    // and the others where the toolkit broke the line.
    rows.extend(
        // Take every place where a line breaks,
        text.wrap_boundaries
            // one by one,
            .iter()
            // and find the letter that comes after it.
            .map(|b| text.runs()[b.run_ix].glyphs[b.glyph_ix].index),
    );
    // Put it all together.
    Laid {
        // What is in it,
        body: body.clone(),
        // its letters,
        text,
        // its rows,
        rows,
        // how tall they are,
        row_height,
        // no place yet, as that comes later,
        top: px(0.),
        // whether it is faded,
        faded,
        // and the found words in it.
        here,
    }
}

// How the Mac types into the box. It is what makes accents, emoji and languages
// like Japanese work.
impl EntityInputHandler for Editor {
    // Reads some of the text.
    fn text_for_range(
        // This object, which we may change.
        &mut self,
        // Which part.
        range: Range<usize>,
        // Where to say which part we really gave.
        actual: &mut Option<Range<usize>>,
        // The window we are in, which we don't need.
        _: &mut Window,
        // The connection to the app, which we don't need either.
        _: &mut Context<Self>,
        // It gives back the text.
    ) -> Option<String> {
        // Find the places.
        let range = self.places(range);
        // Say which part this is.
        *actual = Some(self.to_mac(range.start)..self.to_mac(range.end));
        // Hand back the words.
        Some(self.story.words(range))
    }

    // Says what is selected.
    fn selected_text_range(
        // This object, which we may change.
        &mut self,
        // Something about selections that we don't need,
        _: bool,
        // the window, which we don't need,
        _: &mut Window,
        // and the app, which we don't need either.
        _: &mut Context<Self>,
        // It gives back the selection.
    ) -> Option<UTF16Selection> {
        // Find it.
        let range = self.story.selection();
        // Describe it:
        Some(UTF16Selection {
            // where it is,
            range: self.to_mac(range.start)..self.to_mac(range.end),
            // and whether the cursor is at its start.
            reversed: !range.is_empty() && self.story.cursor() == range.start,
        })
    }

    // Says which word is being put together.
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        // Find it, and turn both ends into numbers.
        self.story
            // Take the word, if there is one,
            .composing()
            // and turn its ends into numbers.
            .map(|range| self.to_mac(range.start)..self.to_mac(range.end))
    }

    // The word is finished as it is.
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        // End the change.
        self.story.settle();
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Types some text.
    fn replace_text_in_range(
        // This object, which we may change.
        &mut self,
        // Where, if the Mac chose a place.
        range: Option<Range<usize>>,
        // What to type.
        text: &str,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Find the place.
        let range = range.map(|range| self.places(range));
        // Change the story:
        self.change(
            // With the story:
            |story| {
                // if the Mac chose a place that isn't the word being put together,
                if let Some(range) = range
                    // and it is somewhere else,
                    && story.composing() != Some(range.clone())
                {
                    // select it.
                    story.select(range);
                }
                // Then type.
                story.insert(text);
            },
            // This needs the window,
            window,
            // and the app.
            cx,
        );
    }

    // Shows a word that is still being put together.
    fn replace_and_mark_text_in_range(
        // This object, which we may change.
        &mut self,
        // Where, if the Mac chose a place.
        range: Option<Range<usize>>,
        // What it looks like so far.
        text: &str,
        // Where the cursor is in it, which we don't need.
        _: Option<Range<usize>>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Find the place.
        let range = range.map(|range| self.places(range));
        // Put the word there.
        self.change(|story| story.compose(range, text), window, cx);
    }

    // Says where some text is on the page, so that the Mac can show a list next to it.
    fn bounds_for_range(
        // This object, which we may change.
        &mut self,
        // Which text.
        range: Range<usize>,
        // Where the box is, which we know already.
        _: Bounds<Pixels>,
        // The window we are in, which we don't need.
        _: &mut Window,
        // The connection to the app, which we don't need either.
        _: &mut Context<Self>,
        // It gives back the place.
    ) -> Option<Bounds<Pixels>> {
        // Use the first row that the text covers.
        self.covered(self.places(range)).first().copied()
    }

    // Says which letter is under a point.
    fn character_index_for_point(
        // This object, which we may change.
        &mut self,
        // The point on the page.
        point: Point<Pixels>,
        // The window, which we don't need,
        _: &mut Window,
        // and the app, which we don't need either.
        _: &mut Context<Self>,
        // It gives back the number of the letter.
    ) -> Option<usize> {
        // Find it, and turn it into a number.
        Some(self.to_mac(self.spot_at(point)))
    }
}

// How the box looks.
impl Render for Editor {
    // Draws this part of the page.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A shorter way to say what a key does.
        macro_rules! on {
            // It takes the page, the key's name, and what to do.
            ($root:expr, $($key:ident => |$box:ident, $window:ident, $cx:ident| $act:expr),* $(,)?) => {
                // Add them one after another.
                $root$(.on_action(cx.listener(|$box: &mut Self, _: &$key, $window, $cx| $act)))*
            };
        }
        // Start a box.
        let root = div()
            // Name it “story”.
            .id("story")
            // Let our tests find it.
            .test_support()
            // The keys above work in here.
            .key_context("Story")
            // Let it hold the keyboard.
            .track_focus(&self.focus)
            // Tell screen readers that it is a big box to write in,
            .role(Role::MultilineTextInput)
            // what it is for,
            .aria_label("Scene")
            // what to do when it is empty,
            .aria_placeholder("Begin…")
            // and what is in it.
            .aria_value(self.story.text().to_string())
            // Fill all the space there is.
            .size_full()
            // Leave a little space beside the text.
            .px(px(12.))
            // Show the pointer for text over it.
            .cursor(CursorStyle::IBeam)
            // When the mouse button goes down:
            .on_mouse_down(
                // It has to be the left one.
                MouseButton::Left,
                // Look at the click:
                cx.listener(|editor, event: &MouseDownEvent, window, cx| {
                    // Take the keyboard.
                    editor.focus.focus(window, cx);
                    // Find what is under the mouse.
                    let spot = editor.spot_at(event.position);
                    // It depends on how often it was clicked:
                    match event.click_count {
                        // once puts the cursor there, or selects up to there with Shift,
                        1 => editor.story.go_to(spot, event.modifiers.shift),
                        // twice selects the word,
                        2 => editor.story.select(editor.story.word_at(spot)),
                        // and three times selects the paragraph.
                        _ => {
                            // Find its end.
                            let end = editor.story.lines()[spot.line].body.shown.len();
                            // Select all of it.
                            editor
                                // In the story,
                                .story
                                // from its first letter to its last.
                                .select(Spot { at: 0, ..spot }..Spot { at: end, ..spot });
                        }
                    }
                    // Moving the mouse now selects.
                    editor.dragging = event.click_count == 1;
                    // Forget where the cursor wanted to be.
                    editor.goal = None;
                    // Show it.
                    editor.pointed(window, cx);
                    // Nothing else should take the keyboard.
                    window.prevent_default();
                }),
            )
            // When the button is let go, stop selecting,
            .on_mouse_up(
                // It has to be the left one.
                MouseButton::Left,
                // Remember that it is up.
                cx.listener(|editor, _, _, _| editor.dragging = false),
            )
            // also when that happens somewhere else.
            .on_mouse_up_out(
                // It has to be the left one.
                MouseButton::Left,
                // Remember that it is up.
                cx.listener(|editor, _, _, _| editor.dragging = false),
            )
            // When the writer scrolls:
            .on_scroll(cx.listener(|editor, event: &ScrollEvent, _, cx| {
                // Move the story by as much.
                editor.scroll_by(event, cx);
                // Let nothing else react to this.
                cx.stop_propagation();
            }));
        // Say what each key does:
        let story = on!(root,
            // moving,
            Left => |e, w, cx| e.step(Step::Left, false, w, cx),
            // One letter to the right.
            Right => |e, w, cx| e.step(Step::Right, false, w, cx),
            // One row up.
            Up => |e, w, cx| e.step_row(false, false, w, cx),
            // One row down.
            Down => |e, w, cx| e.step_row(true, false, w, cx),
            // One word back.
            WordLeft => |e, w, cx| e.step(Step::WordLeft, false, w, cx),
            // One word on.
            WordRight => |e, w, cx| e.step(Step::WordRight, false, w, cx),
            // To the start of the row.
            RowStart => |e, w, cx| e.step_edge(false, false, w, cx),
            // To the end of the row.
            RowEnd => |e, w, cx| e.step_edge(true, false, w, cx),
            // To the start of the scene.
            Top => |e, w, cx| e.step(Step::Start, false, w, cx),
            // To the end of the scene.
            Bottom => |e, w, cx| e.step(Step::End, false, w, cx),
            // selecting,
            SelectLeft => |e, w, cx| e.step(Step::Left, true, w, cx),
            // Select one letter on.
            SelectRight => |e, w, cx| e.step(Step::Right, true, w, cx),
            // Select one row up.
            SelectUp => |e, w, cx| e.step_row(false, true, w, cx),
            // Select one row down.
            SelectDown => |e, w, cx| e.step_row(true, true, w, cx),
            // Select one word back.
            SelectWordLeft => |e, w, cx| e.step(Step::WordLeft, true, w, cx),
            // Select one word on.
            SelectWordRight => |e, w, cx| e.step(Step::WordRight, true, w, cx),
            // Select back to the start of the row.
            SelectRowStart => |e, w, cx| e.step_edge(false, true, w, cx),
            // Select up to the end of the row.
            SelectRowEnd => |e, w, cx| e.step_edge(true, true, w, cx),
            // Select back to the start of the scene.
            SelectTop => |e, w, cx| e.step(Step::Start, true, w, cx),
            // Select up to the end of the scene.
            SelectBottom => |e, w, cx| e.step(Step::End, true, w, cx),
            // selecting everything,
            SelectAll => |e, w, cx| {
                // from the start to the end,
                e.story.select(Spot::default()..e.story.step(Step::End));
                // and showing it.
                e.moved(w, cx)
            },
            // Taking things out,
            Backspace => |e, w, cx| e.change(|s| s.delete(Step::Left), w, cx),
            // Take out the next letter.
            Delete => |e, w, cx| e.change(|s| s.delete(Step::Right), w, cx),
            // Take out the word before.
            DeleteWordLeft => |e, w, cx| e.change(|s| s.delete(Step::WordLeft), w, cx),
            // Take out the next word.
            DeleteWordRight => |e, w, cx| e.change(|s| s.delete(Step::WordRight), w, cx),
            // a new line,
            Enter => |e, w, cx| match e.menu {
                // or what is chosen, if the format menu is open,
                Some(row) => e.choose(row, w, cx),
                // and otherwise just the line,
                None => e.change(|s| s.insert("\n"), w, cx),
            },
            // copying,
            Copy => |e, _w, cx| { e.copy(cx); },
            // cutting,
            Cut => |e, w, cx| if e.copy(cx) { e.change(|s| s.delete(Step::Left), w, cx) },
            // pasting,
            Paste => |e, w, cx| if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                // with only one kind of line break,
                let text = text.replace("\r\n", "\n");
                // as a change of its own.
                e.change(|s| { s.settle(); s.insert(&text); s.settle() }, w, cx)
            },
            // taking back and doing again,
            Undo => |e, w, cx| e.change(|s| { s.undo(); }, w, cx),
            // Do it again.
            Redo => |e, w, cx| e.change(|s| { s.redo(); }, w, cx),
            // showing the Mac's window with emoji,
            ShowCharacterPalette => |_e, w, _cx| w.show_character_palette(),
            // how words look,
            Bold => |e, w, cx| e.change(|s| s.format(Format::Bold), w, cx),
            // Make words italic.
            Italic => |e, w, cx| e.change(|s| s.format(Format::Italic), w, cx),
            // Make the biggest heading.
            Heading1 => |e, w, cx| e.change(|s| s.set_level(1), w, cx),
            // Make the second heading.
            Heading2 => |e, w, cx| e.change(|s| s.set_level(2), w, cx),
            // Make the smallest heading.
            Heading3 => |e, w, cx| e.change(|s| s.set_level(3), w, cx),
            // Go back to normal text.
            NormalText => |e, w, cx| e.change(|s| s.set_level(0), w, cx),
            // and the menu with all of those.
            FormatMenu => |e, _w, cx| e.toggle_menu(cx),
            // Escape closes it,
            CloseMenu => |e, _w, cx| match e.menu {
                // if it is open,
                Some(_) => e.toggle_menu(cx),
                // and otherwise it is for someone else.
                None => cx.propagate(),
            },
        )
        // Put the words in it.
        .child(Words(cx.entity()));
        // Start a box for all of it.
        div()
            // Let things inside be placed from its corners.
            .relative()
            // Fill all the space there is.
            .size_full()
            // The story,
            .child(story)
            // and the format menu, if it is open.
            .children(self.format_menu(window, cx))
    }
}

// The format menu.
impl Editor {
    // Draws the menu next to the cursor, if it is open.
    fn format_menu(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // See which row is chosen, or draw nothing if the menu is closed.
        let chosen = self.menu?;
        // Find where the cursor is on the page.
        let cursor = self.story.cursor();
        // It is the first place that it covers.
        let place = *self.covered(cursor..cursor).first()?;
        // See if there is room for the menu under it.
        let under = place.bottom() + px(6. + MENU_HEIGHT) < window.viewport_size().height;
        // Choose which corner goes next to the cursor, and where:
        let (corner, y) = match under {
            // the top one, just under the row,
            true => (Anchor::TopLeft, place.bottom() + px(6.)),
            // or the bottom one, just above it.
            false => (Anchor::BottomLeft, place.top() - px(6.)),
        };
        // Go through the choices:
        let rows = CHOICES.iter().enumerate().map(|(n, choice)| {
            // take each one apart,
            let (id, sign, name, keys, _) = *choice;
            // and start a box.
            div()
                // Give it its name.
                .id(id)
                // Let our tests find it.
                .test_support()
                // Make it 36 points tall.
                .h(px(36.))
                // Leave 8 points inside it, on the left and right.
                .px(px(8.))
                // Leave some space above the first heading.
                .when(n == 2, |row| row.mt(px(7.)))
                // Lay its contents out in a line.
                .flex()
                // Line them up along the middle.
                .items_center()
                // Leave 14 points between them.
                .gap(px(14.))
                // Round its corners by 6 points.
                .rounded(px(6.))
                // Show the hand pointer over it.
                .cursor_pointer()
                // Fill the chosen one with the chosen colour.
                .when(n == chosen, |row| row.bg(color(SELECTED)))
                // The sign goes first,
                .child(
                    // in a box
                    div()
                        // that is always as wide,
                        .w(px(22.))
                        // with the sign in its centre.
                        .text_center()
                        // The first one is bold,
                        .when(n == 0, |sign| sign.font_weight(FontWeight::BOLD))
                        // and the second one is italic.
                        .when(n == 1, |sign| sign.italic())
                        // Write it.
                        .child(sign),
                )
                // Then what it does, with all the free space,
                .child(div().flex_1().child(name))
                // and the keys that do the same,
                .child(
                    // in a box
                    div()
                        // with smaller letters,
                        .text_size(px(13.))
                        // in the quiet colour.
                        .text_color(color(TEXT_MUTED))
                        // Write them.
                        .child(keys),
                )
                // When the mouse comes over it:
                .on_mouse_move(cx.listener(move |editor, _, _, cx| {
                    // If the menu is open and another row was chosen:
                    if editor.menu.is_some_and(|row| row != n) {
                        // Choose this one.
                        editor.menu = Some(n);
                        // Ask for this to be drawn again.
                        cx.notify();
                    }
                }))
                // When it is clicked, do what it says.
                .on_click(cx.listener(move |editor, _, window, cx| editor.choose(n, window, cx)))
        });
        // Draw it last, so that it is on top.
        Some(deferred(
            // Put it next to the cursor,
            anchored()
                // with this corner,
                .anchor(corner)
                // a little to the left,
                .position(point(place.left() - px(20.), y))
                // but always inside the window.
                .snap_to_window_with_margin(px(8.))
                // Put the menu there:
                .child(
                    // The box behind it.
                    popup()
                        // Name it “format-menu”.
                        .id("format-menu")
                        // Let our tests find it.
                        .test_support()
                        // Let things inside be placed from its corners.
                        .relative()
                        // Make it this wide.
                        .w(px(MENU_WIDTH))
                        // Make the text 14 points in size.
                        .text_size(px(14.))
                        // A click anywhere else closes it.
                        .on_mouse_down_out(cx.listener(|editor, _, _, cx| {
                            // Close it.
                            editor.menu = None;
                            // Ask for this to be drawn again.
                            cx.notify();
                        }))
                        // Put the rows in it.
                        .children(rows)
                        // A thin line goes under bold and italic.
                        .child(
                            // Start a box.
                            div()
                                // Place it freely, on top of the rest.
                                .absolute()
                                // Put it between the second row and the third.
                                .top(px(79.))
                                // Start it 10 points from the left edge,
                                .left(px(10.))
                                // and stop it 10 points from the right edge.
                                .right(px(10.))
                                // Make it 1 point tall.
                                .h(px(1.))
                                // Fill it with the line colour.
                                .bg(color(LINE)),
                        ),
                ),
        ))
    }
}

// The words in the box, as something that can be drawn.
struct Words(Entity<Editor>);

// How the words are drawn.
impl Element for Words {
    // Nothing has to be kept between the first step and the second,
    type RequestLayoutState = ();
    // or between the second and the third.
    type PrepaintState = ();

    // It doesn't need a name.
    fn id(&self) -> Option<ElementId> {
        // So there is none.
        None
    }

    // It doesn't have to say where it was made.
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        // So it doesn't.
        None
    }

    // Step one: ask for space.
    fn request_layout(
        // This object.
        &mut self,
        // Its name, which it doesn't have.
        _: Option<&GlobalElementId>,
        // The same for the toolkit's own tools.
        _: Option<&InspectorElementId>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app.
        cx: &mut App,
        // It gives back its place in the plan.
    ) -> (LayoutId, ()) {
        // Start with the usual choices.
        let mut style = Style::default();
        // Take all the width,
        style.size.width = relative(1.).into();
        // and all the height.
        style.size.height = relative(1.).into();
        // Ask for it.
        (window.request_layout(style, [], cx), ())
    }

    // Step two: work out where everything goes.
    fn prepaint(
        // This object.
        &mut self,
        // Its name, which it doesn't have.
        _: Option<&GlobalElementId>,
        // The same for the toolkit's own tools.
        _: Option<&InspectorElementId>,
        // The space that we got.
        bounds: Bounds<Pixels>,
        // Nothing was kept from step one.
        _: &mut (),
        // The window we are in.
        window: &mut Window,
        // The connection to the app.
        cx: &mut App,
        // It gives back nothing.
    ) {
        // Get the paragraphs ready.
        self.0
            // This needs the window, to measure the letters.
            .update(cx, |editor, _| editor.lay_out(bounds, window));
    }

    // Step three: draw it.
    fn paint(
        // This object.
        &mut self,
        // Its name, which it doesn't have.
        _: Option<&GlobalElementId>,
        // The same for the toolkit's own tools.
        _: Option<&InspectorElementId>,
        // The space that we got.
        bounds: Bounds<Pixels>,
        // Nothing was kept from step one,
        _: &mut (),
        // or from step two.
        _: &mut (),
        // The window we are in.
        window: &mut Window,
        // The connection to the app.
        cx: &mut App,
        // It gives back nothing.
    ) {
        // Take the thing that holds the keyboard.
        let focus = self.0.read(cx).focus.clone();
        // Let the Mac type into the box.
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        // Keep the box while we draw, as drawing needs the app too.
        let entity = self.0.clone();
        // Keep another handle on it, for the mouse.
        let editor = self.0.clone();
        // When the mouse moves, also outside the box:
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            // If we are selecting and the button is still down:
            if phase.bubble()
                // the writer started in the box,
                && editor.read(cx).dragging
                // and hasn't let go.
                && event.pressed_button == Some(MouseButton::Left)
            {
                // In the box:
                editor.update(cx, |editor, cx| {
                    // select up to here,
                    editor.story.go_to(editor.spot_at(event.position), true);
                    // and show it.
                    editor.pointed(window, cx);
                });
            }
        });
        // If we have the keyboard, but the cursor doesn't blink yet:
        if focus.is_focused(window) && entity.read(cx).blinking.is_none() {
            // Start that.
            entity.update(cx, |editor, cx| editor.blink(window, cx));
        }
        // Draw nothing outside the box, but leave room for the cursor at its edge:
        let mask = ContentMask {
            // the box, and two points around it.
            bounds: bounds.dilate(px(2.)),
        };
        // Draw inside it:
        window.with_content_mask(Some(mask), |window| {
            // Find what is selected.
            let selection = entity.read(cx).story.selection();
            // If anything is:
            if !selection.is_empty() {
                // Go through the rows it covers:
                for row in entity.read(cx).covered(selection.clone()) {
                    // and colour each.
                    window.paint_quad(fill(row, color(SELECTED)));
                }
            }
            // Colour the words that were found.
            entity.read(cx).paint_found(bounds, window);
            // If nothing is selected, and we have the keyboard, and the cursor is showing:
            if selection.is_empty() && focus.is_focused(window) && entity.read(cx).lit {
                // Find the cursor.
                let editor = entity.read(cx);
                // It is where nothing is selected.
                if let Some(place) = editor.covered(selection).first() {
                    // Draw it as a thin line, a little shorter than the row.
                    let line = Bounds::new(
                        // It starts just below the top of the row,
                        place.origin + point(px(0.), px(2.)),
                        // and is two points wide.
                        size(px(2.), place.size.height - px(4.)),
                    );
                    // Put it on the page.
                    window.paint_quad(fill(line, color(CARET)));
                }
            }
            // Take the paragraphs out for a moment.
            let laid = entity.update(cx, |editor, _| std::mem::take(&mut editor.laid));
            // See how far the story is scrolled.
            let scroll = entity.read(cx).scroll.by();
            // Go through the paragraphs:
            for line in &laid {
                // find where this one goes,
                let top = bounds.top() + line.top - scroll;
                // and if any of it is in the box:
                if top < bounds.bottom() && top + line.height() > bounds.top() {
                    // Headings go in the centre.
                    let align = if line.body.level > 0 {
                        // Put them in the centre,
                        TextAlign::Center
                    } else {
                        // or on the left.
                        TextAlign::Left
                    };
                    // Its place on the page.
                    let origin = point(bounds.left(), top);
                    // Draw it. If a letter can't be drawn, go on with the rest.
                    let _ =
                        // Take its letters,
                        line.text
                            // and put them on the page.
                            .paint(origin, line.row_height, align, Some(bounds), window, cx);
                }
            }
            // If the scene is empty:
            if entity.read(cx).story.text().is_empty() {
                // Take the font of the page.
                let style = window.text_style();
                // Say what the words are:
                let words: SharedString = "Begin…".into();
                // describe them,
                let run = TextRun {
                    // how long they are,
                    len: words.len(),
                    // in that font,
                    font: style.font(),
                    // in the quiet colour,
                    color: color(TEXT_MUTED).into(),
                    // and no lines or colours behind them.
                    background_color: None,
                    // Nothing under them,
                    underline: None,
                    // and nothing through them.
                    strikethrough: None,
                };
                // Get them ready, as big as the story,
                let words = window
                    // with the toolkit's help.
                    .text_system()
                    // They fit on one line.
                    .shape_line(words, px(20.), &[run], None);
                // Put them where the first words will go.
                let origin = point(bounds.left(), bounds.top() - scroll);
                // Draw them.
                let _ = words.paint(origin, px(ROW), TextAlign::Left, None, window, cx);
            }
            // Find the word that is being put together.
            let composing = entity.read(cx).story.composing();
            // Put the paragraphs back.
            entity.update(cx, |editor, _| editor.laid = laid);
            // If there is such a word:
            for row in composing
                // Find its rows,
                .map(|range| entity.read(cx).covered(range))
                // or none if there is no such word.
                .unwrap_or_default()
            {
                // Draw a thin line,
                let line = Bounds::new(
                    // at the bottom of its row,
                    point(row.left(), row.bottom() - px(3.)),
                    // as wide as the word.
                    size(row.size.width, px(1.)),
                );
                // under it.
                window.paint_quad(fill(line, color(TEXT_MUTED)));
            }
        });
    }
}
