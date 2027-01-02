//! Typewriter mode: the line being written stays in the middle of the window,
//! and only its paragraph is bright. The box for the story does both. This
//! draws the page around it.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // the box to type a name in,
    component::input::Input,
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow our colours and the writing page.
use crate::{
    // These are the colours,
    style::*,
    // and this is the page, with the width of its text.
    writing::{COLUMN, Shown, WritingPage},
};

/// The strip above the page, with the project's title.
const TOP: f32 = 44.;
/// Room for the scene's name above its first line.
const NAME: f32 = 70.;

// What the writing page can do in typewriter mode.
impl WritingPage {
    // Turns it on or off.
    pub fn toggle_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If a character isn't safe yet, stay there.
        if !self.leave_characters(window, cx) {
            // Stop here.
            return;
        }
        // Take the opposite of what it is now.
        let on = !self.project.typewriter();
        // It is for writing, so go back to the open scene.
        self.shown = Shown::Scene;
        // Save the choice. If that fails:
        if let Err(problem) = self.project.set_typewriter(on) {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
        // Close any open menu.
        self.cancel(window, cx);
        // Take another handle on the box for the story.
        let editor = self.editor().clone();
        // Tell it too.
        editor.update(cx, |editor, cx| editor.set_typewriter(on, cx));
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

    // Draws the page in typewriter mode.
    pub(crate) fn typewriter_page(
        // This object.
        &self,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back something to draw.
    ) -> impl IntoElement + use<> {
        // Take another handle on the box for the story,
        let editor = self.editor().clone();
        // and one more for drawing the name,
        let story = editor.clone();
        // and one on the box for the name.
        let name = self.name().clone();
        // See how much of the window the bar for finding words takes.
        let bar = match self.finding {
            // It is this tall when it is open,
            true => self.find_bar.read(cx).height(),
            // and not there when it is closed.
            false => 0.,
        };
        // Start a box.
        div()
            // Name it “typewriter”.
            .id("typewriter")
            // Let our tests find it.
            .test_support()
            // Make it as wide as it can be.
            .w_full()
            // Make it as tall as the window, without the strip at the top.
            .h(window.viewport_size().height - px(TOP + bar))
            // Hide anything that sticks out.
            .overflow_hidden()
            // Lay its contents out in a line.
            .flex()
            // Keep them in the centre.
            .justify_center()
            // Leave 24 points inside it, on the left and right.
            .px(px(24.))
            // When the mouse is pressed beside the text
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
            // When the writer scrolls beside the text:
            .on_scroll(cx.listener(|page, event: &ScrollEvent, _, cx| {
                // Take another handle on the box for the story.
                let editor = page.editor().clone();
                // Scroll it.
                editor.update(cx, |editor, cx| editor.scroll_by(event, cx));
            }))
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Let things inside be placed from its corners.
                    .relative()
                    // Make it as wide as it can be.
                    .w_full()
                    // The lines are as long as on the usual page.
                    .max_w(px(COLUMN))
                    // Make it as tall as it can be.
                    .h_full()
                    // Put the story in it.
                    .child(editor)
                    // The scene's name moves with the text, so it is placed after it:
                    .child(
                        // An empty drawing, with the name in it.
                        canvas(
                            // Before it is drawn:
                            move |bounds, window, cx| {
                                // Find where the text starts now.
                                let top = story.read(cx).text_top() - px(NAME);
                                // Make the name.
                                let mut name = scene_name(&name).into_any_element();
                                // Put it just above the text,
                                name.prepaint_as_root(
                                    // starting at the left,
                                    point(bounds.left(), top),
                                    // with all of the width.
                                    size(bounds.size.width.into(), AvailableSpace::MinContent),
                                    // This needs the window,
                                    window,
                                    // and the app.
                                    cx,
                                );
                                // Keep it for drawing.
                                name
                            },
                            // Then draw it.
                            |_, mut name, window, cx| name.paint(window, cx),
                        )
                        // Place it freely, on top of the rest.
                        .absolute()
                        // Stretch it over the whole area.
                        .inset_0(),
                    ),
            )
    }
}

// Makes the faded name of the scene.
fn scene_name(name: &Entity<gpui_kit::component::input::InputState>) -> impl IntoElement {
    // Start a box.
    div()
        // Clicks on it aren't for the story behind it.
        .block_mouse_except_scroll()
        // Make it as wide as it can be.
        .w_full()
        // Put this inside it:
        .child(
            // The box for the scene's name.
            Input::new(name)
                // Leave out the toolkit's own box around it.
                .appearance(false)
                // Tell screen readers it is “Scene name”.
                .aria_label("Scene name")
                // Make it 52 points tall.
                .h(px(52.))
                // Centre the text.
                .text_center()
                // Make the text or picture the faded colour.
                .text_color(color(FADED))
                // Make the text 40 points in size.
                .text_size(px(40.))
                // Make each line 52 points tall.
                .line_height(px(52.)),
        )
}
