//! Decides which page is showing.

// Borrow Rust's ways of naming and keeping a place on the disk.
use std::path::{Path, PathBuf};

// Borrow the toolkit that draws the app.
use gpui_kit::{
    // what the Edit menu asks for, which every text box understands,
    component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow these from our own files:
use crate::{
    // the box for the story, and what its keys do,
    editor::{self, Bold, FormatMenu, Heading1, Heading2, Heading3, Italic, NormalText},
    // the home page and its “open this project” message,
    home::{HomePage, OpenRequested},
    // the folder picker,
    picker::choose_folder,
    // the library, which finds the projects,
    store::{Library, Result},
    // our colours and shared pieces,
    style::*,
    // the writing page and its “go home” message.
    writing::{HomeRequested, WritingPage},
};

// Things the writer can ask for from a menu or the keyboard.
gpui_kit::actions!(
    // They all belong to “zamysel”.
    zamysel,
    // These are their names.
    [
        // Close the app,
        Quit,
        // make something new,
        New,
        // open a project from any folder,
        OpenFolder,
        // go to the home page,
        GoHome,
        // switch typewriter mode,
        TypewriterMode,
        // show or hide the Markdown symbols,
        ShowMarkdown,
        // use the colours of paper,
        LightMode,
        // use the dark ones,
        DarkMode,
        // find words in the scene,
        Find,
        // go to the next place with them,
        FindNext,
        // or go back to the one before.
        FindPrevious
    ]
);

// Says which keys do what.
pub fn bind_keys(cx: &mut App) {
    // Give the toolkit our list of keys:
    cx.bind_keys([
        // Cmd-Q quits.
        KeyBinding::new("cmd-q", Quit, None),
        // Cmd-N makes something new.
        KeyBinding::new("cmd-n", New, None),
        // Cmd-O opens a project from any folder.
        KeyBinding::new("cmd-o", OpenFolder, None),
        // Cmd-Shift-H goes to the home page.
        KeyBinding::new("cmd-shift-h", GoHome, None),
        // Cmd-Shift-T turns typewriter mode on or off.
        KeyBinding::new("cmd-shift-t", TypewriterMode, None),
        // Cmd-Shift-M shows or hides the Markdown symbols.
        KeyBinding::new("cmd-shift-m", ShowMarkdown, None),
        // Cmd-F finds words,
        KeyBinding::new("cmd-f", Find, None),
        // also from a text box, where the toolkit has another use for it.
        KeyBinding::new("cmd-f", Find, Some("Input")),
        // Cmd-G goes to the next place,
        KeyBinding::new("cmd-g", FindNext, None),
        // and Cmd-Shift-G to the one before.
        KeyBinding::new("cmd-shift-g", FindPrevious, None),
    ]);
    // Give it the keys for writing too.
    editor::bind_keys(cx);
}

/// The menus at the top of the screen, with a tick by what is on.
pub fn set_menus(typewriter: bool, markdown: bool, cx: &mut App) {
    // Give the Mac our list of menus:
    cx.set_menus([
        // The Zamysel menu, with Quit.
        Menu::new("Zamysel").items([MenuItem::action("Quit Zamysel", Quit)]),
        // The File menu, with:
        Menu::new("File").items([
            // New,
            MenuItem::action("New", New),
            // Open Folder, with dots as it asks something first,
            MenuItem::action("Open Folder…", OpenFolder),
            // and Go to Home.
            MenuItem::action("Go to Home", GoHome),
        ]),
        // The Edit menu. The Mac adds the emoji picker to it by itself.
        Menu::new("Edit").items([
            // Take back the last change,
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            // or do it again.
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            // A line,
            MenuItem::separator(),
            // then take text out and keep it,
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            // only keep it,
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            // put it back in,
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            // and select everything.
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
        // The Find menu:
        Menu::new("Find").items([
            // find words in this scene,
            MenuItem::action("Find in Scene…", Find),
            // go to the next place with them,
            MenuItem::action("Find Next", FindNext),
            // or to the one before.
            MenuItem::action("Find Previous", FindPrevious),
        ]),
        // The Format menu, with:
        Menu::new("Format").items([
            // Bold
            MenuItem::action("Bold", Bold),
            // and Italic,
            MenuItem::action("Italic", Italic),
            // a line,
            MenuItem::separator(),
            // the biggest heading,
            MenuItem::action("Heading 1", Heading1),
            // the one under it,
            MenuItem::action("Heading 2", Heading2),
            // the smallest,
            MenuItem::action("Heading 3", Heading3),
            // and the usual text,
            MenuItem::action("Normal Text", NormalText),
            // another line,
            MenuItem::separator(),
            // and the small menu with the same choices.
            MenuItem::action("Format at Cursor", FormatMenu),
        ]),
        // The View menu, with:
        Menu::new("View").items([
            // Show Markdown, ticked while the symbols are shown,
            MenuItem::action("Show Markdown", ShowMarkdown).checked(markdown),
            // Typewriter Mode, ticked while it is on.
            MenuItem::action("Typewriter Mode", TypewriterMode).checked(typewriter),
            // a line,
            MenuItem::separator(),
            // and the two looks, with a tick by the one that is on.
            MenuItem::action("Light", LightMode).checked(is_light()),
            // The other one is dark.
            MenuItem::action("Dark", DarkMode).checked(!is_light()),
        ]),
    ]);
}

// The whole app.
pub struct Zamysel {
    // Where the projects are.
    library: Library,
    // The page being shown.
    page: Page,
    /// Keeps the keyboard shortcuts working when no text field has the focus.
    focus: FocusHandle,
    // The folder picker is being shown.
    choosing: bool,
    // Why a folder couldn't be opened, while the window about it is open.
    refused: Option<Refused>,
    // Keeps us listening for news from it.
    _events: Subscription,
}

// The window that says why a folder couldn't be opened.
struct Refused {
    // What it says at the top.
    heading: &'static str,
    // What went wrong.
    problem: String,
    // Lets it have the keyboard, so that Escape and Enter work.
    focus: FocusHandle,
}

// The pages there are. Only one is shown at a time.
enum Page {
    // The home page.
    Home(Entity<HomePage>),
    // The writing page.
    Writing(Entity<WritingPage>),
}

// What the app can do.
impl Zamysel {
    // Starts the app.
    pub fn new(library: Library, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Use the colours that the writer chose.
        set_theme(library.light(), cx);
        // Put up the menus. Only those colours are ticked.
        set_menus(false, false, cx);
        // Make the home page, and listen to it.
        let (page, events) = Self::home(library.clone(), None, window, cx);
        // Make something that can hold the keyboard.
        let focus = cx.focus_handle();
        // Give it the keyboard, so the shortcuts work straight away.
        focus.focus(window, cx);
        // Make a new one with:
        Self {
            // the library,
            library,
            // the home page,
            page,
            // the thing that holds the keyboard,
            focus,
            // no folder being chosen,
            choosing: false,
            // no folder that couldn't be opened,
            refused: None,
            // Go on listening for news from it.
            _events: events,
        }
    }

    // Makes a home page and listens for what it asks.
    fn home(
        // Where the projects are.
        library: Library,
        // A message to show, if there is one.
        notice: Option<String>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the page, and our way of listening to it.
    ) -> (Page, Subscription) {
        // Make the page.
        let home = cx.new(|cx| HomePage::new(library, notice, window, cx));
        // Listen for its messages.
        let events = cx.subscribe_in(
            // This is who we listen to,
            &home,
            // the window,
            window,
            // and when it asks for a project, open that project.
            |app, _, event: &OpenRequested, window, cx| app.open(&event.0, window, cx),
        );
        // Hand both back.
        (Page::Home(home), events)
    }

    // Goes to the home page, with a message if there is one.
    fn show_home(&mut self, notice: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // Swap the page for a new home page.
        (self.page, self._events) = Self::home(self.library.clone(), notice, window, cx);
        // Take the keyboard back from the old page.
        self.focus.focus(window, cx);
        // Untick everything in the View menu, which only works while writing.
        set_menus(false, false, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Opens a project from the home page.
    fn open(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        // Try to open it. If it failed, stay on the home page and say why.
        if let Err(problem) = self.show_project(folder, window, cx) {
            // Make the page again, as the list may have changed too.
            self.show_home(Some(problem), window, cx);
        }
    }

    // Shows a project's writing page. If that fails, the page stays as it is.
    fn show_project(
        // This object, which we may change.
        &mut self,
        // Where the project is.
        folder: &Path,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back whether it worked.
    ) -> Result<()> {
        // Make sure that it is a project before touching anything in it.
        self.library.check(folder)?;
        // Try to make its writing page, or stop if that fails.
        let writing = WritingPage::open(folder, window, cx)?;
        // If it is kept somewhere else, remember where:
        if let Err(problem) = self.library.remember(folder) {
            // It is open all the same, so only show what went wrong.
            writing.update(cx, |page, _| page.notice = Some(problem));
        }
        // Remember that we are listening
        self._events =
            // for the page asking to go home.
            cx.subscribe_in(&writing, window, |app, _, _: &HomeRequested, window, cx| {
                // When it does, go home.
                app.go_home(window, cx)
            });
        // Tick typewriter mode in the menu if it is on here.
        set_menus(writing.read(cx).typewriter_on(), false, cx);
        // Show the writing page.
        self.page = Page::Writing(writing);
        // Ask for this to be drawn again.
        cx.notify();
        // Say that it worked.
        Ok(())
    }

    // Lets the writer choose a folder, and opens the project in it.
    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close the window about the last folder, if it is open.
        self.close_refused(window, cx);
        // If the picker is being shown already:
        if std::mem::replace(&mut self.choosing, true) {
            // Stop here.
            return;
        }
        // Show the picker.
        let chosen = choose_folder(cx);
        // Start a job beside everything else, so that the app goes on working:
        cx.spawn_in(window, async move |app, cx| {
            // Wait for the writer.
            let chosen = chosen.await;
            // Then, if the app is still there:
            let _ = app.update_in(cx, |app, window, cx| {
                // The picker is gone now.
                app.choosing = false;
                // See what they chose:
                app.open_chosen(chosen, window, cx);
            });
        })
        // Let the job finish by itself.
        .detach();
    }

    // Opens the folder that was chosen in the picker.
    fn open_chosen(
        // This object, which we may change.
        &mut self,
        // What came out of the picker.
        chosen: Result<Option<PathBuf>>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // See what it was:
        let folder = match chosen {
            // a folder,
            Ok(Some(folder)) => folder,
            // nothing, so leave everything as it is,
            Ok(None) => return,
            // or a picker that didn't work, so say why.
            Err(problem) => return self.refuse("That didn’t work", problem, window, cx),
        };
        // If it isn't a project:
        if let Err(problem) = self.library.check(&folder) {
            // See if we could look inside it at all:
            let heading = match std::fs::read_dir(&folder) {
                // if so, there is no project in it,
                Ok(_) => "This isn’t a Zamysel project",
                // and if not, we can't tell.
                Err(_) => "This folder can’t be opened",
            };
            // Say so, and stop here.
            return self.refuse(heading, problem, window, cx);
        }
        // If the words cannot be saved yet:
        if !self.leave(window, cx) {
            // Stay here. The writing page says what went wrong.
            return;
        }
        // Open it. If that fails:
        if let Err(problem) = self.show_project(&folder, window, cx) {
            // Say why.
            self.refuse("This project can’t be opened", problem, window, cx);
        }
    }

    // Opens the window that says why a folder couldn't be opened.
    fn refuse(
        // This object, which we may change.
        &mut self,
        // What it says at the top.
        heading: &'static str,
        // What went wrong.
        problem: String,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // Make something that can hold the keyboard.
        let focus = cx.focus_handle();
        // Give it the keyboard, so that nothing is typed in the story behind it.
        focus.focus(window, cx);
        // Remember what to show.
        self.refused = Some(Refused {
            // The words at the top,
            heading,
            // what went wrong,
            problem,
            // and the thing that holds the keyboard.
            focus,
        });
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Closes that window, and gives the keyboard back to the page.
    fn close_refused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If it isn't open:
        if self.refused.take().is_none() {
            // Stop here.
            return;
        }
        // It depends on the page:
        let has_field = match &self.page {
            // at home, a name may be half typed,
            Page::Home(home) => home.update(cx, |page, cx| page.focus_name(window, cx)),
            // and while writing, there is the story:
            Page::Writing(writing) => {
                // Put the cursor back in it.
                writing.update(cx, |page, cx| page.focus_editor(window, cx));
                // Answer yes.
                true
            }
        };
        // If nothing on the page has the keyboard:
        if !has_field {
            // Take it, so that the shortcuts work.
            self.focus.focus(window, cx);
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Draws that window, if it is open.
    fn refused_window(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // Look at what to show, or draw nothing if there isn't anything.
        let refused = self.refused.as_ref()?;
        // Draw it in the middle of the page:
        Some(dialog(
            // The box, with:
            dialog_box(refused.heading)
                // Let it hold the keyboard.
                .track_focus(&refused.focus)
                // When a key is pressed:
                .on_key_down(cx.listener(|app, event: &KeyDownEvent, window, cx| {
                    // It depends on the key:
                    match event.keystroke.key.as_str() {
                        // Escape closes the window,
                        "escape" => app.close_refused(window, cx),
                        // and Enter does what the bright button does.
                        "enter" => app.choose_folder(window, cx),
                        // Ignore anything else.
                        _ => {}
                    }
                }))
                // Put this inside it:
                .child(
                    // Start a box.
                    div()
                        // Leave 24 points of space below it.
                        .mb(px(24.))
                        // Make each line 1.45 times as tall as its letters.
                        .line_height(relative(1.45))
                        // Make the text or picture the softer text colour.
                        .text_color(color(TEXT_SOFT))
                        // Write what went wrong.
                        .child(refused.problem.clone()),
                )
                // Put this inside it:
                .child(
                    // The row of buttons, with:
                    dialog_buttons()
                        // Cancel, which closes the window,
                        .child(
                            // when it is clicked,
                            cancel_button().on_click(
                                // and changes nothing,
                                cx.listener(|app, _, window, cx| app.close_refused(window, cx)),
                            ),
                        )
                        // and a bright button,
                        .child(
                            // which says what it does,
                            main_button("choose-another", "Choose another folder").on_click(
                                // and shows the picker again.
                                cx.listener(|app, _, window, cx| app.choose_folder(window, cx)),
                            ),
                        ),
                ),
        ))
    }

    // Goes home, once the writer's words are safe.
    fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close the window about a folder, if it is open.
        self.close_refused(window, cx);
        // Stay on the page if the words couldn't be saved.
        if matches!(self.page, Page::Writing(_)) && self.leave(window, cx) {
            // Show the home page with no message.
            self.show_home(None, window, cx);
        }
    }

    /// Cmd-N: a new project at home, a new scene while writing.
    fn new_thing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close the window about a folder, if it is open.
        self.close_refused(window, cx);
        // It depends on the page:
        match &self.page {
            // at home, ask for the name of a new project,
            Page::Home(home) => home.update(cx, |page, cx| page.start_naming(window, cx)),
            // and while writing, add a scene.
            Page::Writing(writing) => writing.update(cx, |page, cx| page.add_scene(window, cx)),
        }
    }

    // Turns typewriter mode on or off.
    fn toggle_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close the window about a folder, if it is open.
        self.close_refused(window, cx);
        // Only do this on the writing page.
        if let Page::Writing(writing) = &self.page {
            // Ask the page to do it, and keep its answers.
            let (typewriter, markdown) = writing.update(cx, |page, cx| {
                // Switch it.
                page.toggle_typewriter(window, cx);
                // Answer what is on now.
                (page.typewriter_on(), page.markdown_on())
            });
            // Tick or untick both in the menu.
            set_menus(typewriter, markdown, cx);
        }
    }

    // Switches to light or dark mode, and remembers it.
    fn set_light(&mut self, light: bool, cx: &mut Context<Self>) {
        // Change all the colours.
        set_theme(light, cx);
        // Save the choice. If that fails, it only lasts until the app closes:
        let problem = self.library.set_light(light).err();
        // What is ticked in the menu depends on the page:
        let (typewriter, markdown) = match &self.page {
            // nothing on the home page,
            Page::Home(home) => home.update(cx, |page, cx| {
                // If saving failed:
                if problem.is_some() {
                    // Show the writer what went wrong.
                    page.notice = problem;
                    // Ask for this to be drawn again.
                    cx.notify();
                }
                // Answer that nothing is on.
                (false, false)
            }),
            // and while writing:
            Page::Writing(writing) => writing.update(cx, |page, cx| {
                // If saving failed:
                if problem.is_some() {
                    // Show the writer what went wrong.
                    page.notice = problem;
                    // Ask for this to be drawn again.
                    cx.notify();
                }
                // Answer what is on.
                (page.typewriter_on(), page.markdown_on())
            }),
        };
        // Tick the right things.
        set_menus(typewriter, markdown, cx);
    }

    // Opens the bar for finding words, or goes on or back with it.
    fn find(&mut self, back: Option<bool>, window: &mut Window, cx: &mut Context<Self>) {
        // Close the message about a folder, if there is one.
        self.close_refused(window, cx);
        // Only while writing:
        if let Page::Writing(writing) = &self.page {
            // tell the page.
            writing.update(cx, |page, cx| match back {
                // Go on or back,
                Some(back) => page.find_next(back, window, cx),
                // or open the bar.
                None => page.find(window, cx),
            });
        }
    }

    // Shows or hides the Markdown symbols.
    fn toggle_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close the window about a folder, if it is open.
        self.close_refused(window, cx);
        // Only do this on the writing page.
        if let Page::Writing(writing) = &self.page {
            // Ask the page to do it, and keep its answers.
            let (typewriter, markdown) = writing.update(cx, |page, cx| {
                // Switch it.
                page.toggle_markdown(window, cx);
                // Answer what is on now.
                (page.typewriter_on(), page.markdown_on())
            });
            // Tick or untick both in the menu.
            set_menus(typewriter, markdown, cx);
        }
    }

    /// Saves before the page or the window goes. False means it isn't safe yet.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // It depends on the page:
        match &self.page {
            // the home page has nothing to save,
            Page::Home(_) => true,
            // and the writing page has to save first.
            Page::Writing(writing) => writing.update(cx, |page, cx| page.leave(window, cx)),
        }
    }

    /// The last chance to save, when the Mac itself closes the app.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        // Only the writing page has words to save.
        if let Page::Writing(writing) = &self.page {
            // Save them now.
            writing.update(cx, |page, cx| page.save_now(cx));
        }
    }
}

