//! The Book notes page: every scene's notes together, in the order of the story.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its scrollbar,
    base::Scrollbar,
    // its boxes to type in, and news from them,
    component::input::{Input, InputEvent, InputState},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow these from our own files:
use crate::{
    // which notes to show,
    note_list::{self, Chapter, Note, Row},
    // our colours and shared pieces,
    style::*,
    // and the rules for tags.
    tags,
};

/// How wide the page is, with the space that a note's box needs at the sides.
const WIDTH: f32 = 784.;

/// About how tall a row is. The list uses it for rows it hasn't drawn yet.
const ROW: Pixels = px(50.);

/// The writer clicked a note, to go to its scene.
pub struct NoteClicked(pub Note);

// Let the page send that message.
impl EventEmitter<NoteClicked> for BookNotes {}

// The Book notes page.
pub struct BookNotes {
    /// Only the scenes that have notes.
    chapters: Vec<Chapter>,
    /// The words being looked for.
    search: Entity<InputState>,
    /// Has the keyboard when there are no notes, and so no search box either.
    /// Without it, shortcuts wouldn't work on the empty page.
    empty: FocusHandle,
    /// Only notes from scenes with this tag are shown.
    tag: Option<String>,
    /// The list of tags is open.
    listing_tags: bool,
    /// What is on the page now.
    rows: Vec<Row>,
    /// Where the page is scrolled to. It only draws the rows in sight.
    list: ListState,
    /// How wide the list was when we last guessed how tall its rows are.
    width: Pixels,
    // Keeps us listening for news from the search box.
    _events: Subscription,
}

