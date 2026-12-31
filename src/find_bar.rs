//! The bar at the top of the page for finding and replacing words.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its text boxes, and what they do with Cmd-Z,
    component::input::{Input, InputEvent, InputState, Redo, Undo},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow these from our own files:
use crate::{
    // the box with the story,
    editor::Editor,
    // the way of writing big numbers,
    project::with_commas,
    // and our colours and shapes.
    style::*,
};

/// Asks the page to close the bar.
pub struct FindClosed;

// The bar can send that message.
impl EventEmitter<FindClosed> for FindBar {}

/// The bar, and what is typed in it.
pub struct FindBar {
    // The story it looks in.
    editor: Entity<Editor>,
    // The box for the words to find.
    find: Entity<InputState>,
    // The box for the words to put in their place.
    new: Entity<InputState>,
    // Whether that second box is open.
    replacing: bool,
    // Whether capitals matter.
    match_case: bool,
    // How many replacements Cmd-Z can take back from here,
    done: usize,
    // and how many Cmd-Shift-Z can do again.
    undone: usize,
    // Listens to the story, so that the count stays right.
    _watching: Subscription,
    // Listens to the two boxes.
    _events: [Subscription; 2],
}

// What the bar can do.
impl FindBar {
    /// Makes the bar for a story.
    pub fn new(editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Make the box for the words to find,
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        // and the one for the new words.
        let new = cx.new(|cx| InputState::new(window, cx).placeholder("Replace with"));
        // Listen to them:
        let events = [
            // to the first,
            cx.subscribe_in(&find, window, |bar, _, event, _, cx| match event {
                // when its words change,
                InputEvent::Change => {
                    // Cmd-Z belongs to the box again,
                    bar.forget_done();
                    // and we look for the new words.
                    bar.search(cx);
                }
                // When Enter is pressed, go to the next place, or back with Shift.
                InputEvent::PressEnter { shift, .. } => bar.go(*shift, cx),
                // Ignore anything else.
                _ => {}
            }),
            // and to the second:
            cx.subscribe_in(&new, window, |bar, _, event, window, cx| match event {
                // when its words change, Cmd-Z belongs to the box again.
                InputEvent::Change => bar.forget_done(),
                // When Enter is pressed, replace the words we are at.
                InputEvent::PressEnter { .. } => bar.replace(false, window, cx),
                // Ignore anything else.
                _ => {}
            }),
        ];
        // Put it together:
        Self {
            // watch the story,
            _watching: Self::watch(&editor, window, cx),
            // and keep it,
            editor,
            // with the first box,
            find,
            // the second box,
            new,
            // which is closed,
            replacing: false,
            // no care for capitals,
            match_case: false,
            // nothing replaced,
            done: 0,
            // nothing taken back,
            undone: 0,
            // and go on listening.
            _events: events,
        }
    }

    // Watches a story, to keep the count right.
    fn watch(editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        // When anything in it changes:
        cx.observe_in(editor, window, |bar, editor, window, cx| {
            // If the writer is in the story, Cmd-Z works there,
            if editor.focus_handle(cx).is_focused(window) {
                // so the bar has nothing to take back any more.
                bar.forget_done();
            }
            // Ask for the bar to be drawn again.
            cx.notify();
        })
    }

    /// Another scene is open. Looks for the same words there if the bar is open.
    pub fn show_editor(
        // This object, which we may change.
        &mut self,
        // The new story.
        editor: Entity<Editor>,
        // Whether the bar is open.
        open: bool,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Watch the new story,
        self._watching = Self::watch(&editor, window, cx);
        // and keep it.
        self.editor = editor;
        // What was replaced is in the other scene.
        self.forget_done();
        // If the bar is open:
        if open {
            // Look for the words here.
            self.search(cx);
        }
    }

    /// Gets ready to be typed in. With `words`, those are looked for.
    pub fn open(&mut self, words: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // Cmd-Z belongs to the box at first.
        self.forget_done();
        // In the box:
        self.find.update(cx, |find, cx| {
            // If there are words to look for:
            if let Some(words) = words {
                // Write them in it.
                find.set_value(words, window, cx);
            }
            // Put the cursor there,
            find.focus(window, cx);
            // and select everything, so that typing replaces it.
            find.select_all(window, cx);
        });
        // Look for them.
        self.search(cx);
    }

    /// Goes to the next place, or back to the one before.
    pub fn go(&mut self, back: bool, cx: &mut Context<Self>) {
        // Tell the story.
        self.editor
            // It goes there.
            .update(cx, |editor, cx| editor.go_to_found(back, cx));
    }

    /// How tall the bar is, with the space under it.
    pub fn height(&self) -> f32 {
        // It depends on whether the second box is open.
        self.bar_height() + 8.
    }

