//! The panel on the right: the idea, tags and notes for the open scene.

use gpui_kit::{
    component::{
        Sizable as _,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};

use crate::{notes::SceneNotes, style::*, tags};

/// The writer changed something in the panel.
pub struct Changed;

impl EventEmitter<Changed> for ScenePanel {}

/// The writer clicked a tag, to see the scenes that have it.
pub struct TagClicked(pub String);

impl EventEmitter<TagClicked> for ScenePanel {}

/// The writer finished adding tags.
pub struct TagsDone;

impl EventEmitter<TagsDone> for ScenePanel {}

pub struct ScenePanel {
    /// Shown under Goals, but saved with the notes.
    goal: Option<u32>,
    tags: Vec<String>,
    /// Every tag in the project, to suggest.
    all_tags: Vec<(String, usize)>,
    /// Only scenes with this tag are being shown.
    shown_tag: Option<String>,
    adding: Option<Adding>,
    idea: Field,
    notes: Vec<Field>,
    /// Nothing is written to disk until the writer changes something.
    changed: bool,
}

struct Field {
    text: Entity<TextareaState>,
    _events: Subscription,
}

/// A tag being typed.
struct Adding {
    field: Entity<InputState>,
    /// The suggestion Enter will pick. The last one is what was typed.
    chosen: usize,
    _events: Subscription,
}

impl ScenePanel {
    pub fn new(notes: SceneNotes, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            goal: notes.goal,
            tags: notes.tags,
            all_tags: Vec::new(),
            shown_tag: None,
            adding: None,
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

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    pub fn show_tags(
        &mut self,
        all: Vec<(String, usize)>,
        shown: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if (&self.all_tags, &self.shown_tag) != (&all, &shown) {
            (self.all_tags, self.shown_tag) = (all, shown);
            cx.notify();
        }
    }

    fn start_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Tag"));
        field.update(cx, |field, cx| field.focus(window, cx));
        let events = cx.subscribe_in(&field, window, |panel, _, event, window, cx| match event {
            InputEvent::Change => {
                if let Some(adding) = &mut panel.adding {
                    adding.chosen = 0;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                let choices = panel.choices(cx);
                let chosen = panel.adding.as_ref().map_or(0, |adding| adding.chosen);
                match choices.get(chosen) {
                    Some((tag, _)) if !panel.typed(cx).is_empty() || chosen > 0 => {
                        panel.add_tags(&tag.clone(), window, cx)
                    }
                    _ => panel.stop_adding(cx),
                }
            }
            InputEvent::Blur => {
                panel.adding = None;
                cx.notify();
            }
            _ => {}
        });
        self.adding = Some(Adding {
            field,
            chosen: 0,
            _events: events,
        });
        cx.notify();
    }

    fn stop_adding(&mut self, cx: &mut Context<Self>) {
        self.adding = None;
        cx.emit(TagsDone);
        cx.notify();
    }

    fn typed(&self, cx: &App) -> String {
        let field = self.adding.as_ref().map(|adding| adding.field.read(cx));
        field.map_or(String::new(), |field| field.value().trim().to_string())
    }

    /// Tags to pick from, with how many scenes have each. What was typed comes
    /// last, without a number, unless it's already one of them.
    fn choices(&self, cx: &App) -> Vec<(String, Option<usize>)> {
        let typed = self.typed(cx);
        let mut choices: Vec<_> = tags::suggest(&self.all_tags, &typed, &self.tags)
            .into_iter()
            .map(|(tag, count)| (tag, Some(count)))
            .collect();
        let new = tags::split(&typed);
        let known = |tag: &String| {
            tags::has(&self.tags, tag) || choices.iter().any(|(other, _)| tags::same(other, tag))
        };
        if !new.iter().all(known) {
            choices.push((new.join(", "), None));
        }
        choices
    }

    fn add_tags(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        for tag in tags::split(typed) {
            if !tags::has(&self.tags, &tag) {
                // Keep to the spelling used in other scenes.
                let used = self
                    .all_tags
                    .iter()
                    .find(|(used, _)| tags::same(used, &tag));
                self.tags.push(used.map_or(tag, |(used, _)| used.clone()));
            }
        }
        self.changed = true;
        // Ready for another one.
        if let Some(adding) = &mut self.adding {
            adding.chosen = 0;
            adding.field.update(cx, |field, cx| {
                field.set_value("", window, cx);
                field.focus(window, cx);
            });
        }
        cx.emit(Changed);
        cx.notify();
    }

    fn remove_tag(&mut self, tag: &str, cx: &mut Context<Self>) {
        self.tags.retain(|other| other != tag);
        self.changed = true;
        cx.emit(Changed);
        cx.emit(TagsDone);
        cx.notify();
    }

    fn tag_pill(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tag = self.tags[index].clone();
        let on = self.shown_tag.as_ref().is_some_and(|s| tags::same(s, &tag));
        let (back, front) = pill_colours(on);
        let (clicked, removed) = (tag.clone(), tag.clone());
        pill(("tag", index), on)
            .group("tag")
            .relative()
            .max_w_full()
            .child(div().truncate().child(tag))
            // Shown over the end of the tag, so nothing moves.
            .child(
                div()
                    .id(("remove-tag", index))
                    .test_support()
                    .absolute()
                    .right(px(3.))
                    .top(px(3.))
                    .p(px(3.))
                    .rounded_full()
                    .bg(rgb(back))
                    .opacity(0.)
                    .group_hover("tag", |style| style.opacity(1.))
                    .child(icon("icons/x.svg").size(px(14.)).text_color(rgb(front)))
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        cx.stop_propagation();
                        panel.remove_tag(&removed, cx)
                    })),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TagClicked(clicked.clone()))))
    }

    /// The box to type a tag in, with suggestions under it.
    fn tag_field(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let adding = self.adding.as_ref()?;
        let choices = self.choices(cx);
        let count = choices.len();
        let typed_nothing = self.typed(cx).is_empty();
        let rows = choices.into_iter().enumerate().map(|(i, (tag, scenes))| {
            let label = match scenes {
                Some(_) => tag.clone(),
                None => format!("Add “{tag}”"),
            };
            let chosen = i == adding.chosen && !(typed_nothing && i == 0);
            tag_row(("suggestion", i), label, scenes)
                .when(chosen, |row| row.bg(rgb(SELECTED)))
                // Keep the keyboard in the box, or it would close first.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |panel, _, window, cx| panel.add_tags(&tag, window, cx)))
        });
        let list = popup().w(px(200.)).children(rows);
        Some(
            div()
                .relative()
                .flex_1()
                .min_w(px(96.))
                .h(px(26.))
                .rounded_full()
                .bg(rgb(BACKGROUND))
                .border_1()
                .border_color(rgb(TEXT_MUTED))
                .capture_key_down(cx.listener(move |panel, event: &KeyDownEvent, _, cx| {
                    let Some(adding) = &mut panel.adding else {
                        return;
                    };
                    match event.keystroke.key.as_str() {
                        "down" => adding.chosen = (adding.chosen + 1).min(count.max(1) - 1),
                        "up" => adding.chosen = adding.chosen.saturating_sub(1),
                        "escape" => panel.stop_adding(cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(
                    Input::new(&adding.field)
                        .small()
                        .appearance(false)
                        .aria_label("New tag")
                        .h(px(24.))
                        .px(px(10.))
                        .py(px(0.))
                        .text_size(px(14.)),
                )
                .when(count > 0, |field| {
                    field.child(div().absolute().top(px(30.)).left_0().child(deferred(
                        anchored().snap_to_window_with_margin(px(28.)).child(list),
                    )))
                }),
        )
    }

    /// What to save, or `None` if nothing has been changed.
    pub fn to_save(&self, cx: &App) -> Option<String> {
        let text = |field: &Field| field.text.read(cx).value().to_string();
        self.changed.then(|| {
            SceneNotes {
                goal: self.goal,
                tags: self.tags.clone(),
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
        let pills: Vec<_> = (0..self.tags.len()).map(|i| self.tag_pill(i, cx)).collect();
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
                    .child(section("Tags").child(add_button("add-tag").on_click(
                        cx.listener(|panel, _, window, cx| panel.start_adding(window, cx)),
                    )))
                    .when(!self.tags.is_empty() || self.adding.is_some(), |body| {
                        body.child(
                            div()
                                .mt(px(8.))
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(pills)
                                .children(self.tag_field(cx)),
                        )
                    })
                    .child(section("Notes").child(
                        add_button("add-note").on_click(
                            cx.listener(|panel, _, window, cx| panel.add_note(window, cx)),
                        ),
                    ))
                    .children(
                        self.notes
                            .iter()
                            .enumerate()
                            .map(|(i, note)| field_box(("note", i), note, "Note")),
                    ),
            )
    }
}

/// A line, then a heading with room for a button.
fn section(title: &'static str) -> Div {
    div()
        .mt(px(16.))
        .pt(px(12.))
        .border_t_1()
        .border_color(rgb(LINE))
        .flex()
        .items_center()
        .justify_between()
        .child(heading(title))
}

fn add_button(id: &'static str) -> impl Clickable {
    div()
        .id(id)
        .test_support()
        .p(px(3.))
        .mr(px(-3.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(HOVER)))
        .child(icon("icons/plus.svg"))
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
