//! The home page: carry on with the current project, pick another, or start one.

use std::path::PathBuf;

use gpui_kit::{
    component::input::{Input, InputEvent, InputState},
    prelude::*,
    *,
};

use crate::{project::Project, store::Library, style::*};

const COLUMN_WIDTH: f32 = 640.;

/// Asks the app to open a project's writing page.
pub struct OpenRequested(pub PathBuf);

impl EventEmitter<OpenRequested> for HomePage {}

pub struct HomePage {
    library: Library,
    /// Newest first. The first one is shown on the main card.
    projects: Vec<Project>,
    /// The New project window, while it's open.
    naming: Option<Naming>,
    notice: Option<String>,
}

struct Naming {
    name: Entity<InputState>,
    problem: Option<String>,
    _events: Subscription,
}

impl HomePage {
    pub fn new(library: Library, notice: Option<String>) -> Self {
        Self {
            projects: library.recent(),
            library,
            naming: None,
            notice,
        }
    }

    pub fn start_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.naming.is_some() {
            return;
        }
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("What is it called?"));
        name.update(cx, |name, cx| name.focus(window, cx));
        let events = cx.subscribe(&name, |page, _, event, cx| match event {
            InputEvent::PressEnter { .. } => page.create(cx),
            InputEvent::Change => {
                if let Some(naming) = &mut page.naming {
                    naming.problem = None;
                }
                cx.notify();
            }
            _ => {}
        });
        self.naming = Some(Naming {
            name,
            problem: None,
            _events: events,
        });
        cx.notify();
    }

    fn stop_naming(&mut self, cx: &mut Context<Self>) {
        self.naming = None;
        cx.notify();
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        match self.library.create(&naming.name.read(cx).value()) {
            Ok(folder) => {
                self.naming = None;
                cx.emit(OpenRequested(folder));
            }
            Err(problem) => naming.problem = Some(problem),
        }
        cx.notify();
    }

    fn open_on_click(
        folder: PathBuf,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(OpenRequested(folder.clone())))
    }

    fn current_project(project: &Project, cx: &mut Context<Self>) -> impl IntoElement {
        let place = match project.chapter.as_str() {
            "" => project.scene.clone(),
            chapter => format!("{chapter}  ·  {}", project.scene),
        };
        let last_line = match project.last_line.as_str() {
            "" => "A blank page, ready when you are.",
            line => line,
        };
        div()
            .flex()
            .flex_col()
            .px(px(28.))
            .py(px(22.))
            .mb(px(32.))
            .rounded(px(10.))
            .bg(rgb(CARD))
            .child(
                div()
                    .truncate()
                    .text_size(px(26.))
                    .font_weight(FontWeight::BOLD)
                    .child(project.title.clone()),
            )
            .child(div().truncate().text_color(rgb(TEXT_MUTED)).child(place))
            .child(
                div()
                    .mt(px(20.))
                    .mb(px(30.))
                    .line_clamp(2)
                    .text_size(px(19.))
                    .text_color(rgb(TEXT_SOFT))
                    .child(last_line.to_string()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(rgb(TEXT_MUTED))
                            .child(project.words_label()),
                    )
                    .child(
                        main_button("carry-on", "Carry on writing")
                            .on_click(Self::open_on_click(project.folder.clone(), cx)),
                    ),
            )
    }

    fn other_projects(projects: &[Project], cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .pb(px(12.))
            .mb(px(12.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .mb(px(6.))
                    .text_size(px(14.))
                    .text_color(rgb(TEXT_MUTED))
                    .child("Other projects"),
            )
            .children(projects.iter().enumerate().map(|(i, project)| {
                row(("project", i))
                    .on_click(Self::open_on_click(project.folder.clone(), cx))
                    .child(icon("icons/book.svg").text_color(rgb(TEXT_MUTED)))
                    .child(div().flex_1().truncate().child(project.title.clone()))
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(rgb(TEXT_MUTED))
                            .child(project.opened_label()),
                    )
            }))
    }

    fn naming_window(naming: &Naming, cx: &mut Context<Self>) -> impl IntoElement {
        let typed = naming.name.read(cx).value().trim().to_string();
        let hint = match (&naming.problem, typed.as_str()) {
            (Some(problem), _) => problem.clone(),
            (None, "") => "Saved in your Zamysel folder".into(),
            (None, name) => format!("Saved in Zamysel / {name}"),
        };
        let hint_colour = match naming.problem {
            Some(_) => WARNING,
            None => TEXT_MUTED,
        };
        div()
            .id("dim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x1c1d1e99))
            // Stops the page underneath from reacting.
            .occlude()
            .child(
                div()
                    .w(px(460.))
                    .p(px(28.))
                    .flex()
                    .flex_col()
                    .rounded(px(12.))
                    .bg(rgb(CARD))
                    .border_1()
                    .border_color(rgb(LINE))
                    .on_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.key == "escape" {
                            page.stop_naming(cx);
                        }
                    }))
                    .child(
                        div()
                            .mb(px(14.))
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("New project"),
                    )
                    .child(
                        div()
                            .h(px(44.))
                            .px(px(4.))
                            .flex()
                            .items_center()
                            .rounded(px(8.))
                            .bg(rgb(BACKGROUND))
                            .child(
                                Input::new(&naming.name)
                                    .appearance(false)
                                    .aria_label("Project name")
                                    .text_size(px(18.)),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(10.))
                            .mb(px(20.))
                            .truncate()
                            .text_size(px(14.))
                            .text_color(rgb(hint_colour))
                            .child(hint),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("cancel")
                                    .test_support()
                                    .px(px(20.))
                                    .py(px(8.))
                                    .rounded(px(8.))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(HOVER)))
                                    .child("Cancel")
                                    .on_click(cx.listener(|page, _, _, cx| page.stop_naming(cx))),
                            )
                            .child(
                                main_button("create", "Create")
                                    .on_click(cx.listener(|page, _, _, cx| page.create(cx))),
                            ),
                    ),
            )
    }
}