    // How tall the bar is by itself.
    fn bar_height(&self) -> f32 {
        // With two boxes it is taller.
        if self.replacing { 84. } else { 44. }
    }

    // Looks for the words in the box.
    fn search(&mut self, cx: &mut Context<Self>) {
        // Take the words,
        let words = self.find.read(cx).value();
        // and whether capitals matter.
        let match_case = self.match_case;
        // Tell the story.
        self.editor
            // It looks for them.
            .update(cx, |editor, cx| editor.search(&words, match_case, cx));
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Forgets the replacements, so that Cmd-Z works on what is typed in the box.
    fn forget_done(&mut self) {
        // There is nothing to take back from here,
        self.done = 0;
        // and nothing to do again.
        self.undone = 0;
    }

    // Opens or closes the second box.
    fn toggle_replacing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Turn it round.
        self.replacing = !self.replacing;
        // Put the cursor in the box that matters now:
        let field = match self.replacing {
            // the one that just opened,
            true => &self.new,
            // or the only one left.
            false => &self.find,
        };
        // It gets the keyboard.
        field.update(cx, |field, cx| field.focus(window, cx));
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Puts the new words in place of the ones we are at, or of all of them.
    fn replace(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Take the new words.
        let new = self.new.read(cx).value();
        // Tell the story.
        let done = self.editor.update(cx, |editor, cx| {
            // It says if anything was replaced.
            editor.replace_found(&new, all, window, cx)
        });
        // If something was:
        if done {
            // Cmd-Z can take it back,
            self.done += 1;
            // and nothing can be done again any more.
            self.undone = 0;
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Looks at a key before the boxes do.
    fn pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Choose what to do with the key:
        match event.keystroke.key.as_str() {
            // Escape closes the bar.
            "escape" => cx.emit(FindClosed),
            // Tab goes to the other box, if it is open.
            "tab" if self.replacing => {
                // See which one has the keyboard.
                let first = self.find.focus_handle(cx).is_focused(window);
                // Take the other.
                let field = if first { &self.new } else { &self.find };
                // Give it the keyboard.
                field.update(cx, |field, cx| field.focus(window, cx));
            }
            // Every other key is for the boxes.
            _ => return,
        }
        // The boxes don't get this one.
        cx.stop_propagation();
    }

    // Takes back a replacement, if that was the last thing done here.
    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If there is one:
        if self.done > 0 {
            // Count it,
            self.done -= 1;
            // on the other side,
            self.undone += 1;
            // and tell the story.
            self.editor.update(cx, |editor, cx| editor.undo(window, cx));
            // The boxes don't get this one.
            cx.stop_propagation();
        }
    }

    // Does a replacement again, if one was taken back.
    fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If there is one:
        if self.undone > 0 {
            // Count it,
            self.undone -= 1;
            // on the other side,
            self.done += 1;
            // and tell the story.
            self.editor.update(cx, |editor, cx| editor.redo(window, cx));
            // The boxes don't get this one.
            cx.stop_propagation();
        }
    }

    // Draws one of the boxes.
    fn field(
        // What is in the bar.
        &self,
        // The name of the box.
        id: &'static str,
        // The box itself.
        field: &Entity<InputState>,
        // What to tell screen readers.
        label: &'static str,
        // The window we are in.
        window: &Window,
        // The connection to the app.
        cx: &App,
        // It gives back a box that more can be put in.
    ) -> impl Clickable + use<> {
        // See if it is being typed in.
        let typing = field.focus_handle(cx).is_focused(window);
        // Start a box.
        div()
            // Give it the name we were given.
            .id(id)
            // Let our tests find it.
            .test_support()
            // Make it 340 points wide,
            .w(px(340.))
            // or less if the window is small.
            .min_w(px(120.))
            // Make it 30 points tall.
            .h(px(30.))
            // Lay its contents out in a line.
            .flex()
            // Line them up along the middle.
            .items_center()
            // Leave 3 points inside it, on the right.
            .pr(px(3.))
            // Round its corners by 6 points.
            .rounded(px(6.))
            // Fill it with the page colour.
            .bg(color(BACKGROUND))
            // Draw a thin line around it,
            .border_1()
            // which is stronger while it is being typed in.
            .border_color(color(if typing { TYPING } else { LINE }))
            // Put this inside it:
            .child(
                // The toolkit's box.
                Input::new(field)
                    // Leave out its own line.
                    .appearance(false)
                    // Tell screen readers what it is for.
                    .aria_label(label)
                    // Make the text 14 points in size.
                    .text_size(px(14.))
                    // Let it take up the free space.
                    .flex_1(),
            )
    }
}

