//! Decides which page is showing.

use std::path::Path;

use gpui_kit::{prelude::*, *};

use crate::{
    home::{HomePage, OpenRequested},
    store::Library,
    style::*,
    writing::{HomeRequested, WritingPage},
};

gpui_kit::actions!(zamysel, [Quit, New, GoHome, TypewriterMode]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-n", New, None),
        KeyBinding::new("cmd-shift-h", GoHome, None),
        KeyBinding::new("cmd-shift-t", TypewriterMode, None),
    ]);
}

/// The menus at the top of the screen, with a tick by typewriter mode if it's on.
pub fn set_menus(typewriter: bool, cx: &mut App) {
    cx.set_menus([
        Menu::new("Zamysel").items([MenuItem::action("Quit Zamysel", Quit)]),
        Menu::new("File").items([
            MenuItem::action("New", New),
            MenuItem::action("Go to Home", GoHome),
        ]),
        Menu::new("View")
            .items([MenuItem::action("Typewriter Mode", TypewriterMode).checked(typewriter)]),
    ]);
}

pub struct Zamysel {
    library: Library,
    page: Page,
    /// Keeps the keyboard shortcuts working when no text field has the focus.
    focus: FocusHandle,
    _events: Subscription,
}

enum Page {
    Home(Entity<HomePage>),
    Writing(Entity<WritingPage>),
}

impl Zamysel {
    pub fn new(library: Library, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (page, events) = Self::home(library.clone(), None, window, cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            library,
            page,
            focus,
            _events: events,
        }
    }

    fn home(
        library: Library,
        notice: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Page, Subscription) {
        let home = cx.new(|_| HomePage::new(library, notice));
        let events = cx.subscribe_in(
            &home,
            window,
            |app, _, event: &OpenRequested, window, cx| app.open(&event.0, window, cx),
        );
        (Page::Home(home), events)
    }

    fn show_home(&mut self, notice: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        (self.page, self._events) = Self::home(self.library.clone(), notice, window, cx);
        self.focus.focus(window, cx);
        set_menus(false, cx);
        cx.notify();
    }

    fn open(&mut self, folder: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match WritingPage::open(folder, window, cx) {
            Ok(writing) => {
                self._events =
                    cx.subscribe_in(&writing, window, |app, _, _: &HomeRequested, window, cx| {
                        app.go_home(window, cx)
                    });
                set_menus(writing.read(cx).typewriter_on(), cx);
                self.page = Page::Writing(writing);
                cx.notify();
            }
            Err(problem) => self.show_home(Some(problem), window, cx),
        }
    }

    fn go_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Stay on the page if the words couldn't be saved.
        if matches!(self.page, Page::Writing(_)) && self.leave(window, cx) {
            self.show_home(None, window, cx);
        }
    }

    /// Cmd-N: a new project at home, a new scene while writing.
    fn new_thing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.page {
            Page::Home(home) => home.update(cx, |page, cx| page.start_naming(window, cx)),
            Page::Writing(writing) => writing.update(cx, |page, cx| page.add_scene(window, cx)),
        }
    }

    fn toggle_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Page::Writing(writing) = &self.page {
            let on = writing.update(cx, |page, cx| {
                page.toggle_typewriter(window, cx);
                page.typewriter_on()
            });
            set_menus(on, cx);
        }
    }

    /// Saves before the page or the window goes. False means it isn't safe yet.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match &self.page {
            Page::Home(_) => true,
            Page::Writing(writing) => writing.update(cx, |page, cx| page.leave(window, cx)),
        }
    }

    /// The last chance to save, when the Mac itself closes the app.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if let Page::Writing(writing) = &self.page {
            writing.update(cx, |page, cx| page.save_now(cx));
        }
    }
}

impl Render for Zamysel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(BACKGROUND))
            .text_color(rgb(TEXT))
            .text_size(px(16.))
            .track_focus(&self.focus)
            .on_action(cx.listener(|app, _: &New, window, cx| app.new_thing(window, cx)))
            .on_action(cx.listener(|app, _: &GoHome, window, cx| app.go_home(window, cx)))
            .on_action(cx.listener(|app, _: &Quit, window, cx| {
                if app.leave(window, cx) {
                    cx.quit();
                }
            }))
            .map(|root| match &self.page {
                Page::Home(home) => root.child(home.clone()),
                Page::Writing(writing) => root
                    .on_action(cx.listener(|app, _: &TypewriterMode, window, cx| {
                        app.toggle_typewriter(window, cx)
                    }))
                    .child(writing.clone()),
            })
    }
}
