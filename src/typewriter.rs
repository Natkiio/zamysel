//! Typewriter mode: the line being written stays in the middle of the window,
//! and only its paragraph is bright.
//!
//! The text field can't scroll past its first or last line. So near the ends,
//! the whole field moves up or down in the window to make up the difference.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its ready-made pieces:
    component::{
        // finding lines in a text,
        RopeExt as _,
        // the boxes to type in, and colours for parts of a text,
        input::{Input, TextDecoration, Textarea, TextareaState},
    },
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow our colours and the writing page.
use crate::{style::*, writing::WritingPage};

/// The strip above the page, with the project's title.
const TOP: f32 = 44.;
/// The space the text field keeps above and below its text.
const PADDING: f32 = 8.;
// How tall a line of the story is.
const LINE: f32 = 20. * 1.45;
/// Room for the scene's name above its first line.
const NAME: f32 = 70.;

// Let it start empty.
#[derive(Default)]
// What typewriter mode has to remember.
pub struct Typewriter {
    /// Where the text was scrolled to by hand. Writing lets go of it.
    held: Option<f32>,
    /// The cursor, the text's length and the field's scrolling, when last drawn.
    drawn: Option<(usize, usize, f32)>,
}

/// Where the text goes in the page.
#[derive(Clone, Copy, PartialEq)]
// Where the text goes on the page.
struct Place {
    /// The line the cursor is on, and how many there are, as they wrap.
    row: usize,
    // How many lines the text takes up on the screen.
    rows: usize,
    /// From the top of the page to the top of the text.
    text: f32,
    /// The part of that done by scrolling the field. Moving it does the rest.
    scroll: f32,
    // How tall the space for the text is.
    height: f32,
}

// How the place is worked out.
impl Place {
    // Works it out from the cursor.
    fn new(editor: &TextareaState, held: Option<f32>, window: &Window) -> Self {
        // Look at the lines as they are on the screen.
        let lines = editor.display_map();
        // Find the line the cursor is on.
        let row = lines.offset_to_display_row(editor.cursor(), false);
        // Count the lines.
        let rows = lines.display_row_count().max(row + 1);
        // Measure the window.
        let window_height = f32::from(window.viewport_size().height);
        // Take off the bar at the top.
        let height = window_height - TOP;
        // A way to find where the text goes if this line is in the middle.
        let with_middle_line = |row: usize| window_height / 2. - TOP - (row as f32 + 0.5) * LINE;
        // Choose where the text goes:
        let text = match held {
            // after scrolling, where it was left, but never past either end,
            Some(text) => text.clamp(with_middle_line(rows - 1), with_middle_line(0)),
            // and otherwise with the cursor's line in the middle.
            None => with_middle_line(row),
        }
        // Use whole points, so the letters stay sharp.
        .round();
        // Find the furthest the box can scroll.
        let furthest = (height - 2. * PADDING - rows as f32 * LINE).min(0.);
        // Make a new one with:
        Self {
            // the cursor's line,
            row,
            // the number of lines,
            rows,
            // where the text goes,
            text,
            // how far to scroll the box, but never past its ends,
            scroll: (text - PADDING).clamp(furthest, 0.),
            // and how tall it is.
            height,
        }
    }

    /// Where the top of the text field goes.
    fn field(&self) -> f32 {
        // Take off the space at the top and what was scrolled.
        self.text - PADDING - self.scroll
    }
}