// A small button with a picture. Without `on`, it is faded and does nothing.
fn small_button(
    // Its name.
    id: &'static str,
    // Its picture.
    picture: &'static str,
    // What to tell screen readers.
    label: &'static str,
    // Whether it can be used.
    on: bool,
    // It gives back something that can be clicked.
) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Tell screen readers that it is a button,
        .role(Role::Button)
        // and what it does.
        .aria_label(label)
        // Leave 4 points inside it, on every side.
        .p(px(4.))
        // Never squash or stretch it.
        .flex_none()
        // Round its corners by 6 points.
        .rounded(px(6.))
        // If it can be used:
        .when(on, |button| {
            // Show the hand pointer over it.
            button
                // Like this,
                .cursor_pointer()
                // and fill it while the mouse is over it.
                .hover(|style| style.bg(color(SELECTED)))
        })
        // Put this inside it:
        .child(
            // Its picture,
            icon(picture)
                // 20 points in size,
                .size(px(20.))
                // and faded if it can't be used.
                .text_color(color(if on { TEXT } else { FADED })),
        )
}

// A button with words. Without `on`, it is faded and does nothing.
fn word_button(id: &'static str, label: String, on: bool) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Tell screen readers that it is a button.
        .role(Role::Button)
        // Make it 30 points tall.
        .h(px(30.))
        // Leave 14 points inside it, on the left and right.
        .px(px(14.))
        // Lay its contents out in a line.
        .flex()
        // Never squash or stretch it.
        .flex_none()
        // Line them up along the middle.
        .items_center()
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Fill it with the chosen colour.
        .bg(color(SELECTED))
        // Make the text 13 points in size.
        .text_size(px(13.))
        // Make it a little bold.
        .font_weight(FontWeight::MEDIUM)
        // Fade it if it can't be used.
        .text_color(color(if on { TEXT } else { FADED }))
        // If it can, show the hand pointer over it.
        .when(on, |button| button.cursor_pointer())
        // Write what it does.
        .child(label)
}

