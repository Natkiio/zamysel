//! The home page: carry on with the current project, pick another, or start one.

// Borrow Rust's way of keeping a place on the disk.
use std::path::{Path, PathBuf};

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // the box to type in, and news from it,
    component::input::{Input, InputEvent, InputState},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow projects, the library, and our colours and shared pieces.
use crate::{app::OpenFolder, project::Project, store::Library, style::*};

// How wide the middle of the page is.
const COLUMN_WIDTH: f32 = 640.;

/// Asks the app to open a project's writing page.
pub struct OpenRequested(pub PathBuf);

// Let the home page send that message.
impl EventEmitter<OpenRequested> for HomePage {}

// The home page.
pub struct HomePage {
    // Where the projects are.
    library: Library,
    /// Newest first. The first one is shown on the main card.
    projects: Vec<Project>,
    /// The New project window, while it's open.
    naming: Option<Naming>,
    // A message to show, if there is one.
    pub(crate) notice: Option<String>,
    // Keeps us listening for the writer coming back to the window.
    _events: Subscription,
}

// A new project being named.
struct Naming {
    // The box its name is typed in.
    name: Entity<InputState>,
    // What is wrong with the name, if anything.
    problem: Option<String>,
    // Keeps us listening for news from it.
    _events: Subscription,
}

// What the home page can do.
impl HomePage {
    // Makes the home page.
    pub fn new(
        // Where the projects are.
        library: Library,
        // A message to show, if there is one.
        notice: Option<String>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the new page.
    ) -> Self {
        // When the writer comes back from another app, a drive may have been
        // plugged in, so look for the projects again.
        let events = cx.observe_window_activation(window, |page, _, cx| page.refresh(cx));
        // Make a new one with:
        Self {
            // the projects, newest first,
            projects: library.recent(),
            // the library,
            library,
            // no project being named yet,
            naming: None,
            // the message, if there is one,
            notice,
            // and a way to know when the writer comes back.
            _events: events,
        }
    }

    // Looks for the projects again.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        // Read the list.
        self.projects = self.library.recent();
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Takes a project that can't be found off the list.
    fn forget(&mut self, folder: &Path, cx: &mut Context<Self>) {
        // Take it off, and show what went wrong if that failed.
        self.notice = self.library.forget(folder).err();
        // Show the new list.
        self.refresh(cx);
    }

