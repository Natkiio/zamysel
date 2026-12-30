//! Stats and Goals, folded at the bottom of the right panel so they don't
//! distract from the writing.

use gpui_kit::{
    component::input::{Input, InputEvent, InputState},
    prelude::*,
    *,
};
use jiff::civil::Date;

use crate::{
    goals::{self, Goals},
    project::with_commas,
    stats::Stats,
    style::*,
};

pub enum ProgressEvent {
    GoalsChanged(Goals),
    /// The writer pressed Enter, so go back to the page.
    Done,
}

impl EventEmitter<ProgressEvent> for Progress {}

/// The numbers to show. The writing page sends new ones as they change.
#[derive(Clone, Copy, PartialEq)]
pub struct Numbers {
    pub scene: Stats,
    pub project_words: u32,
    pub today: Date,
}

pub struct Progress {
    numbers: Numbers,
    goals: Goals,
    stats_open: bool,
    goals_open: bool,
    scene_goal: Entity<InputState>,
    project: Entity<InputState>,
    deadline: Entity<InputState>,
    _events: Vec<Subscription>,
}

impl Progress {
    pub fn new(
        numbers: Numbers,
        goals: Goals,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let [scene_goal, project, deadline] = labels(&goals);
        let mut field = |text: String, placeholder: &'static str| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(text)
            })
        };
        let scene_goal = field(scene_goal, "goal");
        let project = field(project, "goal");
        let deadline = field(deadline, "DD/MM/YYYY");
        let events = [&scene_goal, &project, &deadline]
            .map(|field| cx.subscribe_in(field, window, Self::typed))
            .into();
        Self {
            numbers,
            goals,
            stats_open: false,
            goals_open: false,
            scene_goal,
            project,
            deadline,
            _events: events,
        }
    }

    pub fn show(&mut self, numbers: Numbers, cx: &mut Context<Self>) {
        if self.numbers != numbers {
            self.numbers = numbers;
            cx.notify();
        }
    }

    /// Another scene is open, with its own goal.
    pub fn show_scene(
        &mut self,
        numbers: Numbers,
        goal: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.numbers = numbers;
        self.goals.scene = goal;
        self.tidy(window, cx);
    }

    fn typed(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => self.read_goals(cx),
            InputEvent::PressEnter { .. } => {
                self.tidy(window, cx);
                cx.emit(ProgressEvent::Done);
            }
            InputEvent::Blur => self.tidy(window, cx),
            _ => {}
        }
    }

    /// Takes whatever makes sense so far. Anything else leaves the goal alone.
    fn read_goals(&mut self, cx: &mut Context<Self>) {
        let text = |field: &Entity<InputState>| field.read(cx).value();
        let old = self.goals;
        let goals = Goals {
            scene: goals::parse_goal(&text(&self.scene_goal)).unwrap_or(old.scene),
            project: goals::parse_goal(&text(&self.project)).unwrap_or(old.project),
            deadline: goals::parse_deadline(&text(&self.deadline)).unwrap_or(old.deadline),
        };
        if goals != old {
            self.goals = goals;
            cx.emit(ProgressEvent::GoalsChanged(goals));
        }
        cx.notify();
    }

    /// Writes the goals neatly in their fields, so `10000` becomes `10,000`.
    fn tidy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fields = [&self.scene_goal, &self.project, &self.deadline];
        for (field, label) in fields.into_iter().zip(labels(&self.goals)) {
            if field.read(cx).value() != label {
                field.update(cx, |field, cx| field.set_value(label, window, cx));
            }
        }
        cx.notify();
    }

    fn stats(&self) -> impl IntoElement {
        let stats = &self.numbers.scene;
        let count = |number: usize| with_commas(number as u32);
        div().pb(px(8.)).children(
            [
                ("Words", count(stats.words)),
                ("Letters and spaces", count(stats.characters)),
                ("Sentences", count(stats.sentences)),
                ("Paragraphs", count(stats.paragraphs)),
                ("Pages", stats.pages_label()),
                ("Reading time", stats.reading_label()),
            ]
            .map(|(label, value)| {
                line()
                    .child(label)
                    .child(div().text_color(rgb(TEXT)).child(value))
            }),
        )
    }

    fn goals(&self, cx: &App) -> impl IntoElement {
        let numbers = &self.numbers;
        let goal = |id, label, words, goal, field: &Entity<InputState>| {
            // Just wide enough for the number, so it sits beside the slash.
            let digits = field.read(cx).value().chars().count().max(4);
            div()
                .pb(px(10.))
                .child(
                    line()
                        .child(div().flex_1().child(label))
                        .child(
                            div()
                                .text_color(rgb(TEXT))
                                .child(format!("{} /", with_commas(words))),
                        )
                        .child(goal_field(id, label, field, digits as f32 * 9. + 16.)),
                )
                .child(bar(goals::progress(words, goal)))
        };
        div()
            .pb(px(8.))
            .child(goal(
                "scene-goal",
                "Scene",
                numbers.scene.words as u32,
                self.goals.scene,
                &self.scene_goal,
            ))
            .child(goal(
                "project-goal",
                "Project",
                numbers.project_words,
                self.goals.project,
                &self.project,
            ))
            .child(
                line()
                    .child(div().flex_1().child("Deadline"))
                    .child(goal_field("deadline", "Deadline", &self.deadline, 116.)),
            )
            .children(self.goals.deadline.map(|deadline| {
                div()
                    .text_right()
                    .text_size(px(14.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(goals::days_left_label(deadline, numbers.today))
            }))
    }
}

/// The text for each field: scene goal, project goal and deadline.
fn labels(goals: &Goals) -> [String; 3] {
    let goal = |goal: Option<u32>| goal.map(with_commas).unwrap_or_default();
    [
        goal(goals.scene),
        goal(goals.project),
        goals
            .deadline
            .map(goals::deadline_label)
            .unwrap_or_default(),
    ]
}

impl Render for Progress {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = self.numbers.scene.words as u32;
        let plural = if words == 1 { "word" } else { "words" };
        let goal = match self.goals.scene {
            Some(goal) => format!("{} / {}", with_commas(words), with_commas(goal)),
            None => "Set a goal".into(),
        };
        div()
            .flex_none()
            .mx(px(16.))
            .pt(px(8.))
            .pb(px(8.))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(
                heading(
                    "stats",
                    "icons/chart-column.svg",
                    "Stats",
                    format!("{} {plural}", with_commas(words)),
                    self.stats_open,
                )
                .on_click(cx.listener(|progress, _, _, cx| {
                    progress.stats_open = !progress.stats_open;
                    cx.notify();
                })),
            )
            .when(self.stats_open, |section| section.child(self.stats()))
            .child(
                heading("goals", "icons/target.svg", "Goals", goal, self.goals_open).on_click(
                    cx.listener(|progress, _, _, cx| {
                        progress.goals_open = !progress.goals_open;
                        cx.notify();
                    }),
                ),
            )
            .when(self.goals_open, |section| section.child(self.goals(cx)))
    }
}