// What the page can do.
impl BookNotes {
    // Makes the page, with nothing on it yet.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Make the search box, with grey words in it while it is empty.
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search notes"));
        // Listen to it:
        let events = cx.subscribe(&search, |page, _, event, cx| {
            // when something is typed,
            if matches!(event, InputEvent::Change) {
                // look for it.
                page.look(cx);
            }
        });
        // Put it all together:
        Self {
            // no scenes,
            chapters: Vec::new(),
            // the search box,
            search,
            // something to hold the keyboard without it,
            empty: cx.focus_handle(),
            // every tag,
            tag: None,
            // with their list closed,
            listing_tags: false,
            // nothing to show,
            rows: Vec::new(),
            // the scrolling, which gets a little ready above and below,
            list: ListState::new(0, ListAlignment::Top, px(300.)),
            // no width yet,
            width: px(0.),
            // and what we listen to.
            _events: events,
        }
    }

    /// Shows the notes as they are now. The page stays where it was scrolled to.
    pub fn show(&mut self, chapters: Vec<Chapter>, cx: &mut Context<Self>) {
        // If nothing has changed, there is nothing to do.
        if chapters == self.chapters {
            // Stop here.
            return;
        }
        // Keep the new ones.
        self.chapters = chapters;
        // See which tags there are.
        let all = note_list::all_tags(&self.chapters);
        // Let go of the chosen tag if no scene has it any more.
        self.tag = self
            // Take the tag out,
            .tag
            // so that we can decide about it,
            .take()
            // and keep it only if it is one of them.
            .filter(|tag| all.iter().any(|(other, _)| tags::same(other, tag)));
        // Remember where we are.
        let place = self.list.logical_scroll_top();
        // List the notes.
        self.look(cx);
        // Go back there.
        self.list.scroll_to(place);
    }

    /// Puts the cursor in the search box, if there is one.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // With no notes there is no search box, so the page itself gets it.
        if self.chapters.is_empty() {
            // Give it the keyboard,
            self.empty.focus(window, cx);
            // and stop here.
            return;
        }
        // Give it the keyboard.
        self.search
            // This is how to do that.
            .update(cx, |search, cx| search.focus(window, cx));
    }

    /// The same, with the words in it selected, ready to type over.
    pub fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Give it the keyboard.
        self.focus(window, cx);
        // Select what is in it.
        self.search
            // This is how to do that.
            .update(cx, |search, cx| search.select_all(window, cx));
    }

    // Works out what to show, and starts at the top.
    fn look(&mut self, cx: &mut Context<Self>) {
        // Read the words.
        let words = self.search.read(cx).value();
        // Find the notes.
        self.rows = note_list::rows(&self.chapters, &words, self.tag.as_deref());
        // Tell the list how many rows there are now. It guesses how tall the ones
        // out of sight are, so that the scrollbar is about right.
        self.list
            // This is how to do that.
            .reset_with_uniform_height(self.rows.len(), ROW);
        // Ask for the page to be drawn again.
        cx.notify();
    }

    // The list forgets how tall its rows are when it gets wider or narrower.
    // This guesses again, so that the scrollbar stays about right.
    fn guess_heights(&mut self, cx: &mut Context<Self>) {
        // See how wide it is now.
        let width = self.list.viewport_bounds().size.width;
        // If that is different:
        if width != self.width {
            // remember it,
            self.width = width;
            // guess again,
            self.list = self.list.clone().with_uniform_item_height(ROW);
            // and draw the page again.
            cx.notify();
        }
    }

    // Shows only one tag, or all of them.
    fn show_tag(&mut self, tag: Option<String>, cx: &mut Context<Self>) {
        // Keep the choice.
        self.tag = tag;
        // Close the list of tags.
        self.listing_tags = false;
        // Find those notes.
        self.look(cx);
    }

    // Tells whether this is the chosen tag.
    fn is_on(&self, tag: &str) -> bool {
        // Compare them, if there is one.
        self.tag.as_ref().is_some_and(|on| tags::same(on, tag))
    }

    // Escape closes the list of tags, or else clears the search.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If the list is open:
        if self.listing_tags {
            // close it,
            self.listing_tags = false;
            // and draw the page again.
            cx.notify();
        } else {
            // Otherwise, empty the search box,
            self.search
                // This is how to do that.
                .update(cx, |search, cx| search.set_value("", window, cx));
            // and show everything.
            self.look(cx);
        }
    }

    // Says how many notes there are.
    fn count(&self) -> String {
        // Count all of them,
        let all = self.chapters.iter().flat_map(|(_, scenes)| scenes);
        // in every scene.
        let all: usize = all.map(|scene| scene.notes.len()).sum();
        // Count the ones on the page.
        let shown = note_list::count(&self.rows);
        // One note, but two notes.
        let word = if all == 1 { "note" } else { "notes" };
        // If some are hidden, say so.
        match shown == all {
            // Everything is here,
            true => format!("{all} {word}"),
            // or only some.
            false => format!("{shown} of {all} {word}"),
        }
    }

    // Draws the search box and the tag box.
    fn tools(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // See if the search box is being typed in.
        let typing = self.search.focus_handle(cx).is_focused(window);
        // See if a tag is chosen.
        let on = self.tag.is_some();
        // Say which one.
        let label = self.tag.clone().unwrap_or_else(|| "All tags".into());
        // Start a row.
        div()
            // Lay its contents out in a line.
            .flex()
            // Leave 12 points between them.
            .gap(px(12.))
            // Put the search box in it.
            .child(
                // Start a box.
                div()
                    // Name it “notes-search”.
                    .id("notes-search")
                    // Let our tests find it.
                    .test_support()
                    // Let it take up the free space.
                    .flex_1()
                    // Let it shrink if it has to.
                    .min_w_0()
                    // Make it 36 points tall.
                    .h(px(36.))
                    // Lay its contents out in a line.
                    .flex()
                    // Line them up along the middle.
                    .items_center()
                    // Leave 10 points inside it, on the left.
                    .pl(px(10.))
                    // Round its corners by 6 points.
                    .rounded(px(6.))
                    // Draw a thin line around it,
                    .border_1()
                    // which is stronger while it is being typed in.
                    .border_color(color(if typing { TYPING } else { LINE }))
                    // Start with a magnifying glass,
                    .child(
                        // from the toolkit's pictures,
                        icon("icons/search.svg")
                            // a little smaller than usual,
                            .size(px(18.))
                            // and in grey.
                            .text_color(color(TEXT_MUTED)),
                    )
                    // Then the box to type in.
                    .child(
                        // This is the toolkit's box.
                        Input::new(&self.search)
                            // Leave out its own line.
                            .appearance(false)
                            // Tell screen readers what it is for.
                            .aria_label("Search notes")
                            // Make the text 16 points in size.
                            .text_size(px(16.))
                            // Let it take up the free space.
                            .flex_1(),
                    ),
            )
            // Put the tag box next to it.
            .child(
                // Start a box.
                div()
                    // Name it “notes-tag”.
                    .id("notes-tag")
                    // Let our tests find it.
                    .test_support()
                    // Tell screen readers what it shows.
                    .aria_label(label.clone())
                    // Make it 188 points wide,
                    .w(px(188.))
                    // whatever happens beside it.
                    .flex_none()
                    // Make it 36 points tall.
                    .h(px(36.))
                    // Lay its contents out in a line.
                    .flex()
                    // Line them up along the middle.
                    .items_center()
                    // Leave 8 points between them.
                    .gap(px(8.))
                    // Leave 13 points inside it, on the left,
                    .pl(px(13.))
                    // and 6 on the right.
                    .pr(px(6.))
                    // Round its corners by 6 points.
                    .rounded(px(6.))
                    // Draw a thin line around it,
                    .border_1()
                    // which can't be seen when a tag is chosen.
                    .border_color(color(if on { SELECTED } else { LINE }))
                    // Fill it when a tag is chosen.
                    .when(on, |button| button.bg(color(SELECTED)))
                    // Show a hand when the mouse is over it.
                    .cursor_pointer()
                    // Make the text 16 points in size.
                    .text_size(px(16.))
                    // Say which tag is chosen, cut short if it is too long.
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    // End with a cross to clear it, or an arrow to open the list.
                    .child(match on {
                        // With a tag, this is the cross:
                        true => div()
                            // Name it “clear-notes-tag”.
                            .id("clear-notes-tag")
                            // Let our tests find it.
                            .test_support()
                            // Leave 3 points around the picture.
                            .p(px(3.))
                            // Round its corners by 6 points.
                            .rounded(px(6.))
                            // Light it up when the mouse is over it.
                            .hover(|style| style.bg(color(HOVER)))
                            // This is the picture.
                            .child(icon("icons/x.svg").size(px(18.)))
                            // When it is clicked:
                            .on_click(cx.listener(|page, _, _, cx| {
                                // don't open the list as well,
                                cx.stop_propagation();
                                // and show every tag.
                                page.show_tag(None, cx);
                            }))
                            // Let it stand in for either picture.
                            .into_any_element(),
                        // Without one, this is the arrow:
                        false => div()
                            // Leave 3 points around the picture.
                            .p(px(3.))
                            // This is the picture.
                            .child(icon("icons/chevron-down.svg").size(px(18.)))
                            // Let it stand in for either picture.
                            .into_any_element(),
                    })
                    // When the box is clicked:
                    .on_click(cx.listener(|page, _, _, cx| {
                        // open the list of tags,
                        page.listing_tags = true;
                        // and draw the page again.
                        cx.notify();
                    })),
            )
    }

    // Draws the list of tags, if it is open.
    fn tag_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // If it is closed, there is nothing to draw.
        if !self.listing_tags {
            // Stop here.
            return None;
        }
        // Start with a way back to all of them.
        let all = tag_row("every-tag", "All tags".into(), None)
            // Fill it if no tag is chosen.
            .when(self.tag.is_none(), |row| row.bg(color(SELECTED)))
            // When it is clicked, show every tag.
            .on_click(cx.listener(|page, _, _, cx| page.show_tag(None, cx)));
        // Number the tags.
        let rows = note_list::all_tags(&self.chapters).into_iter().enumerate();
        // Make a row for each one:
        let rows = rows.map(|(i, (tag, count))| {
            // with its name and how many notes it has,
            tag_row(("notes-tags", i), tag.clone(), Some(count))
                // filled if it is the chosen one.
                .when(self.is_on(&tag), |row| row.bg(color(SELECTED)))
                // When it is clicked, show only its notes.
                .on_click(cx.listener(move |page, _, _, cx| page.show_tag(Some(tag.clone()), cx)))
        });
        // Gather them into a list.
        let rows: Vec<_> = rows.collect();
        // Draw it on top of the page:
        Some(
            // Start a box that catches clicks beside the list.
            div()
                // Name it “close-notes-tags”.
                .id("close-notes-tags")
                // Keep the mouse away from what is behind it.
                .occlude()
                // Put it on top of the rest,
                .absolute()
                // and cover the whole page.
                .inset_0()
                // Lay its contents out in a line,
                .flex()
                // in the middle, like the page itself.
                .justify_center()
                // When it is clicked:
                .on_mouse_down(
                    // with the left button,
                    MouseButton::Left,
                    // do this:
                    cx.listener(|page, _, _, cx| {
                        // close the list,
                        page.listing_tags = false;
                        // and draw the page again.
                        cx.notify();
                    }),
                )
                // Inside, start a box as wide as the page.
                .child(
                    // This is that box.
                    div()
                        // Let the list be placed from its corners.
                        .relative()
                        // Fill the width,
                        .w_full()
                        // but no more than the page does.
                        .max_w(px(WIDTH))
                        // Put the list in it.
                        .child(
                            // Start with our box for lists.
                            popup()
                                // Name it “notes-tag-list”.
                                .id("notes-tag-list")
                                // Place it ourselves:
                                .absolute()
                                // against the right edge of the tag box,
                                .right(px(12.))
                                // just under it.
                                .top(px(110.))
                                // Make it as wide as the tag box,
                                .w(px(188.))
                                // and no taller than this.
                                .max_h(px(420.))
                                // Let it scroll up and down.
                                .overflow_y_scroll()
                                // A click in it doesn't close it.
                                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                                    // Leave the keyboard where it is,
                                    window.prevent_default();
                                    // and keep the click to ourselves.
                                    cx.stop_propagation();
                                })
                                // Put the way back in it,
                                .child(all)
                                // and the tags.
                                .children(rows),
                        ),
                ),
        )
    }

    // Draws one row of the page.
    fn row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        // Start a box as wide as the page:
        let row = div().w_full().max_w(px(WIDTH)).px(px(12.));
        // See what goes in it:
        let row = match self.rows.get(index) {
            // a chapter's name,
            Some(Row::Chapter(name)) => row
                // with 2 points above it,
                .pt(px(2.))
                // and 10 under it.
                .pb(px(10.))
                // Make the text 15 points in size,
                .text_size(px(15.))
                // a little bold,
                .font_weight(FontWeight::SEMIBOLD)
                // and grey.
                .text_color(color(TEXT_MUTED))
                // This is the name.
                .child(name.clone()),
            // a scene with its tags,
            Some(Row::Scene { name, tags }) => row.child(self.scene_row(index, name, tags, cx)),
            // a note,
            Some(Row::Note(note)) => row.child(self.note_row(index, note, cx)),
            // or nothing, if the list was just made shorter.
            None => row,
        };
        // Put it in the middle.
        div()
            // Fill the width.
            .w_full()
            // Lay its contents out in a line,
            .flex()
            // in the middle.
            .justify_center()
            // This is the row.
            .child(row)
            // Let it stand in for any kind of row.
            .into_any_element()
    }

    // Draws a scene's name, with its tags beside it.
    fn scene_row(
        // The page.
        &self,
        // Which row it is.
        index: usize,
        // What the scene is called.
        name: &str,
        // Its tags.
        tags: &[String],
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the row.
    ) -> impl IntoElement + use<> {
        // Number the tags.
        let pills = tags.iter().enumerate().map(|(i, tag)| {
            // See if this one is chosen.
            let on = self.is_on(tag);
            // Keep its name for when it is clicked.
            let clicked = tag.clone();
            // Give each one a name of its own.
            let id = SharedString::from(format!("notes tag {index} {i}"));
            // Draw it like the tags in the panel,
            pill(id, on)
                // but not too long,
                .max_w(px(200.))
                // with its name in it.
                .child(div().truncate().child(tag.clone()))
                // When it is clicked:
                .on_click(cx.listener(move |page, _, _, cx| {
                    // show its notes, or every note if it was chosen already.
                    page.show_tag((!on).then(|| clicked.clone()), cx)
                }))
        });
        // Gather them into a list.
        let pills: Vec<_> = pills.collect();
        // Start a box.
        div()
            // Lay its contents out in a line.
            .flex()
            // Line them up along the middle.
            .items_center()
            // Leave 12 points between the name and the tags.
            .gap(px(12.))
            // Leave 8 points under them,
            .pb(px(8.))
            // and 5 more under the line.
            .mb(px(5.))
            // Draw a thin line under it,
            .border_b_1()
            // in our line colour.
            .border_color(color(LINE))
            // Start with the name:
            .child(
                // in a box
                div()
                    // that takes up the free space,
                    .flex_1()
                    // but always has some room.
                    .min_w(px(160.))
                    // Make the text 18 points in size,
                    .text_size(px(18.))
                    // and a little bold.
                    .font_weight(FontWeight::SEMIBOLD)
                    // This is the name.
                    .child(name.to_string()),
            )
            // End with the tags:
            .child(
                // in a box
                div()
                    // that may shrink,
                    .min_w_0()
                    // with its contents in a line
                    .flex()
                    // that can go on under itself,
                    .flex_wrap()
                    // against the right side,
                    .justify_end()
                    // 6 points from each other.
                    .gap(px(6.))
                    // These are the tags.
                    .children(pills),
            )
    }

    // Draws a note.
    fn note_row(
        // The page.
        &self,
        // Which row it is.
        index: usize,
        // The note.
        note: &Note,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the row.
    ) -> impl IntoElement + use<> {
        // Keep the note for when it is clicked.
        let clicked = note.clone();
        // Start a box.
        div()
            // Name it after its row.
            .id(("book-note", index))
            // Let our tests find it.
            .test_support()
            // Tell screen readers what it says.
            .aria_label(note.text.clone())
            // Let the arrow know when the mouse is over it.
            .group("book-note")
            // Let the arrow be placed from its corners.
            .relative()
            // Make it 12 points wider than the text on both sides.
            .mx(px(-12.))
            // Leave more space after a scene's last note.
            .mb(px(if note.last { 20. } else { 0. }))
            // Leave 8 points above and below the text,
            .py(px(8.))
            // 12 on the left,
            .pl(px(12.))
            // and room for the arrow on the right.
            .pr(px(62.))
            // Round its corners by 6 points.
            .rounded(px(6.))
            // Show a hand when the mouse is over it,
            .cursor_pointer()
            // and light it up.
            .hover(|style| style.bg(color(HOVER)))
            // Make the text 16 points in size,
            .text_size(px(16.))
            // with room between the lines.
            .line_height(relative(1.4))
            // This is the note.
            .child(note.text.clone())
            // Put an arrow in it:
            .child(
                // in a box
                div()
                    // that we place ourselves,
                    .absolute()
                    // near the right side,
                    .right(px(10.))
                    // and as tall as the note.
                    .top_0()
                    // This is the bottom of it.
                    .bottom_0()
                    // Lay its contents out in a line,
                    .flex()
                    // halfway up.
                    .items_center()
                    // Hide it,
                    .opacity(0.)
                    // until the mouse is over the note.
                    .group_hover("book-note", |style| style.opacity(1.))
                    // This is the picture.
                    .child(
                        // It is an arrow
                        icon("icons/arrow-right.svg")
                            // a little smaller than usual,
                            .size(px(20.))
                            // in grey.
                            .text_color(color(TEXT_MUTED)),
                    ),
            )
            // When it is clicked, tell the writing page.
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(NoteClicked(clicked.clone()))))
    }
}