// What the writing page can do in typewriter mode.
impl WritingPage {
    // Turns it on or off.
    pub fn toggle_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Take the opposite of what it is now.
        let on = !self.project.typewriter();
        // Save the choice. If that fails:
        if let Err(problem) = self.project.set_typewriter(on) {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
        // Close any open menu.
        self.cancel(window, cx);
        // Forget where the text was.
        self.typewriter = Typewriter::default();
        // If it was turned off:
        if !on {
            // Work out where the text is now.
            let place = Place::new(self.editor().read(cx), None, window);
            // In the editor:
            self.editor().clone().update(cx, |editor, cx| {
                // stop fading the other paragraphs,
                editor.set_decorations(Vec::new(), cx);
                // go back to the usual scrolling,
                editor.set_cursor_surrounding_lines(None, window, cx);
                // bring back the usual scrollbar,
                editor.set_scrollbar_renderer(None);
                // and stay at the same place in the text.
                editor.set_scroll_y_f64(place.scroll.into(), cx);
            });
        }
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Tells whether it is on.
    pub fn typewriter_on(&self) -> bool {
        // The project remembers this.
        self.project.typewriter()
    }

    /// Another scene was opened, or the text changed: go back to the cursor.
    pub(crate) fn follow_cursor(&mut self) {
        // Let go of the text, so that it follows the cursor.
        self.typewriter.held = None;
    }

    /// Gets the text field ready, so it's drawn in the right place first time.
    fn place_text(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Place {
        // Take another handle on the editor.
        let editor = self.editor().clone();
        // A shorter name for what we remember.
        let typewriter = &mut self.typewriter;
        // Read two things from the editor:
        let (state, scrolled) = {
            // Look at it,
            let editor = editor.read(cx);
            // take the cursor's place and the text's length,
            let state = (editor.cursor(), editor.text().len());
            // and how far it is scrolled.
            (state, editor.scroll_y_f64() as f32)
        };
        // Work out whether the writer did something:
        let moved = typewriter
            // compare with what we drew last,
            .drawn
            // and see if the cursor or the length is different.
            .is_none_or(|(cursor, len, _)| (cursor, len) != state);
        // Selecting past the edge with the mouse scrolls the field by itself.
        if let (Some(held), Some((_, _, before))) = (&mut typewriter.held, typewriter.drawn)
            // and the cursor moved,
            && moved
        {
            // move the text by as much as the editor scrolled.
            *held += scrolled - before;
        }
        // Work out where the text goes.
        let place = Place::new(editor.read(cx), typewriter.held, window);
        // Don't remember scrolling past the ends.
        typewriter.held = typewriter.held.map(|_| place.text);
        // Remember what we are drawing.
        typewriter.drawn = Some((state.0, state.1, place.scroll));

        // In the editor:
        editor.update(cx, |editor, cx| {
            // Look at the text,
            let text = editor.text();
            // and at what is selected.
            let selected = editor.selected_range();
            // Find where the first selected paragraph starts,
            let start = text.line_start_offset(text.offset_to_point(selected.start).row);
            // and where the last one ends.
            let end = text.line_end_offset(text.offset_to_point(selected.end).row);
            // The colour for the paragraph being written: white.
            let bright = HighlightStyle::color(rgb(TEXT).into());
            // Give it that colour. The rest stays faded.
            editor.set_decorations(vec![TextDecoration::new(start..end, bright)], cx);
            // Stop the editor from scrolling to keep lines around the cursor.
            editor.set_cursor_surrounding_lines(Some(0), window, cx);
            // The field moves, so its scrollbar would be in the wrong place.
            editor
                // Hide its scrollbar by drawing nothing there.
                .set_scrollbar_renderer(Some(std::rc::Rc::new(|_, _, _| Empty.into_any_element())));
            // Moving the cursor would otherwise make the field scroll to it.
            if moved || (scrolled - place.scroll).abs() > 0.5 {
                // Scroll it to the right place.
                editor.set_scroll_y_f64(place.scroll.into(), cx);
            }
        });
        // Hand back the place.
        place
    }

    // Draws the page in typewriter mode.
    pub(crate) fn typewriter_page(
        // This object, which we may change.
        &mut self,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back something to draw.
    ) -> impl IntoElement + use<> {
        // Work out where the text goes.
        let place = self.place_text(window, cx);
        // Take another handle on the editor.
        let editor = self.editor().clone();
        // Take a loose handle on the page, for later.
        let page = cx.entity().downgrade();
        // Remember where the text is held, if it is.
        let held = self.typewriter.held;
        // Start a box.
        div()
            // Name it “typewriter”.
            .id("typewriter")
            // Let our tests find it.
            .test_support()
            // Let things inside be placed from its corners.
            .relative()
            // Make it as wide as it can be.
            .w_full()
            // Make it as tall as the space for the text.
            .h(px(place.height))
            // Hide anything that sticks out.
            .overflow_hidden()
            // Lay its contents out in a line.
            .flex()
            // Keep them in the centre.
            .justify_center()
            // Leave 24 points inside it, on the left and right.
            .px(px(24.))
            // Clicking shouldn't move the text away from under the mouse.
            .capture_any_mouse_down(cx.listener(move |page, _, _, _| {
                // hold the text where it is.
                page.typewriter.held = Some(place.text);
            }))
            // Look at each key first:
            .capture_key_down(cx.listener(|page, _, window, cx| {
                // If the writer is typing in the story,
                if page.editor().focus_handle(cx).is_focused(window) {
                    // follow the cursor again.
                    page.follow_cursor();
                    // Ask for this to be drawn again.
                    cx.notify();
                }
            }))
            // When the mouse is pressed
            .on_mouse_down(
                // with the left button:
                MouseButton::Left,
                // look at the click:
                cx.listener(|page, _, window, cx| {
                    // If nothing else has used it:
                    if !window.default_prevented() {
                        // Put the cursor back in the story.
                        page.focus_editor(window, cx);
                        // Leave the keyboard where it is.
                        window.prevent_default();
                    }
                }),
            )
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Let things inside be placed from its corners.
                    .relative()
                    // Make it as wide as it can be.
                    .w_full()
                    // Never let it be wider than 714 points.
                    .max_w(px(714.))
                    // Make it as tall as it can be.
                    .h_full()
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Place it freely, on top of the rest.
                            .absolute()
                            // Put the scene's name just above the text.
                            .top(px(place.text - NAME))
                            // Make it as wide as it can be.
                            .w_full()
                            // Make the text or picture the faded grey.
                            .text_color(rgb(FADED))
                            // Put this inside it:
                            .child(
                                // The box for the scene's name.
                                Input::new(self.name())
                                    // Leave out the toolkit's own box around it.
                                    .appearance(false)
                                    // Tell screen readers it is “Scene name”.
                                    .aria_label("Scene name")
                                    // Make it 52 points tall.
                                    .h(px(52.))
                                    // Centre the text.
                                    .text_center()
                                    // Make the text or picture the faded grey.
                                    .text_color(rgb(FADED))
                                    // Make the text 40 points in size.
                                    .text_size(px(40.))
                                    // Make each line 52 points tall.
                                    .line_height(px(52.)),
                            ),
                    )
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Place it freely, on top of the rest.
                            .absolute()
                            // Put the text where we worked out.
                            .top(px(place.field()))
                            // Make it as wide as it can be.
                            .w_full()
                            // Make it as tall as its space.
                            .h(px(place.height))
                            // Put this inside it:
                            .child(
                                // The story itself.
                                Textarea::new(&editor)
                                    // Leave out the toolkit's own box around it.
                                    .appearance(false)
                                    // Tell screen readers it is “Scene”.
                                    .aria_label("Scene")
                                    // Make it as tall as its space.
                                    .h(relative(1.))
                                    // Make the text or picture the faded grey.
                                    .text_color(rgb(FADED))
                                    // Make the text 20 points in size.
                                    .text_size(px(20.))
                                    // Make each line 1.45 times as tall as its letters.
                                    .line_height(relative(1.45)),
                            ),
                    ),
            )
            // Lines can wrap differently once drawn, as when the window changes
            // size. If the text belongs somewhere else now, draw it again.
            .child(
                // An empty drawing, only used to check our sums:
                canvas(
                    // before it is drawn:
                    move |_, window, cx| {
                        // If the text should be somewhere else by now,
                        if Place::new(editor.read(cx), held, window) != place {
                            // as soon as this drawing is done,
                            window.defer(cx, move |_, cx| {
                                // ask for another one.
                                let _ = page.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    // There is nothing to draw.
                    |_, _, _, _| {},
                )
                // Place it freely, on top of the rest.
                .absolute()
                // Give it no size, so it is never seen.
                .size_0(),
            )
            // On top, so scrolling moves the page rather than the text field.
            .child(
                // Start a box.
                div()
                    // Name it “typewriter-scroll”.
                    .id("typewriter-scroll")
                    // Place it freely, on top of the rest.
                    .absolute()
                    // Stretch it over the whole area.
                    .inset_0()
                    // When the writer scrolls:
                    .on_scroll(cx.listener(move |page, event: &ScrollEvent, _, cx| {
                        // See how far, in points.
                        let by = f32::from(event.delta.pixel_delta(px(LINE)).y);
                        // Start from where the text is now.
                        let from = page.typewriter.held.unwrap_or(place.text);
                        // Hold the text at the new place.
                        page.typewriter.held = Some(from + by);
                        // Let nothing else react to this.
                        cx.stop_propagation();
                        // Ask for this to be drawn again.
                        cx.notify();
                    })),
            )
    }
}