fn heading(
    id: &'static str,
    picture: &'static str,
    label: &'static str,
    value: String,
    open: bool,
) -> impl Clickable {
    let arrow = match open {
        true => "icons/chevron-down.svg",
        false => "icons/chevron-up.svg",
    };
    div()
        .id(id)
        .test_support()
        .mx(px(-8.))
        .px(px(8.))
        .h(px(40.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(HOVER)))
        .child(icon(picture))
        .child(div().flex_1().child(label))
        // The same numbers are inside when it's open.
        .when(!open, |row| {
            row.child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(value),
            )
        })
        .child(icon(arrow).size(px(20.)).text_color(rgb(TEXT_MUTED)))
}

fn line() -> Div {
    div()
        .h(px(28.))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(15.))
        .text_color(rgb(TEXT_SOFT))
}

/// A number or date the writer can change.
fn goal_field(
    id: &'static str,
    label: &'static str,
    field: &Entity<InputState>,
    width: f32,
) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .w(px(width))
        .ml(px(-2.))
        .mr(px(-6.))
        .child(
            Input::new(field)
                .appearance(false)
                .aria_label(format!("{label} goal"))
                .h(px(26.))
                .px(px(6.))
                .text_right()
                .text_size(px(15.)),
        )
}

fn bar(filled: f32) -> impl IntoElement {
    div()
        .mt(px(2.))
        .h(px(6.))
        .rounded(px(3.))
        .bg(rgb(SELECTED))
        .child(
            div()
                .h_full()
                .w(relative(filled))
                .rounded(px(3.))
                .bg(rgb(BAR)),
        )
}