// A message in the middle of the page.
fn message(title: &'static str, hint: Option<&'static str>) -> Div {
    // Start a box.
    div()
        // Fill the space there is.
        .size_full()
        // Lay its contents out from top to bottom,
        .flex()
        // under each other,
        .flex_col()
        // in the middle from left to right,
        .items_center()
        // and a third of the way down.
        .pt(relative(0.33))
        // Leave 8 points between them.
        .gap(px(8.))
        // Start with the main words,
        .child(
            // in a box
            div()
                // with text 18 points in size,
                .text_size(px(18.))
                // a little bold.
                .font_weight(FontWeight::SEMIBOLD)
                // These are the words.
                .child(title),
        )
        // and end with a hint in grey, if there is one.
        .children(hint.map(|hint| div().text_color(color(TEXT_MUTED)).child(hint)))
}

// How the page is drawn.
impl Render for BookNotes {
    // Draws it.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Once this is drawn, see if the page has another width.
        cx.defer_in(window, |page, _, cx| page.guess_heights(cx));
        // See if there are any notes in the project.
        let any = !self.chapters.is_empty();
        // Say how many.
        let count = self.count();
        // Start a box.
        div()
            // Name it “book-notes-page”.
            .id("book-notes-page")
            // Let our tests find it.
            .test_support()
            // Let it have the keyboard, but only when it is empty.
            .when(!any, |page| page.track_focus(&self.empty))
            // Let the list of tags be placed from its corners.
            .relative()
            // Fill the space there is.
            .size_full()
            // Lay its contents out from top to bottom,
            .flex()
            // under each other.
            .flex_col()
            // A click on the page leaves the keyboard where it is.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            // Look at each key before the search box gets it:
            .capture_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                // if it is Escape,
                if event.keystroke.key == "escape" {
                    // use it ourselves,
                    page.escape(window, cx);
                    // and keep it from the others.
                    cx.stop_propagation();
                }
            }))
            // Put the top of the page in it:
            .child(
                // Start a box as wide as the window lets it be,
                div()
                    // that never shrinks in height,
                    .flex_none()
                    // with its contents in a line,
                    .flex()
                    // in the middle.
                    .justify_center()
                    // Inside it is a box
                    .child(
                        // for the title and the tools.
                        div()
                            // Fill the width,
                            .w_full()
                            // but no more than this.
                            .max_w(px(WIDTH))
                            // Leave 12 points at both sides,
                            .px(px(12.))
                            // 16 above it,
                            .pt(px(16.))
                            // and 20 under it.
                            .pb(px(20.))
                            // Put the title in it:
                            .child(
                                // Start a row.
                                div()
                                    // Make it 38 points tall,
                                    .h(px(38.))
                                    // with 16 points under it.
                                    .mb(px(16.))
                                    // Lay its contents out in a line.
                                    .flex()
                                    // Line them up along the middle.
                                    .items_center()
                                    // Push them to both sides.
                                    .justify_between()
                                    // This is the title:
                                    .child(
                                        // in a box
                                        div()
                                            // with text 26 points in size,
                                            .text_size(px(26.))
                                            // a little bold.
                                            .font_weight(FontWeight::SEMIBOLD)
                                            // These are the words.
                                            .child("Book notes"),
                                    )
                                    // Say how many notes there are, if there are any.
                                    .when(any, |row| {
                                        // Put it on the right:
                                        row.child(
                                            // Start a box.
                                            div()
                                                // Name it “notes-count”.
                                                .id("notes-count")
                                                // Let our tests find it.
                                                .test_support()
                                                // Tell screen readers the same.
                                                .aria_label(count.clone())
                                                // Make the text 14 points in size,
                                                .text_size(px(14.))
                                                // and grey.
                                                .text_color(color(TEXT_MUTED))
                                                // These are the words.
                                                .child(count),
                                        )
                                    }),
                            )
                            // Put the search box and the tag box under it.
                            .when(any, |top| top.child(self.tools(window, cx))),
                    ),
            )
            // Put the notes under that:
            .child(
                // Start a box
                div()
                    // for the scrollbar to be placed in,
                    .relative()
                    // that takes up the free space,
                    .flex_1()
                    // and can be shorter than the notes.
                    .min_h_0()
                    // Fill it:
                    .map(|body| match (any, self.rows.is_empty()) {
                        // There are no notes at all,
                        (false, _) => body.child(message(
                            // so say that,
                            "No notes yet",
                            // and where they come from.
                            Some("Notes you add to a scene show up here, in the order of your story."),
                        )),
                        // or none that fit,
                        (true, true) => body.child(message("No notes match", None)),
                        // or there are some.
                        (true, false) => body
                            // Put the list in it:
                            .child(
                                // The list draws only the rows in sight,
                                list(
                                    // from where we are,
                                    self.list.clone(),
                                    // one at a time,
                                    cx.processor(|page, index, _, cx| page.row(index, cx)),
                                )
                                // and fills the box.
                                .size_full(),
                            )
                            // Its scrollbar is on the right.
                            .child(Scrollbar::vertical(&self.list)),
                    }),
            )
            // The list of tags goes on top, if it is open.
            .children(self.tag_list(cx))
    }
}
