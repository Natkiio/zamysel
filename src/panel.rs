//! The panel on the right: the idea, tags and notes for the open scene.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its ready-made pieces:
    component::{
        // choosing sizes for them,
        Sizable as _,
        // the boxes to type in, and news from them,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow the scene's notes, our colours and the rules for tags.
use crate::{notes::SceneNotes, style::*, tags};

/// The writer changed something in the panel.
pub struct Changed;

// Let the panel send that message.
impl EventEmitter<Changed> for ScenePanel {}

/// The writer clicked a tag, to see the scenes that have it.
pub struct TagClicked(pub String);

// Let the panel send that message.
impl EventEmitter<TagClicked> for ScenePanel {}

/// The writer finished adding tags.
pub struct TagsDone;

// Let the panel send that message.
impl EventEmitter<TagsDone> for ScenePanel {}

// The panel on the right.
pub struct ScenePanel {
    /// Shown under Goals, but saved with the notes.
    goal: Option<u32>,
    // The scene's tags.
    tags: Vec<String>,
    /// Every tag in the project, to suggest.
    all_tags: Vec<(String, usize)>,
    /// Only scenes with this tag are being shown.
    shown_tag: Option<String>,
    // The tag being typed, if there is one.
    adding: Option<Adding>,
    // The box for the idea.
    idea: Field,
    // A box for each note.
    notes: Vec<Field>,
    /// How far down the panel is scrolled.
    scroll: ScrollHandle,
    /// Nothing is written to disk until the writer changes something.
    changed: bool,
}

// A box to type a longer text in.
struct Field {
    // The text in it.
    text: Entity<TextareaState>,
    // Keeps us listening for news from it.
    _events: Subscription,
}

/// A tag being typed.
struct Adding {
    // The box it is typed in.
    field: Entity<InputState>,
    /// The suggestion Enter will pick. The last one is what was typed.
    chosen: usize,
    // Keeps us listening for news from it.
    _events: Subscription,
}

// What the panel can do.
impl ScenePanel {
    // Makes the panel for a scene.
    pub fn new(notes: SceneNotes, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Make a new one with:
        Self {
            // its goal,
            goal: notes.goal,
            // its tags,
            tags: notes.tags,
            // no tags to suggest yet,
            all_tags: Vec::new(),
            // every scene being shown,
            shown_tag: None,
            // no tag being typed,
            adding: None,
            // a box with the idea in it,
            idea: Self::field(notes.idea, "What is this scene about?", window, cx),
            // and its notes:
            notes: notes
                // take the list of them,
                .notes
                // Take them one at a time.
                .into_iter()
                // make a box for each one,
                .map(|note| Self::note(note, window, cx))
                // gather the boxes into a list,
                .collect(),
            // starting at the top,
            scroll: ScrollHandle::new(),
            // and nothing to save yet.
            changed: false,
        }
    }

    // Makes a box for a note.
    fn note(text: String, window: &mut Window, cx: &mut Context<Self>) -> Field {
        // An empty one says “Write a note…”.
        Self::field(text, "Write a note…", window, cx)
    }

    /// A text box that grows as you write in it.
    fn field(
        // The text to start with.
        text: String,
        // What to show in grey while it is empty.
        placeholder: &'static str,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the box.
    ) -> Field {
        // Make the text in the box:
        let text = cx.new(|cx| {
            // it can have many lines,
            TextareaState::new(window, cx)
                // grows as you type,
                .auto_grow(1, 10_000)
                // shows the grey words when empty,
                .placeholder(placeholder)
                // and starts with this text.
                .default_value(text)
        });
        // Listen to the box:
        let events = cx.subscribe(&text, |panel, _, event, cx| {
            // If the text changed,
            if matches!(event, InputEvent::Change) {
                // remember that it needs saving,
                panel.changed = true;
                // and tell the page.
                cx.emit(Changed);
            }
        });
        // Hand back the box, with:
        Field {
            // its text,
            text,
            // Go on listening for news from it.
            _events: events,
        }
    }

    // Tells what the scene's goal is.
    pub fn goal(&self) -> Option<u32> {
        // Give the goal.
        self.goal
    }

    // Changes the scene's goal.
    pub fn set_goal(&mut self, goal: Option<u32>) {
        // If it is different, remember that it needs saving.
        self.changed |= goal != self.goal;
        // Keep the new goal.
        self.goal = goal;
    }

    // Tells what the scene's tags are.
    pub fn tags(&self) -> &[String] {
        // Give the tags.
        &self.tags
    }

    // Hears from the page which tags there are.
    pub fn show_tags(
        // This object, which we may change.
        &mut self,
        // Every tag in the project, with how many scenes have it.
        all: Vec<(String, usize)>,
        // The tag whose scenes are being shown, if any.
        shown: Option<String>,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // Only do something if this is news:
        if (&self.all_tags, &self.shown_tag) != (&all, &shown) {
            // Keep both.
            (self.all_tags, self.shown_tag) = (all, shown);
            // Ask for this to be drawn again.
            cx.notify();
        }
    }

    // Opens the box for a new tag.
    fn start_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Make an empty box that says “Tag”.
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Tag"));
        // Put the cursor in it.
        field.update(cx, |field, cx| field.focus(window, cx));
        // Listen to the box:
        let events = cx.subscribe_in(&field, window, |panel, _, event, window, cx| match event {
            // When the text changes:
            InputEvent::Change => {
                // If the box is still open,
                if let Some(adding) = &mut panel.adding {
                    // go back to the first suggestion.
                    adding.chosen = 0;
                }
                // Ask for this to be drawn again.
                cx.notify();
            }
            // When Enter is pressed:
            InputEvent::PressEnter { .. } => {
                // Find the suggestions.
                let choices = panel.choices(cx);
                // See which one is picked out.
                let chosen = panel.adding.as_ref().map_or(0, |adding| adding.chosen);
                // Look at that one:
                match choices.get(chosen) {
                    // If something was typed, or picked with the arrows,
                    Some((tag, _)) if !panel.typed(cx).is_empty() || chosen > 0 => {
                        // add that tag.
                        panel.add_tags(&tag.clone(), window, cx)
                    }
                    // Otherwise there is nothing to add, so close the box.
                    _ => panel.stop_adding(cx),
                }
            }
            // When the writer clicks somewhere else:
            InputEvent::Blur => {
                // Close the box.
                panel.adding = None;
                // Ask for this to be drawn again.
                cx.notify();
            }
            // Ignore anything else.
            _ => {}
        });
        // Remember that a tag is being typed, with:
        self.adding = Some(Adding {
            // the box,
            field,
            // the first suggestion picked out,
            chosen: 0,
            // Go on listening for news from it.
            _events: events,
        });
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Closes the box for a new tag.
    fn stop_adding(&mut self, cx: &mut Context<Self>) {
        // Forget the box.
        self.adding = None;
        // Tell the page that we are done.
        cx.emit(TagsDone);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Reads what has been typed as a new tag.
    fn typed(&self, cx: &App) -> String {
        // Look at the box, if it is open.
        let field = self.adding.as_ref().map(|adding| adding.field.read(cx));
        // Give its text without spaces at the ends, or nothing.
        field.map_or(String::new(), |field| field.value().trim().to_string())
    }

    /// Tags to pick from, with how many scenes have each. What was typed comes
    /// last, without a number, unless it's already one of them.
    fn choices(&self, cx: &App) -> Vec<(String, Option<usize>)> {
        // Read what was typed.
        let typed = self.typed(cx);
        // Find tags that are like it,
        let mut choices: Vec<_> = tags::suggest(&self.all_tags, &typed, &self.tags)
            // Take them one at a time.
            .into_iter()
            // and keep each one's number of scenes.
            .map(|(tag, count)| (tag, Some(count)))
            // Gather the results into a list.
            .collect();
        // Split what was typed, in case there are commas.
        let new = tags::split(&typed);
        // A way to tell if a tag is already here:
        let known = |tag: &String| {
            // the scene has it, or it is one of the suggestions.
            tags::has(&self.tags, tag) || choices.iter().any(|(other, _)| tags::same(other, tag))
        };
        // If some of what was typed is new,
        if !new.iter().all(known) {
            // offer to add it, at the end.
            choices.push((new.join(", "), None));
        }
        // Hand back the choices.
        choices
    }

    // Adds what was typed to the scene's tags.
    fn add_tags(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Take each tag in it:
        for tag in tags::split(typed) {
            // If the scene doesn't have it yet:
            if !tags::has(&self.tags, &tag) {
                // Keep to the spelling used in other scenes.
                let used = self
                    // look through every tag in the project,
                    .all_tags
                    // Go through them one at a time.
                    .iter()
                    // for one that is the same apart from capitals,
                    .find(|(used, _)| tags::same(used, &tag));
                // and add that one, or the new one if there isn't any.
                self.tags.push(used.map_or(tag, |(used, _)| used.clone()));
            }
        }
        // Remember that it needs saving.
        self.changed = true;
        // Ready for another one.
        if let Some(adding) = &mut self.adding {
            // Go back to the first suggestion.
            adding.chosen = 0;
            // In the box:
            adding.field.update(cx, |field, cx| {
                // clear the text,
                field.set_value("", window, cx);
                // and keep the cursor there.
                field.focus(window, cx);
            });
        }
        // Tell the page.
        cx.emit(Changed);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Takes a tag off the scene.
    fn remove_tag(&mut self, tag: &str, cx: &mut Context<Self>) {
        // Keep every tag but this one.
        self.tags.retain(|other| other != tag);
        // Remember that it needs saving.
        self.changed = true;
        // Tell the page,
        cx.emit(Changed);
        // and let it have the cursor back.
        cx.emit(TagsDone);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Draws one tag.
    fn tag_pill(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Take the tag's words.
        let tag = self.tags[index].clone();
        // See if its scenes are the ones being shown.
        let on = self.shown_tag.as_ref().is_some_and(|s| tags::same(s, &tag));
        // Pick its colours: bright if they are.
        let (back, front) = pill_colours(on);
        // Keep a copy for each of the two clicks below.
        let (clicked, removed) = (tag.clone(), tag.clone());
        // Start with the rounded shape.
        pill(("tag", index), on)
            // Let the × know when the mouse is anywhere on the tag.
            .group("tag")
            // Let things inside be placed from its corners.
            .relative()
            // Never let it be wider than its space.
            .max_w_full()
            // Write the tag in it, cut short if it is long.
            .child(div().truncate().child(tag))
            // Shown over the end of the tag, so nothing moves.
            .child(
                // Start a box.
                div()
                    // Name the × after its tag.
                    .id(("remove-tag", index))
                    // Let our tests find it.
                    .test_support()
                    // Place it freely, on top of the rest.
                    .absolute()
                    // Place it 3 points from the right edge.
                    .right(px(3.))
                    // Place it 3 points from the top edge.
                    .top(px(3.))
                    // Leave 3 points inside it, on every side.
                    .p(px(3.))
                    // Round its ends completely.
                    .rounded_full()
                    // Cover the letters behind it with the tag's own colour.
                    .bg(color(back))
                    // Don't show it,
                    .opacity(0.)
                    // until the mouse is over the tag.
                    .group_hover("tag", |style| style.opacity(1.))
                    // Draw the × itself.
                    .child(icon("icons/x.svg").size(px(14.)).text_color(color(front)))
                    // When the × is clicked:
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        // Let nothing else react to this.
                        cx.stop_propagation();
                        // Take the tag off.
                        panel.remove_tag(&removed, cx)
                    })),
            )
            // When the rest of the tag is clicked, ask to see its scenes.
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TagClicked(clicked.clone()))))
    }

    /// The box to type a tag in, with suggestions under it.
    fn tag_field(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // Look at the box, or draw nothing if it is closed.
        let adding = self.adding.as_ref()?;
        // Find the suggestions.
        let choices = self.choices(cx);
        // Count them.
        let count = choices.len();
        // See if the box is still empty.
        let typed_nothing = self.typed(cx).is_empty();
        // Draw a row for each suggestion:
        let rows = choices.into_iter().enumerate().map(|(i, (tag, scenes))| {
            // Choose its words:
            let label = match scenes {
                // for a tag in use, the tag itself,
                Some(_) => tag.clone(),
                // and for a new one, “Add” and the tag.
                None => format!("Add “{tag}”"),
            };
            // See if it is the one picked out. In an empty box the first one isn't.
            let chosen = i == adding.chosen && !(typed_nothing && i == 0);
            // Make the row.
            tag_row(("suggestion", i), label, scenes)
                // If it is picked out, fill it with grey.
                .when(chosen, |row| row.bg(color(SELECTED)))
                // Keep the keyboard in the box, or it would close first.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                // Clicking it adds the tag.
                .on_click(cx.listener(move |panel, _, window, cx| panel.add_tags(&tag, window, cx)))
        });
        // Put the rows in a box.
        let list = popup().w(px(200.)).children(rows);
        // Draw the box to type in:
        Some(
            // Start a box.
            div()
                // Let things inside be placed from its corners.
                .relative()
                // Let it take up the free space.
                .flex_1()
                // Never let it be narrower than 96 points.
                .min_w(px(96.))
                // Make it 26 points tall.
                .h(px(26.))
                // Round its ends completely.
                .rounded_full()
                // Fill it with the page colour.
                .bg(color(BACKGROUND))
                // Draw a thin line around it.
                .border_1()
                // Make that line the quiet colour.
                .border_color(color(TEXT_MUTED))
                // Look at each key before the box gets it:
                .capture_key_down(cx.listener(move |panel, event: &KeyDownEvent, _, cx| {
                    // If the box is closed,
                    let Some(adding) = &mut panel.adding else {
                        // Stop here.
                        return;
                    };
                    // It depends on the key:
                    match event.keystroke.key.as_str() {
                        // down goes to the next suggestion, but not past the last,
                        "down" => adding.chosen = (adding.chosen + 1).min(count.max(1) - 1),
                        // up goes to the one before, but not past the first,
                        "up" => adding.chosen = adding.chosen.saturating_sub(1),
                        // and Escape closes the box.
                        "escape" => panel.stop_adding(cx),
                        // Leave anything else alone.
                        _ => return,
                    }
                    // Let nothing else react to this.
                    cx.stop_propagation();
                    // Ask for this to be drawn again.
                    cx.notify();
                }))
                // Put this inside it:
                .child(
                    // Put the text in it.
                    Input::new(&adding.field)
                        // Use the small size, so the text sits in the middle.
                        .small()
                        // Leave out the toolkit's own box around it.
                        .appearance(false)
                        // Tell screen readers it is “New tag”.
                        .aria_label("New tag")
                        // Make it 24 points tall.
                        .h(px(24.))
                        // Leave 10 points inside it, on the left and right.
                        .px(px(10.))
                        // Leave no space inside it, above and below.
                        .py(px(0.))
                        // Make the text 14 points in size.
                        .text_size(px(14.)),
                )
                // If there are suggestions:
                .when(count > 0, |field| {
                    // Show them just under the box, on top of everything else,
                    field.child(div().absolute().top(px(30.)).left_0().child(deferred(
                        // and keep them inside the window.
                        anchored().snap_to_window_with_margin(px(28.)).child(list),
                    )))
                }),
        )
    }

    /// The notes as they are now. Empty ones are left out, as when saving.
    pub fn notes(&self, cx: &App) -> Vec<String> {
        // Take the text of each one, without spaces around it.
        let notes = self.notes.iter().map(|note| said(note, cx));
        // Keep the ones that say something.
        notes.filter(|note| !note.is_empty()).collect()
    }

    /// Puts the cursor in a note and brings it into sight. If the notes have
    /// changed since they were listed, it looks for the one with this text.
    pub fn go_to_note(
        // The panel, which we may change.
        &mut self,
        // Which note it was.
        index: usize,
        // What it said.
        text: &str,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Number the boxes, and leave out the empty ones.
        let notes = self.notes.iter().enumerate();
        // Keep each number with its text.
        let notes = notes.map(|(i, note)| (i, said(note, cx)));
        // Gather them into a list.
        let notes: Vec<_> = notes.filter(|(_, note)| !note.is_empty()).collect();
        // Take the one with that number, if it still says the same,
        let same = notes.get(index).filter(|(_, note)| note == text);
        // or else look for the text.
        let same = same.or_else(|| notes.iter().find(|(_, note)| note == text));
        // If it is gone, there is nowhere to go.
        let Some(&(i, _)) = same else {
            // Stop here.
            return;
        };
        // Put the cursor in it.
        self.notes[i]
            // Take its text,
            .text
            // and give it the keyboard.
            .update(cx, |note, cx| note.focus(window, cx));
        // Count what is above the notes in the panel: a line of tags may be there.
        let above = 4 + usize::from(!self.tags.is_empty());
        // Bring it into sight.
        self.scroll.scroll_to_item(above + i);
        // Ask for the panel to be drawn again.
        cx.notify();
    }

    /// What to save, or `None` if nothing has been changed.
    pub fn to_save(&self, cx: &App) -> Option<String> {
        // A way to read the text in a box.
        let text = |field: &Field| field.text.read(cx).value().to_string();
        // Only if something changed:
        self.changed.then(|| {
            // Gather it all up:
            SceneNotes {
                // the goal,
                goal: self.goal,
                // the tags,
                tags: self.tags.clone(),
                // the idea,
                idea: text(&self.idea),
                // and the notes.
                notes: self.notes.iter().map(text).collect(),
            }
            // Turn it into the text for the file.
            .to_text()
        })
    }

    // Adds a note, or goes to an empty one.
    fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Use an empty note that's already there before making another.
        let empty = self
            // look through the notes,
            .notes
            // Go through them one at a time.
            .iter()
            // for one with nothing in it.
            .position(|note| note.text.read(cx).value().trim().is_empty());
        // If there isn't one:
        let index = empty.unwrap_or_else(|| {
            // Add a new note at the end,
            self.notes.push(Self::note(String::new(), window, cx));
            // and use that one.
            self.notes.len() - 1
        });
        // In that note's box,
        self.notes[index]
            // in its text,
            .text
            // put the cursor.
            .update(cx, |note, cx| note.focus(window, cx));
        // Ask for this to be drawn again.
        cx.notify();
    }
}

