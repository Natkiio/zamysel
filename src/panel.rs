//! The panel on the right: the idea and notes for the open scene.

use gpui_kit::{
    component::input::{InputEvent, Textarea, TextareaState},
    prelude::*,
    *,
};

use crate::{notes::SceneNotes, style::*};

/// The writer changed something in the panel.
pub struct Changed;

impl EventEmitter<Changed> for ScenePanel {}

pub struct ScenePanel {
    /// Shown under Goals, but saved with the notes.
    goal: Option<u32>,
    idea: Field,
    notes: Vec<Field>,
    /// Nothing is written to disk until the writer changes something.
    changed: bool,
}

struct Field {
    text: Entity<TextareaState>,
    _events: Subscription,
}

impl ScenePanel {
    pub fn new(notes: SceneNotes, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            goal: notes.goal,
            idea: Self::field(notes.idea, "What is this scene about?", window, cx),
            notes: notes
                .notes
                .into_iter()
                .map(|note| Self::note(note, window, cx))
                .collect(),
            changed: false,
        }
    }

    fn note(text: String, window: &mut Window, cx: &mut Context<Self>) -> Field {
        Self::field(text, "Write a note…", window, cx)
    }

    /// A text box that grows as you write in it.
    fn field(
        text: String,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Field {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 10_000)
                .placeholder(placeholder)
                .default_value(text)
        });
        let events = cx.subscribe(&text, |panel, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                panel.changed = true;
                cx.emit(Changed);
            }
        });
        Field {
            text,
            _events: events,
        }
    }

    pub fn goal(&self) -> Option<u32> {
        self.goal
    }

    pub fn set_goal(&mut self, goal: Option<u32>) {
        self.changed |= goal != self.goal;
        self.goal = goal;
    }

    /// What to save, or `None` if nothing has been changed.
    pub fn to_save(&self, cx: &App) -> Option<String> {
        let text = |field: &Field| field.text.read(cx).value().to_string();
        self.changed.then(|| {
            SceneNotes {
                goal: self.goal,
                idea: text(&self.idea),
                notes: self.notes.iter().map(text).collect(),
            }
            .to_text()
        })
    }

    fn add_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Use an empty note that's already there before making another.
        let empty = self
            .notes
            .iter()
            .position(|note| note.text.read(cx).value().trim().is_empty());
        let index = empty.unwrap_or_else(|| {
            self.notes.push(Self::note(String::new(), window, cx));
            self.notes.len() - 1
        });
        self.notes[index]
            .text
            .update(cx, |note, cx| note.focus(window, cx));
        cx.notify();
    }
}

impl Render for ScenePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("scene-panel")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .mx(px(16.))
                    .pt(px(12.))
                    .pb(px(6.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child("This scene"),
            )
            .child(
                div()
                    .id("panel-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(16.))
                    .child(heading("The idea"))
                    .child(field_box("idea", &self.idea, "The idea"))
                    .child(
                        div()
                            .mt(px(16.))
                            .pt(px(12.))
                            .border_t_1()
                            .border_color(rgb(LINE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(heading("Notes"))
                            .child(
                                div()
                                    .id("add-note")
                                    .test_support()
                                    .p(px(3.))
                                    .mr(px(-3.))
                                    .rounded(px(6.))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(HOVER)))
                                    .child(icon("icons/plus.svg"))
                                    .on_click(cx.listener(|panel, _, window, cx| {
                                        panel.add_note(window, cx)
                                    })),
                            ),
                    )
                    .children(
                        self.notes
                            .iter()
                            .enumerate()
                            .map(|(i, note)| field_box(("note", i), note, "Note")),
                    ),
            )
    }
}

fn heading(text: &'static str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text)
}

/// The box shows itself on hover, so the panel stays calm but you can tell that
/// the text can be edited.
fn field_box(id: impl Into<ElementId>, field: &Field, label: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .mx(px(-10.))
        .mt(px(2.))
        .rounded(px(6.))
        .hover(|style| style.bg(rgb(HOVER)))
        .child(
            Textarea::new(&field.text)
                .appearance(false)
                .aria_label(label)
                .px(px(0.))
                .py(px(0.))
                .text_size(px(15.))
                .line_height(relative(1.4))
                .text_color(rgb(TEXT_SOFT)),
        )
}