    /// Puts the cursor back in the name being typed. False if there isn't one.
    pub fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // If a project is being named:
        if let Some(naming) = &self.naming {
            // Put the cursor in its box.
            naming.name.update(cx, |name, cx| name.focus(window, cx));
        }
        // Say whether there was one.
        self.naming.is_some()
    }

    // Asks for the name of a new project.
    pub fn start_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If we are already asking,
        if self.naming.is_some() {
            // Stop here.
            return;
        }
        // Make an empty box to type in.
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("What is it called?"));
        // Put the cursor in it.
        name.update(cx, |name, cx| name.focus(window, cx));
        // Listen for what happens in the box:
        let events = cx.subscribe(&name, |page, _, event, cx| match event {
            // Enter makes the project,
            InputEvent::PressEnter { .. } => page.create(cx),
            // and when the text changes:
            InputEvent::Change => {
                // If we are still naming a project,
                if let Some(naming) = &mut page.naming {
                    // clear the old problem, as it may be fixed.
                    naming.problem = None;
                }
                // Ask for this to be drawn again.
                cx.notify();
            }
            // Ignore anything else.
            _ => {}
        });
        // Remember that we are naming a project, with:
        self.naming = Some(Naming {
            // the box,
            name,
            // and no problem yet.
            problem: None,
            // Go on listening for news from it.
            _events: events,
        });
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Closes the box without making a project.
    fn stop_naming(&mut self, cx: &mut Context<Self>) {
        // Forget the name.
        self.naming = None;
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Makes the project that was named.
    fn create(&mut self, cx: &mut Context<Self>) {
        // If nothing is being named,
        let Some(naming) = &mut self.naming else {
            // Stop here.
            return;
        };
        // Try to make a folder with that name.
        match self.library.create(&naming.name.read(cx).value()) {
            // If it worked:
            Ok(folder) => {
                // Close the box.
                self.naming = None;
                // Ask the app to open the new project.
                cx.emit(OpenRequested(folder));
            }
            // If it failed, say why under the box.
            Err(problem) => naming.problem = Some(problem),
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Makes a click open a project.
    fn open_on_click(
        // The project's folder.
        folder: PathBuf,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back what to do on a click:
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        // ask the app to open that folder.
        cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(OpenRequested(folder.clone())))
    }

    // Draws the big card for the project opened last.
    fn current_project(project: &Project, cx: &mut Context<Self>) -> impl IntoElement {
        // Work out where the writer stopped.
        let place = match project.chapter.as_str() {
            // With no chapter, just name the scene.
            "" => project.scene.clone(),
            // Otherwise name the chapter and the scene.
            chapter => format!("{chapter}  ·  {}", project.scene),
        };
        // Work out which line to show.
        let last_line = match project.last_line.as_str() {
            // If there isn't one, say something kind.
            "" => "A blank page, ready when you are.",
            // Otherwise show the last one written.
            line => line,
        };
        // Start a box.
        div()
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Leave 28 points inside it, on the left and right.
            .px(px(27.))
            // Leave 22 points inside it, above and below.
            .py(px(22.))
            // Leave 32 points of space below it.
            .mb(px(32.))
            // Round its corners by 10 points.
            .rounded(px(10.))
            // Fill it with its own colour,
            .bg(color(PROJECT))
            // with a thin line around it
            .border_1()
            // that can only be seen on paper.
            .border_color(color(PROJECT_LINE))
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Cut text that is too long, with dots.
                    .truncate()
                    // Make the text 26 points in size.
                    .text_size(px(26.))
                    // Make the text bold.
                    .font_weight(FontWeight::BOLD)
                    // Write the project's title in it.
                    .child(project.title.clone()),
            )
            // Under it, write where the writer stopped, in grey.
            .child(div().truncate().text_color(color(TEXT_MUTED)).child(place))
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Leave 20 points of space above it.
                    .mt(px(20.))
                    // Leave 30 points of space below it.
                    .mb(px(30.))
                    // Show two lines of it at most.
                    .line_clamp(2)
                    // Make the text 19 points in size.
                    .text_size(px(19.))
                    // Make the text or picture the softer text colour.
                    .text_color(color(TEXT_SOFT))
                    // Write the last line in it.
                    .child(last_line.to_string()),
            )
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Lay its contents out in a line.
                    .flex()
                    // Line them up along the middle.
                    .items_center()
                    // Push them to opposite ends.
                    .justify_between()
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Make the text 14 points in size.
                            .text_size(px(14.))
                            // Make the text or picture the quiet colour.
                            .text_color(color(TEXT_MUTED))
                            // Write how many words the project has.
                            .child(project.words_label()),
                    )
                    // Put this inside it:
                    .child(
                        // A bright button to carry on.
                        main_button("carry-on", "Carry on writing")
                            // Clicking it opens the project.
                            .on_click(Self::open_on_click(project.folder.clone(), cx)),
                    ),
            )
    }

    // Draws the list of the other projects.
    fn other_projects(projects: &[Project], cx: &mut Context<Self>) -> impl IntoElement {
        // Start a box.
        div()
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Leave 12 points inside it, at the bottom.
            .pb(px(12.))
            // Leave 12 points of space below it.
            .mb(px(12.))
            // Draw a thin line under it.
            .border_b_1()
            // Make that line the line colour.
            .border_color(color(LINE))
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Leave 6 points of space below it.
                    .mb(px(6.))
                    // Make the text 14 points in size.
                    .text_size(px(14.))
                    // Make the text or picture the quiet colour.
                    .text_color(color(TEXT_MUTED))
                    // Write “Other projects” in it.
                    .child("Other projects"),
            )
            // For each project, numbered:
            .children(projects.iter().enumerate().map(|(i, project)| {
                // Keep where it is, for the ×.
                let folder = project.folder.clone();
                // Fade it if it can't be found.
                let strength = if project.missing { 0.45 } else { 1. };
                // Choose what to write on the right:
                let when = match project.missing {
                    // that it is gone,
                    true => "Can’t be found".into(),
                    // or when it was last opened.
                    false => project.opened_label(),
                };
                // Make a row.
                row(("project", i))
                    // Clicking it opens the project.
                    .on_click(Self::open_on_click(project.folder.clone(), cx))
                    // Put this inside it:
                    .child(
                        // A grey book picture first,
                        icon("icons/book.svg")
                            // in the quiet colour,
                            .text_color(color(TEXT_MUTED))
                            // faded if it can't be found.
                            .opacity(strength),
                    )
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Let it shrink in width if it has to.
                            .min_w_0()
                            // Cut text that is too long, with dots.
                            .truncate()
                            // Fade it if it can't be found.
                            .opacity(strength)
                            // Write the title in it.
                            .child(project.title.clone()),
                    )
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Let it take up the free space.
                            .flex_1()
                            // Let it shrink in width if it has to.
                            .min_w_0()
                            // Leave 4 points inside it, on the left.
                            .pl(px(4.))
                            // Cut text that is too long, with dots.
                            .truncate()
                            // Make the text 14 points in size.
                            .text_size(px(14.))
                            // Make the text or picture the quiet colour.
                            .text_color(color(TEXT_MUTED))
                            // Fade it if it can't be found.
                            .opacity(strength)
                            // Write where the project is kept, if it isn't in the usual place.
                            .child(project.place.clone()),
                    )
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Never squash or stretch it.
                            .flex_none()
                            // Make the text 14 points in size.
                            .text_size(px(14.))
                            // Make the text or picture the quiet colour.
                            .text_color(color(TEXT_MUTED))
                            // Write when it was last opened, or that it is gone.
                            .child(when),
                    )
                    // If it can't be found:
                    .when(project.missing, |row| {
                        // Add a small ×:
                        row.child(
                            // Start a box.
                            div()
                                // Name it after its project.
                                .id(("forget", i))
                                // Let our tests find it.
                                .test_support()
                                // Leave 3 points inside it, on every side.
                                .p(px(3.))
                                // Round its corners by 5 points.
                                .rounded(px(5.))
                                // Fill it with the chosen colour while the mouse is over it.
                                .hover(|style| style.bg(color(SELECTED)))
                                // Tell screen readers it is “Take off the list”.
                                .aria_label("Take off the list")
                                // Draw the × itself.
                                .child(icon("icons/x.svg").size(px(14.)))
                                // When it is clicked:
                                .on_click(cx.listener(move |page, _, _, cx| {
                                    // Don't open the project too.
                                    cx.stop_propagation();
                                    // Take it off the list.
                                    page.forget(&folder, cx)
                                })),
                        )
                    })
            }))
    }

    // Draws the window that asks for a name.
    fn naming_window(naming: &Naming, cx: &mut Context<Self>) -> impl IntoElement {
        // Read what has been typed so far.
        let typed = naming.name.read(cx).value().trim().to_string();
        // Choose the line under the box:
        let hint = match (&naming.problem, typed.as_str()) {
            // the problem, if there is one,
            (Some(problem), _) => problem.clone(),
            // where projects go, if nothing is typed,
            (None, "") => "Saved in your Zamysel folder".into(),
            // or where this one will go.
            (None, name) => format!("Saved in Zamysel / {name}"),
        };
        // Choose the colour of that line:
        let hint_colour = match naming.problem {
            // yellow for a problem,
            Some(_) => WARNING,
            // and grey for anything else.
            None => TEXT_MUTED,
        };
        // Draw it in the middle of the page, with its heading.
        dialog(
            // The box, with:
            dialog_box("New project")
                // When a key is pressed:
                .on_key_down(cx.listener(|page, event: &KeyDownEvent, _, cx| {
                    // If it is Escape,
                    if event.keystroke.key == "escape" {
                        // close the window.
                        page.stop_naming(cx);
                    }
                }))
                // Put this inside it:
                .child(
                    // Start a box.
                    div()
                        // Make it 44 points tall.
                        .h(px(44.))
                        // Leave 4 points inside it, on the left and right.
                        .px(px(4.))
                        // Lay its contents out in a line.
                        .flex()
                        // Line them up along the middle.
                        .items_center()
                        // Round its corners by 8 points.
                        .rounded(px(8.))
                        // Fill it with the page colour.
                        .bg(color(BACKGROUND))
                        // Put this inside it:
                        .child(
                            // Draw the box for the name.
                            Input::new(&naming.name)
                                // Leave out the toolkit's own box around it.
                                .appearance(false)
                                // Tell screen readers it is “Project name”.
                                .aria_label("Project name")
                                // Make the text 18 points in size.
                                .text_size(px(18.)),
                        ),
                )
                // Put this inside it:
                .child(
                    // Start a box.
                    div()
                        // Leave 10 points of space above it.
                        .mt(px(10.))
                        // Leave 20 points of space below it.
                        .mb(px(20.))
                        // Cut text that is too long, with dots.
                        .truncate()
                        // Make the text 14 points in size.
                        .text_size(px(14.))
                        // Give the line under it the colour we chose.
                        .text_color(color(hint_colour))
                        // Write that line.
                        .child(hint),
                )
                // Put this inside it:
                .child(
                    // The row of buttons, with:
                    dialog_buttons()
                        // Cancel, which closes the window,
                        .child(
                            // when it is clicked,
                            cancel_button()
                                // without making anything,
                                .on_click(cx.listener(|page, _, _, cx| page.stop_naming(cx))),
                        )
                        // and a bright button,
                        .child(
                            // which says “Create”,
                            main_button("create", "Create")
                                // and makes the project.
                                .on_click(cx.listener(|page, _, _, cx| page.create(cx))),
                        ),
                ),
        )
    }
}