// How the panel looks.
impl Render for ScenePanel {
    // Draws this part of the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Draw each of the scene's tags.
        let pills: Vec<_> = (0..self.tags.len()).map(|i| self.tag_pill(i, cx)).collect();
        // Start a box.
        div()
            // Name it “scene-panel”.
            .id("scene-panel")
            // Let our tests find it.
            .test_support()
            // Fill all the space there is.
            .size_full()
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Leave 16 points of space on the left and right.
                    .mx(px(16.))
                    // Leave 12 points inside it, at the top.
                    .pt(px(12.))
                    // Leave 6 points inside it, at the bottom.
                    .pb(px(6.))
                    // Draw a thin line under it.
                    .border_b_1()
                    // Make that line the line colour.
                    .border_color(color(LINE))
                    // Make the text 18 points in size.
                    .text_size(px(18.))
                    // Make the text bold.
                    .font_weight(FontWeight::BOLD)
                    // Write “This scene” in it.
                    .child("This scene"),
            )
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Name it “panel-body”.
                    .id("panel-body")
                    // Let it take up the free space.
                    .flex_1()
                    // Let it shrink in height if it has to.
                    .min_h_0()
                    // Let it scroll up and down.
                    .overflow_y_scroll()
                    // Remember how far, so that a note can be brought into sight.
                    .track_scroll(&self.scroll)
                    // Leave 16 points inside it, on the left and right.
                    .px(px(16.))
                    // Leave 14 points inside it, at the top.
                    .pt(px(14.))
                    // Leave 16 points inside it, at the bottom.
                    .pb(px(16.))
                    // The heading for the idea.
                    .child(heading("The idea"))
                    // The box for the idea.
                    .child(field_box("idea", &self.idea, "The idea"))
                    // The heading for the tags, with a + beside it.
                    .child(section("Tags").child(add_button("add-tag").on_click(
                        // Clicking the + opens the box for a new tag.
                        cx.listener(|panel, _, window, cx| panel.start_adding(window, cx)),
                    )))
                    // If there are tags, or one is being typed:
                    .when(!self.tags.is_empty() || self.adding.is_some(), |body| {
                        // Under the heading:
                        body.child(
                            // Start a box.
                            div()
                                // Leave 8 points of space above it.
                                .mt(px(8.))
                                // Lay its contents out in a line.
                                .flex()
                                // Start a new line when there is no more room.
                                .flex_wrap()
                                // Leave 6 points between them.
                                .gap(px(6.))
                                // Show the tags,
                                .children(pills)
                                // and then the box for a new one.
                                .children(self.tag_field(cx)),
                        )
                    })
                    // The heading for the notes, with:
                    .child(section("Notes").child(
                        // a + beside it.
                        add_button("add-note").on_click(
                            // Clicking the + adds a note.
                            cx.listener(|panel, _, window, cx| panel.add_note(window, cx)),
                        ),
                    ))
                    // Put all of these inside it:
                    .children(
                        // For each note, numbered:
                        self.notes
                            // Go through them one at a time.
                            .iter()
                            // Number them, starting from 0.
                            .enumerate()
                            // draw its box.
                            .map(|(i, note)| field_box(("note", i), note, "Note")),
                    ),
            )
    }
}