// How the bar looks.
impl Render for FindBar {
    // Draws the bar.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // See where we are, and how many places there are.
        let found = self.editor.read(cx).found();
        // See if there is anything to look for.
        let empty = self.find.read(cx).value().is_empty();
        // Say it:
        let count = match found {
            // like “2 of 3”,
            Some((here, all)) => {
                // with commas in big numbers,
                format!(
                    // like this:
                    "{} of {}",
                    // where we are,
                    with_commas(here as u32),
                    // and how many there are.
                    with_commas(all as u32)
                )
            }
            // nothing if nothing is looked for,
            None if empty => String::new(),
            // or that it isn't there.
            None => "No matches".into(),
        };
        // The number for the button that replaces all.
        let all = found.map_or(0, |(_, all)| all);
        // The buttons only work if something was found.
        let on = found.is_some();
        // Choose the arrow:
        let arrow = match self.replacing {
            // it points down when the second box is open,
            true => "icons/chevron-down.svg",
            // and to the side when it is closed.
            false => "icons/chevron-right.svg",
        };
        // The first row:
        let first = div()
            // Make it 30 points tall.
            .h(px(30.))
            // Lay its contents out in a line.
            .flex()
            // Line them up along the middle.
            .items_center()
            // Put the arrow first.
            .child(
                // It opens and closes the second box.
                small_button("find-more", arrow, "Replace", true)
                    // When it is clicked, do that.
                    .on_click(cx.listener(|bar, _, window, cx| bar.toggle_replacing(window, cx))),
            )
            // Then the box for the words,
            .child(
                // with 6 points of space before it,
                self.field("find-words", &self.find, "Find", window, cx)
                    // like this,
                    .ml(px(6.))
                    // and the button for capitals in it.
                    .child(
                        // Start a box.
                        div()
                            // Name it “match-case”.
                            .id("match-case")
                            // Let our tests find it.
                            .test_support()
                            // Tell screen readers that it is a switch,
                            .role(Role::CheckBox)
                            // what it does,
                            .aria_label("Match Case")
                            // and whether it is on.
                            .aria_toggled(self.match_case.into())
                            // Leave 6 points inside it, on the left and right.
                            .px(px(6.))
                            // Leave 2 points inside it, above and below.
                            .py(px(2.))
                            // Never squash or stretch it.
                            .flex_none()
                            // Round its corners by 5 points.
                            .rounded(px(5.))
                            // Make the text 13 points in size.
                            .text_size(px(13.))
                            // Make the text the quiet colour.
                            .text_color(color(TEXT_MUTED))
                            // Show the hand pointer over it.
                            .cursor_pointer()
                            // While it is on:
                            .when(self.match_case, |button| {
                                // Fill it, and make the text stronger.
                                button.bg(color(SELECTED)).text_color(color(TEXT))
                            })
                            // Write a big and a small letter.
                            .child("Aa")
                            // When it is clicked:
                            .on_click(cx.listener(|bar, _, _, cx| {
                                // Turn it round,
                                bar.match_case = !bar.match_case;
                                // and look again.
                                bar.search(cx);
                            })),
                    ),
            )
            // Then how many there are.
            .child(
                // Start a box.
                div()
                    // Name it “find-count”.
                    .id("find-count")
                    // Let our tests find it.
                    .test_support()
                    // Tell screen readers what it says.
                    .aria_label(count.clone())
                    // Leave 16 points of space before it.
                    .ml(px(16.))
                    // Let it take up the free space.
                    .flex_1()
                    // Never break it into two lines.
                    .whitespace_nowrap()
                    // Make the text 13 points in size.
                    .text_size(px(13.))
                    // Make the text the quiet colour.
                    .text_color(color(TEXT_MUTED))
                    // Write it.
                    .child(count),
            )
            // Then the arrow up,
            .child(
                // which goes back,
                small_button(
                    // its name,
                    "find-previous",
                    // its picture,
                    "icons/chevron-up.svg",
                    // what it does,
                    "Previous match",
                    // and whether it can be used,
                    on,
                )
                // when it is clicked.
                .on_click(cx.listener(|bar, _, _, cx| bar.go(true, cx))),
            )
            // the arrow down,
            .child(
                // which goes on,
                small_button("find-next", "icons/chevron-down.svg", "Next match", on)
                    // with 4 points of space before it,
                    .ml(px(4.))
                    // when it is clicked,
                    .on_click(cx.listener(|bar, _, _, cx| bar.go(false, cx))),
            )
            // and the X,
            .child(
                // which closes the bar,
                small_button("find-close", "icons/x.svg", "Close Find", true)
                    // with 8 points of space before it,
                    .ml(px(8.))
                    // when it is clicked.
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FindClosed))),
            );
        // Start a box.
        div()
            // Name it “find-bar”.
            .id("find-bar")
            // Let our tests find it.
            .test_support()
            // Look at keys before the boxes do.
            .capture_key_down(cx.listener(|bar, event: &KeyDownEvent, window, cx| {
                // They may be for the bar.
                bar.pressed(event, window, cx)
            }))
            // Cmd-Z takes back a replacement before the boxes get it,
            .capture_action(cx.listener(|bar, _: &Undo, window, cx| bar.undo(window, cx)))
            // and Cmd-Shift-Z does it again.
            .capture_action(cx.listener(|bar, _: &Redo, window, cx| bar.redo(window, cx)))
            // A click on a button leaves the keyboard in the box it was in.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            // Make it as wide as it can be,
            .w_full()
            // but never wider than 872 points.
            .max_w(px(872.))
            // Make it as tall as it has to be.
            .h(px(self.bar_height()))
            // Never squash or stretch it.
            .flex_none()
            // Leave 6 points inside it, on the left and right.
            .px(px(6.))
            // Leave 7 points inside it, at the top.
            .pt(px(7.))
            // Fill it with the panel colour.
            .bg(color(CARD))
            // Put the first row in it.
            .child(first)
            // If the second box is open:
            .when(self.replacing, |bar| {
                // Put the second row in.
                bar.child(
                    // Start a box.
                    div()
                        // Leave 10 points of space above it,
                        .mt(px(10.))
                        // and line it up with the first box.
                        .ml(px(34.))
                        // Lay its contents out in a line.
                        .flex()
                        // Line them up along the middle.
                        .items_center()
                        // Put the box for the new words in it.
                        .child(self.field("new-words", &self.new, "Replace with", window, cx))
                        // Then the button for the words we are at,
                        .child(
                            // which replaces them,
                            word_button("replace", "Replace".into(), on)
                                // with 16 points of space before it,
                                .ml(px(16.))
                                // when it is clicked,
                                .on_click(cx.listener(|bar, _, window, cx| {
                                    // like this.
                                    bar.replace(false, window, cx)
                                })),
                        )
                        // and the button for all of them.
                        .child(
                            // It says how many there are,
                            word_button("replace-all", all_label(all), on)
                                // with 8 points of space before it,
                                .ml(px(8.))
                                // and replaces them when it is clicked.
                                .on_click(cx.listener(|bar, _, window, cx| {
                                    // Like this.
                                    bar.replace(true, window, cx)
                                })),
                        ),
                )
            })
    }
}

// What the button for all of them says.
fn all_label(all: usize) -> String {
    // Look at how many there are:
    match all {
        // without any, no number,
        0 => "Replace all".into(),
        // and otherwise the number, with commas if it is big.
        _ => format!("Replace all {}", with_commas(all as u32)),
    }
}