// How the app looks.
impl Render for Zamysel {
    // Draws this part of the page.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Start a box.
        div()
            // Fill all the space there is.
            .size_full()
            // Fill it with the page colour.
            .bg(color(BACKGROUND))
            // Make the text or picture the main text colour.
            .text_color(color(TEXT))
            // Make the text 16 points in size.
            .text_size(px(16.))
            // Let it hold the keyboard.
            .track_focus(&self.focus)
            // Let the title bar be placed from its corners.
            .relative()
            // The title bar goes behind the page, so buttons on it still work.
            .child(
                // Start a box.
                div()
                    // Name it “title-bar”.
                    .id("title-bar")
                    // Let our tests find it.
                    .test_support()
                    // Place it ourselves,
                    .absolute()
                    // at the top,
                    .top_0()
                    // from the left edge
                    .left_0()
                    // to the right edge.
                    .right_0()
                    // Make it as tall as the bar with the title.
                    .h(px(44.))
                    // When it is clicked:
                    .on_click(|event, window, _| {
                        // if that was the second click of a double-click,
                        if event.click_count() == 2 {
                            // do what the Mac's settings say, which is usually to fill the screen.
                            window.titlebar_double_click();
                        }
                    }),
            )
            // When New is asked for, make something new.
            .on_action(cx.listener(|app, _: &New, window, cx| app.new_thing(window, cx)))
            // When Open Folder is asked for, let the writer choose one.
            .on_action(cx.listener(|app, _: &OpenFolder, window, cx| app.choose_folder(window, cx)))
            // When Go to Home is asked for, go home.
            .on_action(cx.listener(|app, _: &GoHome, window, cx| app.go_home(window, cx)))
            // When Light is asked for, use the colours of paper.
            .on_action(cx.listener(|app, _: &LightMode, _, cx| app.set_light(true, cx)))
            // When Dark is asked for, use the dark ones.
            .on_action(cx.listener(|app, _: &DarkMode, _, cx| app.set_light(false, cx)))
            // When Quit is asked for:
            .on_action(cx.listener(|app, _: &Quit, window, cx| {
                // If the words are safe,
                if app.leave(window, cx) {
                    // close the app.
                    cx.quit();
                }
            }))
            // Put the right page in it:
            .map(|root| match &self.page {
                // the home page,
                Page::Home(home) => root.child(home.clone()),
                // or the writing page.
                Page::Writing(writing) => root
                    // When typewriter mode is asked for,
                    .on_action(cx.listener(|app, _: &TypewriterMode, window, cx| {
                        // turn it on or off.
                        app.toggle_typewriter(window, cx)
                    }))
                    // When Find is asked for, open the bar.
                    .on_action(cx.listener(|app, _: &Find, window, cx| app.find(None, window, cx)))
                    // When Find Next is asked for:
                    .on_action(cx.listener(|app, _: &FindNext, window, cx| {
                        // go on,
                        app.find(Some(false), window, cx)
                    }))
                    // and when Find Previous is asked for:
                    .on_action(cx.listener(|app, _: &FindPrevious, window, cx| {
                        // go back.
                        app.find(Some(true), window, cx)
                    }))
                    // When the Markdown symbols are asked for,
                    .on_action(cx.listener(|app, _: &ShowMarkdown, window, cx| {
                        // show or hide them.
                        app.toggle_markdown(window, cx)
                    }))
                    // Put the writing page in.
                    .child(writing.clone()),
            })
            // The window about a folder that couldn't be opened, on top of the page.
            .children(self.refused_window(cx))
    }
}