// How the home page looks.
impl Render for HomePage {
    // Draws this part of the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Take the first project apart from the others.
        let (current, others) = match self.projects.split_first() {
            // If it can be opened, it gets the big card.
            Some((current, others)) if !current.missing => (Some(current), others),
            // If not, none of them can, so they all go in the list.
            _ => (None, &self.projects[..]),
        };

        // Start a box.
        div()
            // Let things inside be placed from its corners.
            .relative()
            // Fill all the space there is.
            .size_full()
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Line them up along the middle.
            .items_center()
            // Keep them in the centre.
            .justify_center()
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Make it as wide as the middle of the page.
                    .w(px(COLUMN_WIDTH))
                    // Lay its contents out in a line.
                    .flex()
                    // Stack them from top to bottom.
                    .flex_col()
                    // Put the logo at the top.
                    .child(logo())
                    // Then the project opened last, if there is one.
                    .children(current.map(|project| Self::current_project(project, cx)))
                    // If there are other projects,
                    .when(!others.is_empty(), |page| {
                        // list them under it.
                        page.child(Self::other_projects(others, cx))
                    })
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Lay its contents out in a line.
                            .flex()
                            // Push them to opposite ends.
                            .justify_between()
                            // Put this inside it:
                            .child(
                                // The button for a new project.
                                action("new-project", "icons/plus.svg", "New project").on_click(
                                    // When it is clicked,
                                    cx.listener(|page, _, window, cx| {
                                        // ask for a name.
                                        page.start_naming(window, cx)
                                    }),
                                ),
                            )
                            // The next button:
                            .child(
                                // Its name, its picture and its words.
                                action("open-folder", "icons/folder-open.svg", "Open folder")
                                    // When it is clicked, do the same as Cmd-O.
                                    .on_click(|_, window, cx| {
                                        // Ask the app to let the writer choose a folder.
                                        window.dispatch_action(Box::new(OpenFolder), cx)
                                    }),
                            )
                            // Then the button for all the projects.
                            .child(action("all-projects", "icons/library.svg", "All projects")),
                    ),
            )
            // In the bottom left corner, put a button:
            .child(div().absolute().left(px(20.)).bottom(px(20.)).child(action(
                // its name,
                "settings",
                // its picture,
                "icons/settings.svg",
                // and its words.
                "Settings",
            )))
            // Put all of these inside it:
            .children(
                // If there is a message,
                self.notice
                    // make a copy of it,
                    .clone()
                    // and show it near the top.
                    .map(|message| div().absolute().top(px(44.)).child(notice(message))),
            )
            // Put all of these inside it:
            .children(
                // If a project is being named,
                self.naming
                    // look at its name,
                    .as_ref()
                    // and draw the window on top.
                    .map(|naming| Self::naming_window(naming, cx)),
            )
    }
}

// Draws the word “zamysel”.
fn logo() -> impl IntoElement {
    // GPUI has no letter spacing, so the gaps are drawn between letters.
    div()
        // Lay its contents out in a line.
        .flex()
        // Keep them in the centre.
        .justify_center()
        // Leave 8 points between them.
        .gap(px(8.))
        // Leave 52 points of space below it.
        .mb(px(52.))
        // Make the text 32 points in size.
        .text_size(px(32.))
        // Put in each letter by itself, so they can be spread out.
        .children("zamysel".chars().map(|letter| letter.to_string()))
}

// Makes a button with a picture and some words.
fn action(id: &'static str, icon_path: &'static str, label: &'static str) -> impl Clickable {
    // Put the picture and the words in a row.
    row(id).child(icon(icon_path)).child(label)
}

/// A clickable line. It hangs 8px outside the column so that the text lines up
/// with the card while the hover highlight has room around it.
fn row(id: impl Into<ElementId>) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Leave 12 points between them.
        .gap(px(12.))
        // Make it 40 points tall.
        .h(px(40.))
        // Let it stick out by 8 points on the left and right.
        .mx(px(-8.))
        // Leave 8 points inside it, on the left and right.
        .px(px(8.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the pointed-at colour while the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
}
