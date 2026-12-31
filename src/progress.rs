//! Stats and Goals, folded at the bottom of the right panel so they don't
//! distract from the writing.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // the box to type in, and news from it,
    component::input::{Input, InputEvent, InputState},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};
// Borrow a type for dates.
use jiff::civil::Date;

// Borrow these from our own files:
use crate::{
    // the rules for goals,
    goals::{self, Goals},
    // numbers with commas,
    project::with_commas,
    // the counts for a scene,
    stats::Stats,
    // our colours and shared pieces,
    style::*,
};

// What the goals can tell the page.
pub enum ProgressEvent {
    // A goal was changed. Here are the new ones.
    GoalsChanged(Goals),
    /// The writer pressed Enter, so go back to the page.
    Done,
}

// Let the goals send those messages.
impl EventEmitter<ProgressEvent> for Progress {}

/// The numbers to show. The writing page sends new ones as they change.
#[derive(Clone, Copy, PartialEq)]
// The numbers to show.
pub struct Numbers {
    // The counts for the open scene.
    pub scene: Stats,
    // How many words the whole project has.
    pub project_words: u32,
    // Today's date, to count the days left.
    pub today: Date,
}

// The stats and goals at the bottom of the panel.
pub struct Progress {
    // The numbers to show.
    numbers: Numbers,
    // The goals the writer has set.
    goals: Goals,
    // Whether the stats are unfolded.
    stats_open: bool,
    // Whether the goals are unfolded.
    goals_open: bool,
    // The box for the scene's goal.
    scene_goal: Entity<InputState>,
    // The box for the project's goal.
    project: Entity<InputState>,
    // The box for the deadline.
    deadline: Entity<InputState>,
    // Keeps us listening to the three boxes.
    _events: Vec<Subscription>,
}