impl Render for HomePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (current, others) = match self.projects.split_first() {
            Some((current, others)) => (Some(current), others),
            None => (None, &[][..]),
        };

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(COLUMN_WIDTH))
                    .flex()
                    .flex_col()
                    .child(logo())
                    .children(current.map(|project| Self::current_project(project, cx)))
                    .when(!others.is_empty(), |page| {
                        page.child(Self::other_projects(others, cx))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(
                                action("new-project", "icons/plus.svg", "New project").on_click(
                                    cx.listener(|page, _, window, cx| {
                                        page.start_naming(window, cx)
                                    }),
                                ),
                            )
                            .child(action(
                                "open-folder",
                                "icons/folder-open.svg",
                                "Open folder",
                            ))
                            .child(action("all-projects", "icons/library.svg", "All projects")),
                    ),
            )
            .child(div().absolute().left(px(20.)).bottom(px(20.)).child(action(
                "settings",
                "icons/settings.svg",
                "Settings",
            )))
            .children(
                self.notice
                    .clone()
                    .map(|message| div().absolute().top(px(44.)).child(notice(message))),
            )
            .children(
                self.naming
                    .as_ref()
                    .map(|naming| Self::naming_window(naming, cx)),
            )
    }
}

fn logo() -> impl IntoElement {
    // GPUI has no letter spacing, so the gaps are drawn between letters.
    div()
        .flex()
        .justify_center()
        .gap(px(8.))
        .mb(px(52.))
        .text_size(px(32.))
        .children("zamysel".chars().map(|letter| letter.to_string()))
}

fn action(id: &'static str, icon_path: &'static str, label: &'static str) -> impl Clickable {
    row(id).child(icon(icon_path)).child(label)
}

/// A clickable line. It hangs 8px outside the column so that the text lines up
/// with the card while the hover highlight has room around it.
fn row(id: impl Into<ElementId>) -> impl Clickable {
    div()
        .id(id)
        .test_support()
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(40.))
        .mx(px(-8.))
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(HOVER)))
}