// What a note says, without spaces around it.
fn said(note: &Field, cx: &App) -> String {
    // Read the text in its box.
    note.text.read(cx).value().trim().to_string()
}

/// A line, then a heading with room for a button.
fn section(title: &'static str) -> Div {
    // Start a box.
    div()
        // Leave 16 points of space above it.
        .mt(px(16.))
        // Leave 12 points inside it, at the top.
        .pt(px(12.))
        // Draw a thin line above it.
        .border_t_1()
        // Make that line the line colour.
        .border_color(color(LINE))
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Push them to opposite ends.
        .justify_between()
        // Write the heading on the left.
        .child(heading(title))
}

// Makes a small + button.
fn add_button(id: &'static str) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Leave 3 points inside it, on every side.
        .p(px(3.))
        // Let it stick out by 3 points to its right.
        .mr(px(-3.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the pointed-at colour while the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
        // Put the “plus” picture in it.
        .child(icon("icons/plus.svg"))
}

// Makes a heading.
fn heading(text: &'static str) -> Div {
    // Write it fairly bold.
    div().font_weight(FontWeight::SEMIBOLD).child(text)
}

/// The box shows itself on hover, so the panel stays calm but you can tell that
/// the text can be edited.
fn field_box(id: impl Into<ElementId>, field: &Field, label: &'static str) -> impl IntoElement {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Let it stick out by 10 points on the left and right.
        .mx(px(-10.))
        // Leave 2 points of space above it.
        .mt(px(2.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Fill it with the pointed-at colour while the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
        // Put this inside it:
        .child(
            // The box's text.
            Textarea::new(&field.text)
                // Leave out the toolkit's own box around it.
                .appearance(false)
                // Tell screen readers what the box is for.
                .aria_label(label)
                // Leave no space inside it, on the left and right.
                .px(px(0.))
                // Leave no space inside it, above and below.
                .py(px(0.))
                // Make the text 15 points in size.
                .text_size(px(15.))
                // Make each line 1.4 times as tall as its letters.
                .line_height(relative(1.4))
                // Make the text or picture the softer text colour.
                .text_color(color(TEXT_SOFT)),
        )
}