// What the stats and goals can do.
impl Progress {
    // Makes them for a project.
    pub fn new(
        // The numbers to start with.
        numbers: Numbers,
        // The goals to start with.
        goals: Goals,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the new section.
    ) -> Self {
        // Write each goal as text.
        let [scene_goal, project, deadline] = labels(&goals);
        // A way to make a box:
        let mut field = |text: String, placeholder: &'static str| {
            // make it,
            cx.new(|cx| {
                // to type one line in,
                InputState::new(window, cx)
                    // with grey words while it is empty,
                    .placeholder(placeholder)
                    // and this text to start with.
                    .default_value(text)
            })
        };
        // The box for the scene's goal.
        let scene_goal = field(scene_goal, "goal");
        // The box for the project's goal.
        let project = field(project, "goal");
        // The box for the deadline.
        let deadline = field(deadline, "DD/MM/YYYY");
        // For all three boxes,
        let events = [&scene_goal, &project, &deadline]
            // listen for what is typed,
            .map(|field| cx.subscribe_in(field, window, Self::typed))
            // and keep them together.
            .into();
        // Make a new one with:
        Self {
            // the numbers,
            numbers,
            // the goals,
            goals,
            // the stats folded away,
            stats_open: false,
            // the goals folded away,
            goals_open: false,
            // and the box for the scene,
            scene_goal,
            // the project,
            project,
            // and the deadline.
            deadline,
            // Go on listening for news from it.
            _events: events,
        }
    }

    // Shows new numbers.
    pub fn show(&mut self, numbers: Numbers, cx: &mut Context<Self>) {
        // Only do something if they are different:
        if self.numbers != numbers {
            // Keep them.
            self.numbers = numbers;
            // Ask for this to be drawn again.
            cx.notify();
        }
    }

    /// Another scene is open, with its own goal.
    pub fn show_scene(
        // This object, which we may change.
        &mut self,
        // The new scene's numbers.
        numbers: Numbers,
        // The new scene's goal.
        goal: Option<u32>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // Keep the numbers.
        self.numbers = numbers;
        // Keep the goal.
        self.goals.scene = goal;
        // Write it in its box.
        self.tidy(window, cx);
    }

    // Hears what happens in the boxes.
    fn typed(
        // This object, which we may change.
        &mut self,
        // Which box it was, which we do not need here.
        _: &Entity<InputState>,
        // What happened.
        event: &InputEvent,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // It depends on what happened:
        match event {
            // The text changed, so read the goals again.
            InputEvent::Change => self.read_goals(cx),
            // Enter was pressed:
            InputEvent::PressEnter { .. } => {
                // Tidy the boxes,
                self.tidy(window, cx);
                // and tell the page that the writer is done.
                cx.emit(ProgressEvent::Done);
            }
            // The writer clicked somewhere else, so tidy the boxes.
            InputEvent::Blur => self.tidy(window, cx),
            // Ignore anything else.
            _ => {}
        }
    }

    /// Takes whatever makes sense so far. Anything else leaves the goal alone.
    fn read_goals(&mut self, cx: &mut Context<Self>) {
        // A way to read the text in a box.
        let text = |field: &Entity<InputState>| field.read(cx).value();
        // Remember the goals we had.
        let old = self.goals;
        // Read all three. If one makes no sense yet, keep the old one:
        let goals = Goals {
            // the scene's goal,
            scene: goals::parse_goal(&text(&self.scene_goal)).unwrap_or(old.scene),
            // the project's goal,
            project: goals::parse_goal(&text(&self.project)).unwrap_or(old.project),
            // and the deadline.
            deadline: goals::parse_deadline(&text(&self.deadline)).unwrap_or(old.deadline),
        };
        // If anything is different:
        if goals != old {
            // Keep the new goals,
            self.goals = goals;
            // and tell the page.
            cx.emit(ProgressEvent::GoalsChanged(goals));
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// Writes the goals neatly in their fields, so `10000` becomes `10,000`.
    fn tidy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Take the three boxes.
        let fields = [&self.scene_goal, &self.project, &self.deadline];
        // For each one, with the text it should have:
        for (field, label) in fields.into_iter().zip(labels(&self.goals)) {
            // If it has something else,
            if field.read(cx).value() != label {
                // correct it.
                field.update(cx, |field, cx| field.set_value(label, window, cx));
            }
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Draws the stats.
    fn stats(&self) -> impl IntoElement {
        // Take the counts for the scene.
        let stats = &self.numbers.scene;
        // A way to write a number with commas.
        let count = |number: usize| with_commas(number as u32);
        // Put a line in the box for each of these:
        div().pb(px(8.)).children(
            [
                // words,
                ("Words", count(stats.words)),
                // letters and spaces,
                ("Letters and spaces", count(stats.characters)),
                // sentences,
                ("Sentences", count(stats.sentences)),
                // paragraphs,
                ("Paragraphs", count(stats.paragraphs)),
                // pages,
                ("Pages", stats.pages_label()),
                // and reading time.
                ("Reading time", stats.reading_label()),
            ]
            // For each one:
            .map(|(label, value)| {
                // Start a line,
                line()
                    // with its name on the left,
                    .child(label)
                    // and its number in the main colour on the right.
                    .child(div().text_color(color(TEXT)).child(value))
            }),
        )
    }

    // Draws the goals.
    fn goals(&self, cx: &App) -> impl IntoElement {
        // Take the numbers.
        let numbers = &self.numbers;
        // A way to draw one goal:
        let goal = |id, label, words, goal, field: &Entity<InputState>| {
            // Just wide enough for the number, so it sits beside the slash.
            let digits = field.read(cx).value().chars().count().max(4);
            // Start a box.
            div()
                // Leave 10 points inside it, at the bottom.
                .pb(px(10.))
                // Put this inside it:
                .child(
                    // Start a line,
                    line()
                        // with its name on the left,
                        .child(div().flex_1().child(label))
                        // Put this inside it:
                        .child(
                            // Start a box.
                            div()
                                // Make the text or picture the main text colour.
                                .text_color(color(TEXT))
                                // then the words so far and a slash,
                                .child(format!("{} /", with_commas(words))),
                        )
                        // then the box, wide enough for its number.
                        .child(goal_field(id, label, field, digits as f32 * 9. + 16.)),
                )
                // Under it, draw the bar.
                .child(bar(goals::progress(words, goal)))
        };
        // Start a box.
        div()
            // Leave 8 points inside it, at the bottom.
            .pb(px(8.))
            // The first goal:
            .child(goal(
                // its name for the tests,
                "scene-goal",
                // its name on the page,
                "Scene",
                // the words in the scene,
                numbers.scene.words as u32,
                // the goal,
                self.goals.scene,
                // and its box.
                &self.scene_goal,
            ))
            // The second goal:
            .child(goal(
                // its name for the tests,
                "project-goal",
                // its name on the page,
                "Project",
                // the words in the project,
                numbers.project_words,
                // the goal,
                self.goals.project,
                // and its box.
                &self.project,
            ))
            // Put this inside it:
            .child(
                // The last line:
                line()
                    // “Deadline” on the left,
                    .child(div().flex_1().child("Deadline"))
                    // and its box on the right.
                    .child(goal_field("deadline", "Deadline", &self.deadline, 116.)),
            )
            // If there is a deadline:
            .children(self.goals.deadline.map(|deadline| {
                // Start a box.
                div()
                    // Push the text to the right.
                    .text_right()
                    // Make the text 14 points in size.
                    .text_size(px(14.))
                    // Make the text or picture the quiet colour.
                    .text_color(color(TEXT_MUTED))
                    // Write how many days are left.
                    .child(goals::days_left_label(deadline, numbers.today))
            }))
    }
}

/// The text for each field: scene goal, project goal and deadline.
fn labels(goals: &Goals) -> [String; 3] {
    // A way to write a goal, or nothing if there isn't one.
    let goal = |goal: Option<u32>| goal.map(with_commas).unwrap_or_default();
    [
        // The scene's goal,
        goal(goals.scene),
        // the project's goal,
        goal(goals.project),
        // and then, from the goals,
        goals
            // the deadline,
            .deadline
            // written as a date,
            .map(goals::deadline_label)
            // or nothing if there isn't one.
            .unwrap_or_default(),
    ]
}

// How the stats and goals look.
impl Render for Progress {
    // Draws this part of the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Take the words in the scene.
        let words = self.numbers.scene.words as u32;
        // Choose “word” or “words”.
        let plural = if words == 1 { "word" } else { "words" };
        // Choose what to write beside “Goals”:
        let goal = match self.goals.scene {
            // with a goal, the words so far and the goal,
            Some(goal) => format!("{} / {}", with_commas(words), with_commas(goal)),
            // and without one, an invitation.
            None => "Set a goal".into(),
        };
        // Start a box.
        div()
            // Never squash or stretch it.
            .flex_none()
            // Leave 16 points of space on the left and right.
            .mx(px(16.))
            // Leave 8 points inside it, at the top.
            .pt(px(8.))
            // Leave 8 points inside it, at the bottom.
            .pb(px(8.))
            // Draw a thin line above it.
            .border_t_1()
            // Make that line the line colour.
            .border_color(color(LINE))
            // Put this inside it:
            .child(
                // The heading for the stats:
                heading(
                    // its name for the tests,
                    "stats",
                    // its picture,
                    "icons/chart-column.svg",
                    // its words,
                    "Stats",
                    // how many words the scene has,
                    format!("{} {plural}", with_commas(words)),
                    // and whether it is unfolded.
                    self.stats_open,
                )
                // When it is clicked:
                .on_click(cx.listener(|progress, _, _, cx| {
                    // Fold or unfold it.
                    progress.stats_open = !progress.stats_open;
                    // Ask for this to be drawn again.
                    cx.notify();
                })),
            )
            // If it is unfolded, show the stats.
            .when(self.stats_open, |section| section.child(self.stats()))
            // Put this inside it:
            .child(
                // The heading for the goals.
                heading("goals", "icons/target.svg", "Goals", goal, self.goals_open).on_click(
                    // When it is clicked:
                    cx.listener(|progress, _, _, cx| {
                        // Fold or unfold it.
                        progress.goals_open = !progress.goals_open;
                        // Ask for this to be drawn again.
                        cx.notify();
                    }),
                ),
            )
            // If it is unfolded, show the goals.
            .when(self.goals_open, |section| section.child(self.goals(cx)))
    }
}

// Makes a heading that folds and unfolds.
fn heading(
    // Its name for the tests.
    id: &'static str,
    // Its picture.
    picture: &'static str,
    // Its words.
    label: &'static str,
    // What to write on the right.
    value: String,
    // Whether it is unfolded.
    open: bool,
    // It gives back something that can be clicked.
) -> impl Clickable {
    // Choose which way the arrow points:
    let arrow = match open {
        // down while it is unfolded,
        true => "icons/chevron-down.svg",
        // and up while it is folded.
        false => "icons/chevron-up.svg",
    };
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Let it stick out by 8 points on the left and right.
        .mx(px(-8.))
        // Leave 8 points inside it, on the left and right.
        .px(px(8.))
        // Make it 40 points tall.
        .h(px(40.))
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Leave 10 points between them.
        .gap(px(10.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the pointed-at colour while the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
        // Put the picture first,
        .child(icon(picture))
        // then the words.
        .child(div().flex_1().child(label))
        // The same numbers are inside when it's open.
        .when(!open, |row| {
            // While it is folded:
            row.child(
                // Start a box.
                div()
                    // Make the text 14 points in size.
                    .text_size(px(14.))
                    // Make the text or picture the quiet colour.
                    .text_color(color(TEXT_MUTED))
                    // Write the short answer.
                    .child(value),
            )
        })
        // Put the arrow last, in grey.
        .child(icon(arrow).size(px(20.)).text_color(color(TEXT_MUTED)))
}

// Makes one line of a list.
fn line() -> Div {
    // Start a box.
    div()
        // Make it 28 points tall.
        .h(px(28.))
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Push them to opposite ends.
        .justify_between()
        // Make the text 15 points in size.
        .text_size(px(15.))
        // Make the text or picture the softer text colour.
        .text_color(color(TEXT_SOFT))
}

/// A number or date the writer can change.
fn goal_field(
    // Its name for the tests.
    id: &'static str,
    // What it is for.
    label: &'static str,
    // The box itself.
    field: &Entity<InputState>,
    // How wide it should be.
    width: f32,
    // It gives back something to draw.
) -> impl IntoElement {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Make it as wide as we were told.
        .w(px(width))
        // Let it stick out by 2 points to its left.
        .ml(px(-2.))
        // Let it stick out by 6 points to its right.
        .mr(px(-6.))
        // Put this inside it:
        .child(
            // Put the text in it.
            Input::new(field)
                // Leave out the toolkit's own box around it.
                .appearance(false)
                // Tell screen readers which goal it is.
                .aria_label(format!("{label} goal"))
                // Make it 26 points tall.
                .h(px(26.))
                // Leave 6 points inside it, on the left and right.
                .px(px(6.))
                // Push the text to the right.
                .text_right()
                // Make the text 15 points in size.
                .text_size(px(15.)),
        )
}

// Draws a bar, filled this much, from 0 to 1.
fn bar(filled: f32) -> impl IntoElement {
    // Start a box.
    div()
        // Leave 2 points of space above it.
        .mt(px(2.))
        // Make it 6 points tall.
        .h(px(6.))
        // Round its corners by 3 points.
        .rounded(px(3.))
        // Fill it with the chosen colour.
        .bg(color(SELECTED))
        // Put this inside it:
        .child(
            // Start a box.
            div()
                // Make it as tall as it can be.
                .h_full()
                // Make the bright part as wide as the goal is full.
                .w(relative(filled))
                // Round its corners by 3 points.
                .rounded(px(3.))
                // Fill it with the goal bar colour.
                .bg(color(BAR)),
        )
}
