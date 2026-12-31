//! Decides which page is showing.

// Borrow Rust's way of naming a place on the disk.
use std::path::Path;

// Borrow the toolkit that draws the app.
use gpui_kit::{prelude::*, *};

// Borrow these from our own files:
use crate::{
    // the home page and its “open this project” message,
    home::{HomePage, OpenRequested},
    // the library, which finds the projects,
    store::Library,
    // our colours and shared pieces,
    style::*,
    // the writing page and its “go home” message.
    writing::{HomeRequested, WritingPage},
};

// Things the writer can ask for from a menu or the keyboard.
gpui_kit::actions!(zamysel, [Quit, New, GoHome, TypewriterMode]);

// Says which keys do what.
pub fn bind_keys(cx: &mut App) {
    // Give the toolkit our list of keys:
    cx.bind_keys([
        // Cmd-Q quits.
        KeyBinding::new("cmd-q", Quit, None),
        // Cmd-N makes something new.
        KeyBinding::new("cmd-n", New, None),
        // Cmd-Shift-H goes to the home page.
        KeyBinding::new("cmd-shift-h", GoHome, None),
        // Cmd-Shift-T turns typewriter mode on or off.
        KeyBinding::new("cmd-shift-t", TypewriterMode, None),
    ]);
}

/// The menus at the top of the screen, with a tick by typewriter mode if it's on.
pub fn set_menus(typewriter: bool, cx: &mut App) {
    // Give the Mac our list of menus:
    cx.set_menus([
        // The Zamysel menu, with Quit.
        Menu::new("Zamysel").items([MenuItem::action("Quit Zamysel", Quit)]),
        // The File menu, with:
        Menu::new("File").items([
            // New,
            MenuItem::action("New", New),
            // and Go to Home.
            MenuItem::action("Go to Home", GoHome),
        ]),
        // The View menu, with:
        Menu::new("View")
            // Typewriter Mode, ticked while it is on.
            .items([MenuItem::action("Typewriter Mode", TypewriterMode).checked(typewriter)]),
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
    // Keeps us listening for news from it.
    _events: Subscription,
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
        let home = cx.new(|_| HomePage::new(library, notice));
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
        // Untick typewriter mode, which only works while writing.
        set_menus(false, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Opens a project to write in.
    fn open(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        // Try to make its writing page.
        match WritingPage::open(folder, window, cx) {
            // If it worked:
            Ok(writing) => {
                // Remember that we are listening
                self._events =
                    // for the page asking to go home.
                    cx.subscribe_in(&writing, window, |app, _, _: &HomeRequested, window, cx| {
                        // When it does, go home.
                        app.go_home(window, cx)
                    });
                // Tick typewriter mode in the menu if it is on here.
                set_menus(writing.read(cx).typewriter_on(), cx);
                // Show the writing page.
                self.page = Page::Writing(writing);
                // Ask for this to be drawn again.
                cx.notify();
            }
            // If it failed, stay on the home page and say why.
            Err(problem) => self.show_home(Some(problem), window, cx),
        }
    }

    // Goes home, once the writer's words are safe.
    fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Stay on the page if the words couldn't be saved.
        if matches!(self.page, Page::Writing(_)) && self.leave(window, cx) {
            // Show the home page with no message.
            self.show_home(None, window, cx);
        }
    }

    /// Cmd-N: a new project at home, a new scene while writing.
    fn new_thing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        // Only do this on the writing page.
        if let Page::Writing(writing) = &self.page {
            // Ask the page to do it, and keep its answer.
            let on = writing.update(cx, |page, cx| {
                // Switch it.
                page.toggle_typewriter(window, cx);
                // Answer whether it is on now.
                page.typewriter_on()
            });
            // Tick or untick it in the menu.
            set_menus(on, cx);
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
            .bg(rgb(BACKGROUND))
            // Make the text or picture white.
            .text_color(rgb(TEXT))
            // Make the text 16 points in size.
            .text_size(px(16.))
            // Let it hold the keyboard.
            .track_focus(&self.focus)
            // When New is asked for, make something new.
            .on_action(cx.listener(|app, _: &New, window, cx| app.new_thing(window, cx)))
            // When Go to Home is asked for, go home.
            .on_action(cx.listener(|app, _: &GoHome, window, cx| app.go_home(window, cx)))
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
                    // Put the writing page in.
                    .child(writing.clone()),
            })
    }
}
