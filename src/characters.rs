//! The Characters page: everyone in the story, and a profile for each of them.

// Borrow these from Rust itself:
use std::{
    // ways to share something safely between two jobs,
    sync::{Arc, Mutex, PoisonError},
    // and lengths of time.
    time::Duration,
};

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // the scrollbar,
    base::Scrollbar,
    // the boxes to type in, and news from them,
    component::input::{Input, InputEvent, InputState, Textarea, TextareaState},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow these from our own files:
use crate::{
    // everyone in the story,
    cast::{self, Cast, Character, DeletedCharacter},
    // the box for a picture that was chosen,
    picker::choose_picture,
    // what a profile is made of,
    profile::{PARTS, Part, Profile},
    // the storage code,
    store::{self, SceneFile, last_part},
    // our colours and shared pieces,
    style::*,
    // and the Trash.
    trash::move_to_trash,
};

/// The page is at most this wide, with 12 points at both sides.
const WIDTH: f32 = 784.;
/// Words reach the disk at most this long after they're typed.
const SAVE_EVERY: Duration = Duration::from_secs(1);
// How long to wait after a save that failed.
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(5);
/// What the usual parts ask while they are empty, in the same order.
const QUESTIONS: [&str; 5] = [
    // For the appearance,
    "What do you notice first?",
    // the personality,
    "What are they like?",
    // the motivation,
    "What do they want?",
    // the backstory,
    "What happened before the story?",
    // and the notes.
    "Anything else",
];

/// What the page tells the writing page.
pub enum CharactersEvent {
    /// The writer wants a new character, who needs a folder.
    New,
    /// The writer chose the list, or the pictures.
    ListChosen(bool),
    /// Someone went to the Trash, and Undo can bring them back.
    Deleted(DeletedCharacter),
    /// Something to tell the writer. With nothing, the old message can go.
    Notice(Option<String>),
}

// Let the page send those messages.
impl EventEmitter<CharactersEvent> for Characters {}

// The page.
pub struct Characters {
    // Everyone in the story.
    cast: Cast,
    /// They are in a list, not shown as pictures.
    as_list: bool,
    /// The words being looked for.
    search: Entity<InputState>,
    /// The profile that is open. Without one, everyone is shown.
    open: Option<OpenProfile>,
    /// The menu that is open.
    menu: Option<Menu>,
    /// The Mac's own window for choosing a picture is open.
    choosing: bool,
    /// Has the keyboard when no box has it, so that shortcuts work.
    focus: FocusHandle,
    // How far everyone is scrolled.
    scroll: ScrollHandle,
    /// Counts the profiles that were opened, to tell them apart.
    opened: u64,
    // Keeps us listening for news from the search box.
    _events: Subscription,
}

// A menu on the page.
struct Menu {
    // What it is about.
    about: About,
    // Where it goes.
    at: Point<Pixels>,
}

// What a menu can be about.
#[derive(Clone, PartialEq)]
// There are two kinds.
enum About {
    // Someone on the page with everyone,
    Person(String),
    // or the picture in the open profile.
    Picture,
}

/// The profile that is open, with its boxes.
struct OpenProfile {
    /// Tells it apart from others that were open before.
    id: u64,
    /// Who it is, and their file. Someone new has none until there is
    /// something to keep.
    saved: Option<Saved>,
    // The box for the name,
    name: Entity<InputState>,
    // for the role,
    role: Entity<InputState>,
    // and for the age.
    age: Entity<InputState>,
    // The name of the picture's file, if there is one.
    picture: Option<String>,
    // The parts under that.
    parts: Vec<PartBox>,
    /// Counts every save asked for, so an old one can't replace a new one.
    revision: u64,
    /// Something changed since the last save was started.
    unsaved: bool,
    /// A save that is waiting or running.
    saving: Option<Task<()>>,
    // Whether the last save failed.
    failed: bool,
    /// The file has another name now, so the box for the name is out of date.
    name_is_old: bool,
    // How far it is scrolled.
    scroll: ScrollHandle,
    // Keeps us listening for news from the first three boxes.
    _events: [Subscription; 3],
}

// Someone who has a file.
struct Saved {
    // Their name, which is also the name of the file.
    name: String,
    /// The file, shared with the background save.
    file: Arc<Mutex<SceneFile>>,
}

// One part of the open profile.
struct PartBox {
    // What it is called.
    title: Title,
    // The box for its text.
    text: Entity<TextareaState>,
    // Keeps us listening for news from it, and from the name.
    _events: Vec<Subscription>,
}

// The name of a part.
enum Title {
    /// One of ours, with its place among them.
    Usual(usize),
    /// The writer's own, which they can change.
    Own(Entity<InputState>),
}

// What the page can do.
impl Characters {
    // Makes the page for the people in this folder.
    pub fn new(cast: Cast, as_list: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Make the search box, with grey words in it while it is empty.
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search characters"));
        // Listen to it:
        let events = cx.subscribe(&search, |page, _, event, cx| {
            // when something is typed,
            if matches!(event, InputEvent::Change) {
                // go back to the top,
                page.scroll.set_offset(Point::default());
                // and draw the page again.
                cx.notify();
            }
        });
        // Put it all together:
        Self {
            // the people,
            cast,
            // how they are shown,
            as_list,
            // the search box,
            search,
            // no profile open,
            open: None,
            // no menu,
            menu: None,
            // no picture being chosen,
            choosing: false,
            // something to hold the keyboard,
            focus: cx.focus_handle(),
            // the scrolling, at the top,
            scroll: ScrollHandle::new(),
            // no profiles opened yet,
            opened: 0,
            // and what we listen to.
            _events: events,
        }
    }

    /// How many people there are.
    pub fn count(&self) -> usize {
        // Count them.
        self.cast.people().len()
    }

    /// Gets ready to be shown, with everyone on it.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If a profile is open and it isn't safe yet, stay there.
        if !self.close_profile(window, cx) {
            // Stop here.
            return;
        }
        // Another app may have changed something, so read them again.
        self.cast.reread();
        // Draw the page again.
        cx.notify();
    }

    /// Puts the cursor in the search box, if there is one.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If the writer is in one of our boxes, leave them there.
        if self.focus.contains_focused(window, cx) && !self.focus.is_focused(window) {
            // Stop here.
            return;
        }
        // With a profile, or with nobody, there is no search box.
        match self.open.is_some() || self.count() == 0 {
            // The page itself gets the keyboard then,
            true => self.focus.focus(window, cx),
            // and otherwise the box does.
            false => self
                // The search box
                .search
                // gets the cursor.
                .update(cx, |search, cx| search.focus(window, cx)),
        }
    }

    /// Goes to the search box, with the words in it ready to type over.
    pub fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // It is on the page with everyone, so go there. If there is nobody to find:
        if !self.close_profile(window, cx) || self.count() == 0 {
            // stop here.
            return;
        }
        // In the search box:
        self.search.update(cx, |search, cx| {
            // put the cursor there,
            search.focus(window, cx);
            // and select what is in it.
            search.select_all(window, cx);
        });
    }

    // Shows a message at the bottom of the window.
    fn tell(&self, problem: impl Into<String>, cx: &mut Context<Self>) {
        // The writing page does that.
        cx.emit(CharactersEvent::Notice(Some(problem.into())));
    }

    // Chooses between the list and the pictures.
    fn show_as_list(&mut self, list: bool, cx: &mut Context<Self>) {
        // If that is how it is already:
        if list == self.as_list {
            // Stop here.
            return;
        }
        // Keep the choice.
        self.as_list = list;
        // Start at the top.
        self.scroll.set_offset(Point::default());
        // Let the project remember it.
        cx.emit(CharactersEvent::ListChosen(list));
        // Draw the page again.
        cx.notify();
    }

    // Opens someone's profile. With `rename`, their name is ready to type over.
    fn open_person(
        // The page, which we may change.
        &mut self,
        // Who it is.
        name: &str,
        // Whether the writer wants to change the name.
        rename: bool,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Close any menu.
        self.menu = None;
        // Draw the page again.
        cx.notify();
        // Read the profile:
        let (file, profile) = match self.cast.open(name) {
            // if that works, go on,
            Ok(found) => found,
            // and if not:
            Err(problem) => {
                // say what went wrong,
                self.tell(problem, cx);
                // look at who there really is,
                self.cast.reread();
                // and stop here.
                return;
            }
        };
        // Remember whose file it is.
        let saved = Saved {
            // This is the name,
            name: name.into(),
            // and this the file, ready to be shared.
            file: Arc::new(Mutex::new(file)),
        };
        // Make the boxes.
        let open = self.boxes(Some(saved), profile, window, cx);
        // If the name should be changed:
        if rename {
            // in its box,
            open.name.update(cx, |field, cx| {
                // put the cursor there,
                field.focus(window, cx);
                // and select all of it.
                field.select_all(window, cx);
            });
        } else {
            // Otherwise the page has the keyboard.
            self.focus.focus(window, cx);
        }
        // Show it.
        self.open = Some(open);
    }

    /// Opens an empty profile for someone new. Their files go in this folder.
    pub fn start_new(
        // The page, which we may change.
        &mut self,
        // The folder.
        folder: std::path::PathBuf,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Remember the folder.
        self.cast.set_folder(folder);
        // If the open profile isn't safe yet, stay there.
        if !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // Make empty boxes.
        let open = self.boxes(None, Profile::default(), window, cx);
        // Put the cursor in the one for the name.
        open.name.update(cx, |field, cx| field.focus(window, cx));
        // Show them.
        self.open = Some(open);
        // Draw the page again.
        cx.notify();
    }

    // Makes the boxes for a profile.
    fn boxes(
        // The page, which we may change.
        &mut self,
        // Whose it is, unless they are new.
        saved: Option<Saved>,
        // What goes in the boxes.
        profile: Profile,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the open profile.
    ) -> OpenProfile {
        // Give it a number of its own.
        self.opened += 1;
        // Take the name, or nothing.
        let name = saved
            // look at it, if there is one,
            .as_ref()
            // and copy the name.
            .map_or(String::new(), |saved| saved.name.clone());
        // A quick way to make a box with one line:
        let mut line = |text: String, question: &'static str| {
            // make it,
            cx.new(|cx| {
                // with grey words while it is empty,
                let field = InputState::new(window, cx).placeholder(question);
                // and with its text.
                field.default_value(text)
            })
        };
        // Make the one for the name,
        let name = line(name, "Name");
        // for the role,
        let role = line(profile.role, "Who are they in the story?");
        // and for the age.
        let age = cx.new(|cx| {
            // it asks for one while it is empty,
            let field = InputState::new(window, cx).placeholder("How old are they?");
            // and takes only a whole number. Words that are in the file already stay
            // until the writer changes them.
            field
                // This looks at every change,
                .validate(|text, _| is_whole_number(text))
                // and this is what it starts with.
                .default_value(profile.age)
        });
        // Listen to all three:
        let events = [
            // the name is used once the writer is done with it,
            cx.subscribe_in(&name, window, |page, _, event, window, cx| match event {
                // after Enter:
                InputEvent::PressEnter { .. } => {
                    // use it,
                    page.commit_name(window, cx);
                    // and go on to the role.
                    page.go_to(|open| open.role.clone(), window, cx);
                }
                // When they click somewhere else:
                InputEvent::Blur => {
                    // use it too.
                    page.commit_name(window, cx);
                }
                // Ignore anything else.
                _ => {}
            }),
            // The role is saved as it is typed,
            cx.subscribe_in(&role, window, |page, _, event, window, cx| match event {
                // after every change.
                InputEvent::Change => page.changed(cx),
                // Enter goes on to the age.
                InputEvent::PressEnter { .. } => page.go_to(|open| open.age.clone(), window, cx),
                // Ignore anything else.
                _ => {}
            }),
            // and so is the age.
            cx.subscribe_in(&age, window, |page, _, event, window, cx| match event {
                // This is a change.
                InputEvent::Change => page.changed(cx),
                // Enter goes on to the first part.
                InputEvent::PressEnter { .. } => page.go_to_part(0, window, cx),
                // Ignore anything else.
                _ => {}
            }),
        ];
        // Number the parts.
        let parts = profile.parts.into_iter().enumerate();
        // Make a box for each one:
        let parts = parts.map(|(i, part)| match i < PARTS.len() {
            // the first ones are ours,
            true => Self::usual_part(i, part.text, window, cx),
            // and the others are the writer's.
            false => Self::own_part(part, window, cx),
        });
        // Gather them into a list.
        let parts = parts.collect();
        // Put it all together:
        OpenProfile {
            // its number,
            id: self.opened,
            // whose it is,
            saved,
            // the box for the name,
            name,
            // for the role,
            role,
            // and for the age,
            age,
            // the picture,
            picture: profile.picture,
            // the parts,
            parts,
            // no saves yet,
            revision: 0,
            // nothing to save,
            unsaved: false,
            // so none waiting,
            saving: None,
            // and none that failed,
            failed: false,
            // the right name in the box,
            name_is_old: false,
            // the scrolling, at the top,
            scroll: ScrollHandle::new(),
            // and what we listen to.
            _events: events,
        }
    }

    // Makes a box that grows as you write in it.
    fn text_box(
        // The text to start with.
        text: String,
        // What to show in grey while it is empty.
        question: &'static str,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the box, and what listens to it.
    ) -> (Entity<TextareaState>, Subscription) {
        // Make it:
        let text = cx.new(|cx| {
            // it can have many lines,
            TextareaState::new(window, cx)
                // grows as you type,
                .auto_grow(1, 10_000)
                // shows the grey words when empty,
                .placeholder(question)
                // and starts with this text.
                .default_value(text)
        });
        // Listen to it:
        let events = cx.subscribe(&text, |page, _, event, cx| {
            // if the text changed,
            if matches!(event, InputEvent::Change) {
                // save soon.
                page.changed(cx);
            }
        });
        // Hand back both.
        (text, events)
    }

    // Makes the box for one of the usual parts.
    fn usual_part(
        // Which one, counting from 0.
        index: usize,
        // The text to start with.
        text: String,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the part.
    ) -> PartBox {
        // Make the box, with its question.
        let (text, events) = Self::text_box(text, QUESTIONS[index], window, cx);
        // Put it together:
        PartBox {
            // it has a name of ours,
            title: Title::Usual(index),
            // and this text.
            text,
            // Go on listening to it.
            _events: vec![events],
        }
    }

    // Makes the boxes for a part of the writer's own.
    fn own_part(part: Part, window: &mut Window, cx: &mut Context<Self>) -> PartBox {
        // Make the box for the text.
        let (text, text_events) = Self::text_box(part.text, "Write here…", window, cx);
        // Make the one for the name:
        let title = cx.new(|cx| {
            // it asks for one while it is empty,
            let field = InputState::new(window, cx).placeholder("Name this part");
            // and starts with this.
            field.default_value(part.name)
        });
        // Listen to the name too:
        let title_events = cx.subscribe_in(&title, window, |page, title, event, window, cx| {
            // find its part,
            let find = |open: &OpenProfile| open.parts.iter().position(|part| part.has(title));
            // which may be gone.
            let index = page.open.as_ref().and_then(find);
            // See what happened:
            match (event, index) {
                // a change has to be saved,
                (InputEvent::Change, _) => page.changed(cx),
                // Enter goes on to the text,
                (InputEvent::PressEnter { .. }, Some(index)) => page.go_to_part(index, window, cx),
                // and when the writer leaves it empty:
                (InputEvent::Blur, Some(index)) if page.part_is_blank(index, cx) => {
                    // take the part away again.
                    page.remove_part(index, cx);
                }
                // Ignore anything else.
                _ => {}
            }
        });
        // Put it together:
        PartBox {
            // the name can be changed,
            title: Title::Own(title),
            // and this is the text.
            text,
            // Go on listening to both.
            _events: vec![text_events, title_events],
        }
    }

    // Puts the cursor in one of the boxes with one line.
    fn go_to(
        // The page.
        &self,
        // Which box.
        which: impl FnOnce(&OpenProfile) -> Entity<InputState>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // If a profile is open:
        if let Some(open) = &self.open {
            // put the cursor there.
            which(open).update(cx, |field, cx| field.focus(window, cx));
        }
    }

    // Puts the cursor in the text of a part.
    fn go_to_part(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Find the part.
        let part = self.open.as_ref().and_then(|open| open.parts.get(index));
        // If it is there:
        if let Some(part) = part {
            // put the cursor in it.
            part.text.update(cx, |text, cx| text.focus(window, cx));
        }
    }

    // Adds a part of the writer's own, with the cursor in its name.
    fn add_part(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Start with nothing in it.
        let part = Part {
            // This is no name,
            name: String::new(),
            // and no text.
            text: String::new(),
        };
        // Make its boxes.
        let part = Self::own_part(part, window, cx);
        // If its name can be typed, as it can:
        if let Title::Own(title) = &part.title {
            // put the cursor there.
            title.update(cx, |title, cx| title.focus(window, cx));
        }
        // If a profile is open:
        if let Some(open) = &mut self.open {
            // add it at the end,
            open.parts.push(part);
            // and bring it into sight.
            open.scroll.scroll_to_bottom();
        }
        // Draw the page again.
        cx.notify();
    }

    // Tells whether a part of the writer's own has no text.
    fn part_is_empty(&self, index: usize, cx: &App) -> bool {
        // Find the part.
        let part = self.open.as_ref().and_then(|open| open.parts.get(index));
        // Look at its text.
        part.is_some_and(|part| part.text.read(cx).value().trim().is_empty())
    }

    // Tells whether it has no name either.
    fn part_is_blank(&self, index: usize, cx: &App) -> bool {
        // Find the part.
        let part = self.open.as_ref().and_then(|open| open.parts.get(index));
        // Look at its name.
        let nameless = part.is_some_and(|part| part.name(cx).trim().is_empty());
        // Both have to be empty.
        nameless && self.part_is_empty(index, cx)
    }

    // Takes away a part of the writer's own, but never one with text in it.
    fn remove_part(&mut self, index: usize, cx: &mut Context<Self>) {
        // If there are words in it:
        if !self.part_is_empty(index, cx) {
            // Stop here.
            return;
        }
        // If a profile is open:
        if let Some(open) = &mut self.open {
            // take it out,
            open.parts.remove(index);
        }
        // and save that.
        self.changed(cx);
    }

    // Something was typed, so it has to be saved.
    fn changed(&mut self, cx: &mut Context<Self>) {
        // If a profile is open:
        if let Some(open) = &mut self.open {
            // remember that there is something to save,
            open.unsaved = true;
            // and do it in a moment.
            self.save_soon(SAVE_EVERY, cx);
        }
        // Draw the page again.
        cx.notify();
    }

    /// Saves in the background, so that typing never waits for the disk.
    /// Changes made while a save is waiting are included in it.
    fn save_soon(&mut self, wait: Duration, cx: &mut Context<Self>) {
        // Without a profile there is nothing to save.
        let Some(open) = &mut self.open else {
            // Stop here.
            return;
        };
        // If a save is waiting already:
        if open.saving.is_some() {
            // Stop here.
            return;
        }
        // Remember which profile this is.
        let id = open.id;
        // Start a job beside everything else:
        open.saving = Some(cx.spawn(async move |page, cx| {
            // Wait a little.
            cx.background_executor().timer(wait).await;
            // Then take what we need from the page.
            let ready = page.update(cx, |page, cx| page.start_save(id, cx));
            // If the page is gone, or it is saved already:
            let Ok(Some((file, text, revision))) = ready else {
                // Stop here.
                return;
            };
            // Do the slow part away from the screen.
            let job = cx.background_spawn(async move { save(&file, &text, revision) });
            // Wait until that is done.
            let result = job.await;
            // Then, if the page is still there:
            let _ = page.update(cx, |page, cx| {
                // and the same profile is open:
                if let Some(open) = page.open.as_mut().filter(|open| open.id == id) {
                    // no save is running any more.
                    open.saving = None;
                    // Look at how it went.
                    page.after_save(result, cx);
                }
            });
        }));
    }

    // Takes what a save in the background needs. Someone new gets their file here.
    fn start_save(
        // The page, which we may change.
        &mut self,
        // Which profile it was for.
        id: u64,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back the file, the words and the number of this save.
    ) -> Option<(Arc<Mutex<SceneFile>>, String, u64)> {
        // Take what is in the boxes.
        let profile = self.profile(cx)?;
        // If another profile is open by now, there is nothing to do.
        let open = self.open.as_mut().filter(|open| open.id == id)?;
        // If they have a file:
        if let Some(saved) = &open.saved {
            // what we take now counts as saved.
            open.unsaved = false;
            // Give this save the next number.
            open.revision += 1;
            // Hand it all over.
            return Some((saved.file.clone(), profile.to_text(), open.revision));
        }
        // This was the save that was waiting.
        open.saving = None;
        // Make the file, which saves everything too.
        self.make_file(cx);
        // Nothing else is needed.
        None
    }

    // Everything that is in the boxes now.
    fn profile(&self, cx: &App) -> Option<Profile> {
        // Look at the open profile, if there is one.
        let open = self.open.as_ref()?;
        // Go through the parts:
        let parts = open.parts.iter().map(|part| Part {
            // take the name,
            name: part.name(cx),
            // and the text.
            text: part.text.read(cx).value().to_string(),
        });
        // Put it all together:
        Some(Profile {
            // the role,
            role: open.role.read(cx).value().to_string(),
            // the age,
            age: open.age.read(cx).value().to_string(),
            // the picture,
            picture: open.picture.clone(),
            // and the parts.
            parts: parts.collect(),
        })
    }

    /// Makes the file for someone new, with all that was typed. If their name
    /// can't be used they get one of ours, so the words are always safe.
    fn make_file(&mut self, cx: &mut Context<Self>) -> bool {
        // Take what is in the boxes.
        let (Some(profile), Some(open)) = (self.profile(cx), &self.open) else {
            // With nothing open, all is well.
            return true;
        };
        // Read the name.
        let typed = open.name.read(cx).value().to_string();
        // Try it.
        let mut made = self.cast.add(&typed, &profile);
        // If that failed:
        if let Err(problem) = &made {
            // say why,
            self.tell(problem.clone(), cx);
            // and use a name of ours.
            made = self.cast.add("", &profile);
        }
        // Take the open profile again.
        let Some(open) = &mut self.open else {
            // This can't happen, as we just had it.
            return true;
        };
        // See how it went:
        match made {
            // if it worked:
            Ok((name, file)) => {
                // everything is safe now.
                open.unsaved = false;
                // If the name isn't what was typed, change the box too.
                open.name_is_old = !typed.trim().is_empty() && typed.trim() != name;
                // Remember the file.
                let file = Arc::new(Mutex::new(file));
                // It belongs to this name.
                open.saved = Some(Saved { name, file });
                // Draw the page again.
                cx.notify();
                // Say that it worked.
                true
            }
            // If it failed again:
            Err(problem) => {
                // there is still something to save.
                open.unsaved = true;
                // Look at that as at any other save.
                self.after_save(Err(problem), cx)
            }
        }
    }

    // Looks at how a save went, and says whether it worked.
    fn after_save(&mut self, result: store::Result<()>, cx: &mut Context<Self>) -> bool {
        // Draw the page again.
        cx.notify();
        // Take what is in the boxes.
        let (Some(profile), Some(open)) = (self.profile(cx), &mut self.open) else {
            // With nothing open, all is well.
            return true;
        };
        // If something went wrong:
        if let Err(problem) = result {
            // remember that,
            open.failed = true;
            // and that there is still something to save.
            open.unsaved = true;
            // Tell the writer.
            self.tell(
                // These are the words.
                format!("{problem}. Your words are still here. Trying again."),
                // The app shows them.
                cx,
            );
            // Try again a little later.
            self.save_soon(TRY_AGAIN_AFTER, cx);
            // Say that it isn't safe.
            return false;
        }
        // If the save before this one failed:
        if std::mem::take(&mut open.failed) {
            // it is all right again, so take the message away.
            cx.emit(CharactersEvent::Notice(None));
        }
        // See if more was typed in the meantime.
        let more = open.unsaved;
        // Someone without a file has nothing to look at.
        let Some(saved) = &mut open.saved else {
            // Stop here.
            return true;
        };
        // See which file was written.
        let written = last_part(lock(&saved.file).path());
        // Its name is theirs, without the “.md”.
        let written = written.strip_suffix(".md").unwrap_or(&written).to_string();
        // Take the name they had.
        let old = std::mem::replace(&mut saved.name, written.clone());
        // If it isn't the same file, another app had changed theirs:
        if written != old {
            // the box needs the new name.
            open.name_is_old = true;
            // Find both of them.
            self.cast.reread();
            // Tell the writer what happened, and that nothing is lost.
            self.tell("Another app changed this character. Its version is untouched, and yours is now in a copy.", cx);
        } else {
            // Otherwise only the list may have to change.
            self.cast.update(Some(&old), &written, &profile);
        }
        // If more was typed:
        if more {
            // save that too.
            self.save_soon(SAVE_EVERY, cx);
        }
        // Say that it is safe.
        true
    }

    /// Saves straight away. Returns false if the words aren't safe yet.
    pub fn save_now(&mut self, cx: &mut Context<Self>) -> bool {
        // Take what is in the boxes.
        let (Some(profile), Some(open)) = (self.profile(cx), &mut self.open) else {
            // With nothing open, all is safe.
            return true;
        };
        // See if a save was waiting or running, and forget it.
        let waiting = open.saving.take().is_some();
        // See if there is anything to save.
        let any = open.unsaved || waiting;
        // If they have no file yet:
        let Some(saved) = &open.saved else {
            // see if there is at least a name.
            let named = !open.name.read(cx).value().trim().is_empty();
            // If there is anything, make the file.
            return !(any || named) || self.make_file(cx);
        };
        // If nothing changed:
        if !any {
            // the file is left alone.
            return true;
        }
        // Give this save the next number.
        open.revision += 1;
        // Nothing is left to save after it.
        open.unsaved = false;
        // Save it.
        let result = save(&saved.file, &profile.to_text(), open.revision);
        // Look at how it went.
        self.after_save(result, cx)
    }

    /// Gets ready to leave the profile. Returns false if it isn't safe to yet.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Use the name being typed, and save. Both have to work.
        self.commit_name(window, cx) && self.save_now(cx)
    }

    // Goes back to everyone. Returns false if the profile isn't safe yet.
    fn close_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Close any menu.
        self.menu = None;
        // Draw the page again.
        cx.notify();
        // If no profile is open:
        if self.open.is_none() {
            // there is nothing to do.
            return true;
        }
        // If it isn't safe yet:
        if !self.leave(window, cx) {
            // stay here.
            return false;
        }
        // Forget the boxes.
        self.open = None;
        // Move the keyboard out of them.
        self.focus.focus(window, cx);
        // Now it can go to the search box.
        self.focus(window, cx);
        // Say that it worked.
        true
    }

    // Puts the right name in the box, if it has changed.
    fn refresh_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Without a profile there is no such box.
        let Some(open) = &mut self.open else {
            // Stop here.
            return;
        };
        // See if it has changed, and note that we have seen it.
        let old = std::mem::take(&mut open.name_is_old);
        // If it has, and they have a name:
        if let Some(saved) = open.saved.as_ref().filter(|_| old) {
            // take a copy of it,
            let name = saved.name.clone();
            // and write it in the box.
            open.name
                // This is how to do that.
                .update(cx, |field, cx| field.set_value(name, window, cx));
        }
    }

    /// Gives them the name in the box. False if that couldn't be done.
    fn commit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Make sure that the name in the box is the right one.
        self.refresh_name(window, cx);
        // Without a profile, all is well.
        let Some(open) = &self.open else {
            // Stop here.
            return true;
        };
        // Read what is in the box.
        let typed = open.name.read(cx).value().trim().to_string();
        // Take another handle on it.
        let field = open.name.clone();
        // If they have no file yet:
        let Some(old) = open.saved.as_ref().map(|saved| saved.name.clone()) else {
            // without a name, wait for one.
            if typed.is_empty() {
                // That is fine.
                return true;
            }
            // Make the file.
            let made = self.make_file(cx);
            // If they couldn't get that name, show the one they got.
            self.refresh_name(window, cx);
            // Say how it went.
            return made;
        };
        // If the name is the same, or one of ours that was never shown:
        if typed == old || (typed.is_empty() && cast::is_unnamed(&old)) {
            // there is nothing to do.
            return true;
        }
        // Save the words first. If that fails:
        if !self.save_now(cx) {
            // the name has to wait.
            return false;
        }
        // If saving moved us to a copy, the typed name was for the other file:
        if self.open.as_ref().is_some_and(|open| open.name_is_old) {
            // keep the copy's name, which says what happened.
            self.refresh_name(window, cx);
            // That is fine.
            return true;
        }
        // Draw the page again.
        cx.notify();
        // Try to rename them:
        let renamed = self.cast.rename(&old, &typed);
        // Find where the file is then.
        let renamed = renamed.and_then(|name| Ok((self.cast.path(&name)?, name)));
        // See how it went:
        match (
            // what came of the new name,
            renamed,
            // and whose file it is.
            self.open.as_mut().and_then(|open| open.saved.as_mut()),
            // There are three ways it can go:
        ) {
            // if it worked:
            (Ok((path, name)), Some(saved)) => {
                // save there from now on,
                lock(&saved.file).moved_to(path);
                // and remember the name.
                saved.name = name;
                // Take away any old message.
                cx.emit(CharactersEvent::Notice(None));
                // Say that it worked.
                true
            }
            // If it failed:
            (Err(problem), _) => {
                // say why,
                self.tell(problem, cx);
                // and put the old name back.
                field.update(cx, |field, cx| field.set_value(old, window, cx));
                // Say that it didn't work.
                false
            }
            // This can't happen, as they had a file a moment ago.
            (Ok(_), None) => true,
        }
    }

    // Asks for a picture, and gives it to the open profile.
    fn choose_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close any menu.
        self.menu = None;
        // Draw the page again.
        cx.notify();
        // Remember which profile this is for. Without one:
        let Some(id) = self.open.as_ref().map(|open| open.id) else {
            // stop here.
            return;
        };
        // If the window for choosing is open already:
        if std::mem::replace(&mut self.choosing, true) {
            // Stop here.
            return;
        }
        // Show it.
        let chosen = choose_picture(cx);
        // The rest happens once there is an answer:
        cx.spawn_in(window, async move |page, cx| {
            // wait for it.
            let small = match chosen.await {
                // With a picture, make a small copy, away from the screen.
                Ok(Some(path)) => {
                    // This is that job.
                    let job = cx.background_spawn(async move { cast::shrink_picture(&path) });
                    // Wait until it is done.
                    job.await.map(Some)
                }
                // The writer may have changed their mind,
                Ok(None) => Ok(None),
                // or something went wrong.
                Err(problem) => Err(problem),
            };
            // Then, if the page is still there:
            let _ = page.update(cx, |page, cx| {
                // the window is closed now.
                page.choosing = false;
                // See if the same profile is open.
                let same = page.open.as_ref().is_some_and(|open| open.id == id);
                // Look at what we got:
                match small {
                    // a picture for this profile,
                    Ok(Some((bytes, ending))) if same => page.use_picture(&bytes, ending, cx),
                    // something to tell the writer,
                    Err(problem) => page.tell(problem, cx),
                    // or nothing to do.
                    Ok(_) => {}
                }
            });
        })
        // Let it run by itself.
        .detach();
    }

    // Gives the open profile this picture.
    fn use_picture(&mut self, bytes: &[u8], ending: &str, cx: &mut Context<Self>) {
        // Someone new needs a file first, as the picture is named after them.
        let new = self.open.as_ref().is_some_and(|open| open.saved.is_none());
        // If that can't be made:
        if new && !self.make_file(cx) {
            // Stop here.
            return;
        }
        // Take their name.
        let name = self.open.as_ref().and_then(|open| open.saved.as_ref());
        // Without one there is nobody to give it to.
        let Some(name) = name.map(|saved| saved.name.clone()) else {
            // Stop here.
            return;
        };
        // Put the picture in the project:
        let picture = match self.cast.write_picture(&format!("{name}.{ending}"), bytes) {
            // if that works, go on,
            Ok(picture) => picture,
            // and if not, say why.
            Err(problem) => return self.tell(problem, cx),
        };
        // An older picture may have had the same name, so forget how that looked.
        if let Some(path) = self.cast.picture_path(&picture) {
            // This is how to do that.
            ImageSource::from(path).remove_asset(cx);
        }
        // Use it.
        self.change_picture(Some(picture), cx);
    }

    // Changes which picture the open profile has, or takes it away.
    fn change_picture(&mut self, picture: Option<String>, cx: &mut Context<Self>) {
        // Close any menu.
        self.menu = None;
        // Without a profile there is nothing to do.
        let Some(open) = &mut self.open else {
            // Stop here.
            return;
        };
        // Swap it with the old one.
        let old = std::mem::replace(&mut open.picture, picture.clone());
        // There is something to save.
        open.unsaved = true;
        // Save it. The old picture goes to the Trash once that has worked.
        if self.save_now(cx)
            // Only if there was one,
            && let Some(old) = old
            // and it isn't the same.
            && Some(&old) != picture.as_ref()
        {
            // This is how to do that.
            self.cast.drop_picture(&old, move_to_trash);
        }
        // Draw the page again.
        cx.notify();
    }

    // Moves someone to the Trash.
    fn delete(&mut self, name: &str, cx: &mut Context<Self>) {
        // Close the menu.
        self.menu = None;
        // Try it:
        match self.cast.delete(name, move_to_trash) {
            // if it works, the writing page offers Undo,
            Ok(deleted) => cx.emit(CharactersEvent::Deleted(deleted)),
            // and if not, the writer should know.
            Err(problem) => self.tell(problem, cx),
        }
        // Draw the page again.
        cx.notify();
    }

    /// Brings back someone who was deleted.
    pub fn restore(
        // The page, which we may change.
        &mut self,
        // Who it is.
        deleted: &DeletedCharacter,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back whether it worked.
    ) -> store::Result<()> {
        // Draw the page again.
        cx.notify();
        // Put their files back.
        self.cast.restore(deleted)
    }

    // Escape closes a menu, then a profile, and else clears the search.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Draw the page again.
        cx.notify();
        // If a menu was open, it is closed now, and that is enough.
        if self.menu.take().is_some() {
            // Stop here.
            return;
        }
        // If a profile is open:
        if self.open.is_some() {
            // go back to everyone,
            self.close_profile(window, cx);
            // and stop here.
            return;
        }
        // Empty the search box.
        self.search
            // This is how to do that.
            .update(cx, |search, cx| search.set_value("", window, cx));
    }

    // Opens a menu.
    fn open_menu(&mut self, about: About, at: Point<Pixels>, cx: &mut Context<Self>) {
        // Remember what it is about, and where.
        self.menu = Some(Menu { about, at });
        // Draw the page again.
        cx.notify();
    }

    // Draws the menu, if it is open.
    fn menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // If it is closed, there is nothing to draw.
        let menu = self.menu.as_ref()?;
        // See what it is about:
        let rows = match &menu.about {
            // someone on the page,
            About::Person(name) => {
                // so keep their name for both clicks.
                let (rename, delete) = (name.clone(), name.clone());
                // Make a list with
                vec![
                    // a row to change their name,
                    menu_row("rename", "Rename")
                        // which opens their profile.
                        .on_click(cx.listener(move |page, _, window, cx| {
                            // This is how to do that.
                            page.open_person(&rename, true, window, cx)
                        }))
                        // Let it stand in for any row.
                        .into_any_element(),
                    // and one to delete them.
                    menu_row("delete", "Move to Trash")
                        // This is how to do that.
                        .on_click(cx.listener(move |page, _, _, cx| page.delete(&delete, cx)))
                        // Let it stand in for any row.
                        .into_any_element(),
                ]
            }
            // Or it is about the picture, so make a list with
            About::Picture => vec![
                // a row to choose another,
                menu_row("change-picture", "Change picture…")
                    // This is how to do that.
                    .on_click(cx.listener(|page, _, window, cx| page.choose_picture(window, cx)))
                    // Let it stand in for any row.
                    .into_any_element(),
                // and one to take it away.
                menu_row("remove-picture", "Remove picture")
                    // This is how to do that.
                    .on_click(cx.listener(|page, _, _, cx| page.change_picture(None, cx)))
                    // Let it stand in for any row.
                    .into_any_element(),
            ],
        };
        // Draw it on top of everything,
        Some(deferred(
            // at the mouse, but never outside the window.
            anchored().position(menu.at).snap_to_window().child(
                // Start with our box for lists.
                popup()
                    // Name it “menu”.
                    .id("menu")
                    // Make it 180 points wide.
                    .w(px(180.))
                    // A click anywhere else closes it.
                    .on_mouse_down_out(cx.listener(|page, _, _, cx| {
                        // Forget it,
                        page.menu = None;
                        // and draw the page again.
                        cx.notify();
                    }))
                    // Put the rows in it.
                    .children(rows),
            ),
        ))
    }

    // Draws someone's picture, or their first letter.
    fn face(&self, name: &str, picture: Option<&String>, size: f32) -> Div {
        // Take the first letter.
        let letter = name
            // leave out spaces in front,
            .trim()
            // go through the letters,
            .chars()
            // take the first,
            .next()
            // and make it a capital.
            .map(|c| c.to_uppercase().to_string());
        // Find the picture's file.
        let path = picture.and_then(|picture| self.cast.picture_path(picture));
        // Start a box.
        div()
            // Let the picture be placed on top of the letter.
            .relative()
            // Make it this wide and tall,
            .size(px(size))
            // whatever is beside it.
            .flex_none()
            // Lay its contents out in a line,
            .flex()
            // halfway up,
            .items_center()
            // in the middle.
            .justify_center()
            // Round its corners, a small one a little less.
            .rounded(px(if size > 60. { 6. } else { 4. }))
            // Fill it with the colour for something chosen.
            .bg(color(SELECTED))
            // Make the letter fit the box,
            .text_size(px((size * 0.34).round()))
            // in grey.
            .text_color(color(TEXT_MUTED))
            // This is the letter. It stays if the picture can't be shown.
            .children(letter)
            // This is the picture, if there is one:
            .children(path.map(|path| {
                // read it from its file,
                img(path)
                    // put it on top of the letter,
                    .absolute()
                    // from corner to corner,
                    .size_full()
                    // cut off what sticks out,
                    .object_fit(ObjectFit::Cover)
                    // and round it like the box.
                    .rounded(px(if size > 60. { 6. } else { 4. }))
            }))
    }

    // Draws the page with everyone.
    fn everyone(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        // See if there is anyone.
        let any = self.count() > 0;
        // Find the people to show.
        let people = self.cast.search(&self.search.read(cx).value());
        // See if there are none.
        let none = people.is_empty();
        // Draw each of them:
        let cards: Vec<_> = people
            // go through them,
            .into_iter()
            // with a number,
            .enumerate()
            // in the way the writer chose,
            .map(|(i, person)| self.person(i, person, cx))
            // and gather them into a list.
            .collect();
        // Start a box.
        div()
            // Fill the space there is.
            .size_full()
            // Lay its contents out from top to bottom,
            .flex()
            // under each other.
            .flex_col()
            // Put the top of the page in it.
            .child(self.top(any, window, cx))
            // Put the people under that:
            .child(
                // in a box
                div()
                    // for the scrollbar to be placed in,
                    .relative()
                    // that takes up the free space,
                    .flex_1()
                    // and can be shorter than what is in it.
                    .min_h_0()
                    // Fill it:
                    .map(|body| match (any, none) {
                        // there is nobody at all,
                        (false, _) => body.child(message(
                            // so say that,
                            "No characters yet",
                            // and what this page is for.
                            Some("Keep track of the people in your story here."),
                        )),
                        // or nobody who fits,
                        (true, true) => body.child(message("Nobody matches", None)),
                        // or there are some.
                        (true, false) => body
                            // Put them in a box that scrolls:
                            .child(
                                // This is that box.
                                div()
                                    // Name it “everyone”.
                                    .id("everyone")
                                    // Fill the space.
                                    .size_full()
                                    // Let it scroll up and down,
                                    .overflow_y_scroll()
                                    // and remember how far.
                                    .track_scroll(&self.scroll)
                                    // Lay its contents out in a line,
                                    .flex()
                                    // in the middle,
                                    .justify_center()
                                    // from the top.
                                    .items_start()
                                    // Inside it is the page,
                                    .child(
                                        // in the usual width.
                                        column()
                                            // Leave 24 points at the end.
                                            .pb(px(24.))
                                            // Put the people in it.
                                            .child(self.arrange(cards)),
                                    ),
                            )
                            // Its scrollbar is on the right.
                            .child(Scrollbar::vertical(&self.scroll)),
                    }),
            )
    }

    // Puts the pictures next to each other, or the rows under each other.
    fn arrange(&self, cards: Vec<AnyElement>) -> Div {
        // See which it is:
        match self.as_list {
            // rows go from top to bottom,
            true => div().flex().flex_col().children(cards),
            // and pictures fill a line, and then the next.
            false => div()
                // Make room for the edge around the first one.
                .mx(px(-8.))
                // Lay them out in a line
                .flex()
                // that goes on under itself,
                .flex_wrap()
                // 4 points from each other.
                .gap(px(4.))
                // These are the pictures.
                .children(cards),
        }
    }

    // Draws the title, the button and the search box.
    fn top(&self, any: bool, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Start a box
        div()
            // that never shrinks in height,
            .flex_none()
            // with its contents in a line,
            .flex()
            // in the middle.
            .justify_center()
            // Inside it is the page:
            .child(
                // in the usual width,
                column()
                    // with 16 points above it,
                    .pt(px(16.))
                    // and 16 under it.
                    .pb(px(16.))
                    // Start with the title and the button:
                    .child(
                        // in a row,
                        div()
                            // 38 points tall.
                            .h(px(38.))
                            // Lay its contents out in a line,
                            .flex()
                            // halfway up,
                            .items_center()
                            // at both sides.
                            .justify_between()
                            // This is the title:
                            .child(
                                // in a box
                                div()
                                    // with text 26 points in size,
                                    .text_size(px(26.))
                                    // a little bold.
                                    .font_weight(FontWeight::SEMIBOLD)
                                    // These are the words.
                                    .child("Characters"),
                            )
                            // This is the button:
                            .child(
                                // in a box
                                div()
                                    // named “new-character”.
                                    .id("new-character")
                                    // Let our tests find it.
                                    .test_support()
                                    // Make it 34 points tall.
                                    .h(px(34.))
                                    // Leave 10 points inside it, on the left,
                                    .pl(px(10.))
                                    // and 14 on the right.
                                    .pr(px(14.))
                                    // Lay its contents out in a line,
                                    .flex()
                                    // halfway up,
                                    .items_center()
                                    // 6 points from each other.
                                    .gap(px(6.))
                                    // Round its corners by 6 points.
                                    .rounded(px(6.))
                                    // Fill it with the colour for something chosen,
                                    .bg(color(SELECTED))
                                    // or another one when the mouse is over it.
                                    .hover(|style| style.bg(color(HOVER)))
                                    // Show a hand there too.
                                    .cursor_pointer()
                                    // Start with a plus,
                                    .child(icon("icons/plus.svg").size(px(18.)))
                                    // and then the words.
                                    .child("New character")
                                    // When it is clicked, ask for a folder first.
                                    .on_click(cx.listener(|_, _, _, cx| {
                                        // The writing page has the project.
                                        cx.emit(CharactersEvent::New)
                                    })),
                            ),
                    )
                    // With someone to find, add the search box:
                    .when(any, |top| {
                        // in a row
                        top.child(
                            // under the title.
                            div()
                                // Leave 14 points above it.
                                .mt(px(14.))
                                // Lay its contents out in a line,
                                .flex()
                                // 4 points from each other.
                                .gap(px(4.))
                                // This is the search box.
                                .child(
                                    // It is the same as in Book notes.
                                    search_box(
                                        // This is its name,
                                        "characters-search",
                                        // and what it is for.
                                        "Search characters",
                                        // These are its words.
                                        &self.search,
                                        // It looks different while it is typed in.
                                        window,
                                        // It needs the app to see that.
                                        cx,
                                    )
                                    // Leave some more room after it.
                                    .mr(px(8.)),
                                )
                                // This shows them as pictures,
                                .child(self.view_button(false, cx))
                                // and this as a list.
                                .child(self.view_button(true, cx)),
                        )
                    }),
            )
    }

    // Draws the button for the list, or the one for the pictures.
    fn view_button(&self, list: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // See if that is how it is now.
        let on = list == self.as_list;
        // Pick its name, its picture and its words:
        let (id, picture, label) = match list {
            // for the list,
            true => ("as-list", "icons/list.svg", "Show as a list"),
            // or for the pictures.
            false => ("as-gallery", "icons/layout-grid.svg", "Show as pictures"),
        };
        // Start a box.
        div()
            // Give it that name.
            .id(id)
            // Let our tests find it.
            .test_support()
            // Tell screen readers what it does.
            .aria_label(label)
            // Make it 36 points wide and tall,
            .size(px(36.))
            // whatever is beside it.
            .flex_none()
            // Lay its contents out in a line,
            .flex()
            // halfway up,
            .items_center()
            // in the middle.
            .justify_center()
            // Round its corners by 6 points.
            .rounded(px(6.))
            // Show a hand when the mouse is over it.
            .cursor_pointer()
            // Fill it if it is chosen,
            .when(on, |button| button.bg(color(SELECTED)))
            // and light up the other one under the mouse.
            .when(!on, |button| button.hover(|style| style.bg(color(HOVER))))
            // This is the picture,
            .child(
                // from the toolkit,
                icon(picture)
                    // a little smaller than usual,
                    .size(px(20.))
                    // and in grey if it isn't chosen.
                    .text_color(color(if on { TEXT } else { TEXT_MUTED })),
            )
            // When it is clicked, show them that way.
            .on_click(cx.listener(move |page, _, _, cx| page.show_as_list(list, cx)))
    }

    // Draws someone, as a picture or as a row.
    fn person(&self, index: usize, person: &Character, cx: &mut Context<Self>) -> AnyElement {
        // Take the name and the role.
        let (name, role) = (person.name.clone(), person.role.clone());
        // Keep the name for both clicks.
        let (clicked, right_clicked) = (name.clone(), About::Person(name.clone()));
        // See if the menu is about them.
        let chosen = self
            // take the menu,
            .menu
            // look at it, if there is one,
            .as_ref()
            // and see who it is about.
            .is_some_and(|menu| menu.about == right_clicked);
        // Start with what both have:
        let card = div()
            // a name for our tests,
            .id(("character", index))
            // who can find it,
            .test_support()
            // and read this.
            .aria_label(name.clone())
            // Round its corners by 6 points.
            .rounded(px(6.))
            // Show a hand when the mouse is over it,
            .cursor_pointer()
            // and light it up,
            .hover(|style| style.bg(color(HOVER)))
            // also while its menu is open.
            .when(chosen, |card| card.bg(color(HOVER)))
            // When it is clicked:
            .on_click(cx.listener(move |page, _, window, cx| {
                // open their profile.
                page.open_person(&clicked, false, window, cx)
            }))
            // When it is right-clicked:
            .on_mouse_down(
                // with that button,
                MouseButton::Right,
                // do this:
                cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                    // leave the keyboard where it is,
                    window.prevent_default();
                    // and open their menu.
                    page.open_menu(right_clicked.clone(), event.position, cx)
                }),
            );
        // The name is a little bold, and cut short if it is too long.
        let name_box = div()
            // Cut it short if it is too long.
            .truncate()
            // Make it a little bold.
            .font_weight(FontWeight::SEMIBOLD)
            // This is the name.
            .child(name);
        // See how they are shown:
        match self.as_list {
            // as a picture with words under it,
            false => card
                // 152 points wide,
                .w(px(152.))
                // 200 points tall,
                .h(px(200.))
                // with 8 points around it.
                .p(px(8.))
                // Start with the picture,
                .child(self.face(&person.name, person.picture.as_ref(), 136.))
                // then the name,
                .child(name_box.mt(px(6.)))
                // and then the role:
                .child(
                    // in a box
                    div()
                        // that is cut short too,
                        .truncate()
                        // with text 14 points in size,
                        .text_size(px(14.))
                        // in grey.
                        .text_color(color(TEXT_MUTED))
                        // This is the role.
                        .child(role),
                ),
            // or as a row,
            true => card
                // 48 points tall,
                .h(px(48.))
                // a little wider than the page.
                .mx(px(-12.))
                // Leave 12 points inside it at both sides.
                .px(px(12.))
                // Lay its contents out in a line,
                .flex()
                // halfway up,
                .items_center()
                // 14 points from each other.
                .gap(px(14.))
                // Start with a small picture,
                .child(self.face(&person.name, person.picture.as_ref(), 32.))
                // then the name,
                .child(name_box.w(px(140.)).flex_none())
                // the role:
                .child(
                    // in a box
                    div()
                        // 166 points wide,
                        .w(px(166.))
                        // whatever is beside it,
                        .flex_none()
                        // cut short if it is too long,
                        .truncate()
                        // in grey.
                        .text_color(color(TEXT_MUTED))
                        // This is the role.
                        .child(role),
                )
                // and what they want, in the rest of the row.
                .child(
                    // Start a box.
                    div()
                        // Let it take up the free space,
                        .flex_1()
                        // and shrink if it has to.
                        .min_w_0()
                        // Cut it short if it is too long.
                        .truncate()
                        // These are the words.
                        .child(person.wants.clone()),
                ),
        }
        // Let both stand in for the same thing.
        .into_any_element()
    }

    // Draws the open profile.
    fn open_profile(&self, open: &OpenProfile, cx: &mut Context<Self>) -> Div {
        // Draw each part:
        let parts: Vec<_> = open
            // go through them,
            .parts
            // one at a time,
            .iter()
            // with a number,
            .enumerate()
            // and draw each one.
            .map(|(i, part)| self.part(i, part, cx))
            // Gather them into a list.
            .collect();
        // Start a box
        div()
            // for the scrollbar to be placed in.
            .relative()
            // Fill the space there is.
            .size_full()
            // Put the profile in a box that scrolls:
            .child(
                // This is that box.
                div()
                    // Name it “profile”.
                    .id("profile")
                    // Let our tests find it.
                    .test_support()
                    // Fill the space.
                    .size_full()
                    // Let it scroll up and down,
                    .overflow_y_scroll()
                    // and remember how far.
                    .track_scroll(&open.scroll)
                    // Lay its contents out in a line,
                    .flex()
                    // in the middle,
                    .justify_center()
                    // from the top.
                    .items_start()
                    // Inside it is the page:
                    .child(
                        // in the usual width,
                        column()
                            // with 14 points above it,
                            .pt(px(14.))
                            // and 40 under it.
                            .pb(px(40.))
                            // Start with the way back,
                            .child(self.back(cx))
                            // then the picture and the name,
                            .child(self.head(open, cx))
                            // then the parts,
                            .children(parts)
                            // and then a way to add one.
                            .child(self.add_part_row(cx)),
                    ),
            )
            // Its scrollbar is on the right.
            .child(Scrollbar::vertical(&open.scroll))
    }

    // Draws the way back to everyone.
    fn back(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Start a line, so that the button is only as wide as its words.
        div().flex().child(
            // This is the button.
            div()
                // Name it “all-characters”.
                .id("all-characters")
                // Let our tests find it.
                .test_support()
                // Let it stick out, so that the arrow is in line with the picture.
                .ml(px(-6.))
                // Make it 28 points tall.
                .h(px(28.))
                // Leave 6 points inside it at both sides.
                .px(px(6.))
                // Lay its contents out in a line,
                .flex()
                // halfway up,
                .items_center()
                // 6 points from each other.
                .gap(px(6.))
                // Round its corners by 6 points.
                .rounded(px(6.))
                // Show a hand when the mouse is over it,
                .cursor_pointer()
                // and light it up.
                .hover(|style| style.bg(color(HOVER)))
                // Write in grey.
                .text_color(color(TEXT_MUTED))
                // Start with an arrow,
                .child(
                    // from the toolkit,
                    icon("icons/arrow-left.svg")
                        // a little smaller than usual,
                        .size(px(18.))
                        // and in grey too.
                        .text_color(color(TEXT_MUTED)),
                )
                // and then the words.
                .child("Characters")
                // When it is clicked:
                .on_click(cx.listener(|page, _, window, cx| {
                    // go back.
                    page.close_profile(window, cx);
                })),
        )
    }

    // Draws the picture, the name, the role and the age.
    fn head(&self, open: &OpenProfile, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Take the name for the letter.
        let name = open.name.read(cx).value().to_string();
        // See if there is a picture.
        let has_picture = open.picture.is_some();
        // Start a box.
        div()
            // Leave 12 points above it,
            .mt(px(12.))
            // and 28 under it.
            .mb(px(28.))
            // Lay its contents out in a line,
            .flex()
            // 28 points from each other.
            .gap(px(28.))
            // Start with the picture:
            .child(
                // in a box
                div()
                    // named “picture”.
                    .id("picture")
                    // Let our tests find it.
                    .test_support()
                    // Tell screen readers what a click does.
                    .aria_label(if has_picture {
                        // with a picture, this,
                        "Change picture"
                    } else {
                        // and without one, this.
                        "Add a picture"
                    })
                    // Never squash it.
                    .flex_none()
                    // Show a hand when the mouse is over it.
                    .cursor_pointer()
                    // Fill it:
                    .map(|picture| match has_picture {
                        // with the picture,
                        true => picture.child(self.face(&name, open.picture.as_ref(), 132.)),
                        // or a place for one.
                        false => picture.child(empty_picture()),
                    })
                    // When it is clicked:
                    .on_click(cx.listener(|page, event: &ClickEvent, window, cx| {
                        // see if there is a picture.
                        let any = page
                            // take the open profile,
                            .open
                            // look at it, if there is one,
                            .as_ref()
                            // and see if it has a picture.
                            .is_some_and(|open| open.picture.is_some());
                        // If there is,
                        match any {
                            // ask what to do with it,
                            true => page.open_menu(About::Picture, event.position(), cx),
                            // and if not, choose one.
                            false => page.choose_picture(window, cx),
                        }
                    })),
            )
            // Then the words beside it:
            .child(
                // in a box
                div()
                    // that takes up the free space,
                    .flex_1()
                    // and may shrink.
                    .min_w_0()
                    // Start with the name:
                    .child(
                        // in a box
                        div()
                            // named “character-name”.
                            .id("character-name")
                            // Let our tests find it,
                            .test_support()
                            // and read it.
                            .aria_label(name)
                            // This is the box to type in.
                            .child(
                                // It is one line,
                                plain_input(&open.name, "Name")
                                    // 48 points tall,
                                    .h(px(48.))
                                    // with letters of 36 points,
                                    .text_size(px(36.))
                                    // and room for all of them.
                                    .line_height(px(48.)),
                            ),
                    )
                    // Then the role and the age:
                    .child(
                        // in a row
                        div()
                            // 12 points under the name.
                            .mt(px(12.))
                            // Lay its contents out in a line,
                            .flex()
                            // 24 points from each other.
                            .gap(px(24.))
                            // This is the role, which gets more room,
                            .child(
                                // This is the heading with its box,
                                fact("role", "Role", &open.role)
                                    // a little over half as wide as the row,
                                    .w(relative(0.58))
                                    // whatever is beside it.
                                    .flex_none(),
                            )
                            // and this the age.
                            .child(fact("age", "Age", &open.age).flex_1()),
                    ),
            )
    }

    // Draws one part of the profile.
    fn part(&self, index: usize, part: &PartBox, cx: &mut Context<Self>) -> AnyElement {
        // Take its name for screen readers.
        let label = part.name(cx);
        // Draw the name:
        let title = match &part.title {
            // ours can't be changed,
            Title::Usual(_) => div().child(label.clone()),
            // and the writer's own can.
            Title::Own(title) => div()
                // Let the cross be placed from its corners.
                .relative()
                // The toolkit's box puts the name 4 points lower, so move it up.
                .mt(px(-4.))
                // Leave room for it.
                .pr(px(26.))
                // This is the box to type in.
                .child(plain_input(title, "Name of this part").font_weight(FontWeight::SEMIBOLD))
                // With no text in the part, there is a cross:
                .when(self.part_is_empty(index, cx), |title| {
                    // in a box
                    title.child(
                        // that we place ourselves.
                        div()
                            // Name it after its part.
                            .id(("remove-part", index))
                            // Let our tests find it.
                            .test_support()
                            // Tell screen readers what it does.
                            .aria_label("Remove this part")
                            // Place it
                            .absolute()
                            // on the right,
                            .right_0()
                            // at the top.
                            .top_0()
                            // Leave 3 points around the picture.
                            .p(px(3.))
                            // Round its corners by 6 points.
                            .rounded(px(6.))
                            // Hide it,
                            .opacity(0.)
                            // until the mouse is over the part.
                            .group_hover("part", |style| style.opacity(1.))
                            // Light it up under the mouse,
                            .hover(|style| style.bg(color(HOVER)))
                            // with a hand.
                            .cursor_pointer()
                            // This is the picture:
                            .child(
                                // a small cross,
                                icon("icons/x.svg")
                                    // 16 points in size,
                                    .size(px(16.))
                                    // in grey.
                                    .text_color(color(TEXT_MUTED)),
                            )
                            // When it is clicked, take the part away.
                            .on_click(
                                // This is how to do that.
                                cx.listener(move |page, _, _, cx| page.remove_part(index, cx)),
                            ),
                    )
                }),
        };
        // Start a box.
        div()
            // Name it after its place.
            .id(("part", index))
            // Let our tests find it,
            .test_support()
            // and read its name.
            .aria_label(label.clone())
            // Let the cross know when the mouse is over it.
            .group("part")
            // Draw a thin line above it,
            .border_t_1()
            // in our line colour.
            .border_color(color(LINE))
            // Leave 16 points above the text,
            .pt(px(16.))
            // and 22 under it.
            .pb(px(22.))
            // Lay its contents out in a line,
            .flex()
            // 20 points from each other.
            .gap(px(20.))
            // Start with the name,
            .child(
                // which is 180 points wide,
                title
                    // like this,
                    .w(px(180.))
                    // whatever is beside it,
                    .flex_none()
                    // with room between its lines,
                    .line_height(px(24.))
                    // and a little bold.
                    .font_weight(FontWeight::SEMIBOLD),
            )
            // and then the text:
            .child(
                // in a box
                div()
                    // named after its part.
                    .id(("part-text", index))
                    // Let our tests find it.
                    .test_support()
                    // The toolkit's box has 8 points above its text and under it, so take
                    // those away again. Then the text is in line with its name.
                    .my(px(-8.))
                    // Let it take up the free space,
                    .flex_1()
                    // and shrink if it has to.
                    .min_w_0()
                    // This is the box to type in.
                    .child(
                        // It has these words.
                        Textarea::new(&part.text)
                            // Leave out its own line.
                            .appearance(false)
                            // Tell screen readers what it is for.
                            .aria_label(label)
                            // Leave no space inside it at the sides,
                            .px(px(0.))
                            // or above and below.
                            .py(px(0.))
                            // Make the text 16 points in size,
                            .text_size(px(16.))
                            // with room between the lines.
                            .line_height(px(24.)),
                    ),
            )
            // Let it stand in for anything.
            .into_any_element()
    }

    // Draws the button that adds a part.
    fn add_part_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Start a box
        div()
            // with a thin line above it,
            .border_t_1()
            // in our line colour.
            .border_color(color(LINE))
            // Leave 12 points under the line.
            .pt(px(12.))
            // Lay its contents out in a line, so the button is as wide as its words.
            .flex()
            // This is the button:
            .child(
                // in a box
                div()
                    // named “add-part”.
                    .id("add-part")
                    // Let our tests find it.
                    .test_support()
                    // Let it stick out a little.
                    .ml(px(-6.))
                    // Make it 32 points tall.
                    .h(px(32.))
                    // Leave 6 points inside it at both sides.
                    .px(px(6.))
                    // Lay its contents out in a line,
                    .flex()
                    // halfway up,
                    .items_center()
                    // 6 points from each other.
                    .gap(px(6.))
                    // Round its corners by 6 points.
                    .rounded(px(6.))
                    // Show a hand when the mouse is over it,
                    .cursor_pointer()
                    // and light it up.
                    .hover(|style| style.bg(color(HOVER)))
                    // Write in grey.
                    .text_color(color(TEXT_MUTED))
                    // Start with a plus,
                    .child(
                        // from the toolkit,
                        icon("icons/plus.svg")
                            // a little smaller than usual,
                            .size(px(18.))
                            // and in grey too.
                            .text_color(color(TEXT_MUTED)),
                    )
                    // and then the words.
                    .child("Add a part")
                    // When it is clicked, add one.
                    .on_click(cx.listener(|page, _, window, cx| page.add_part(window, cx))),
            )
    }
}

// What a part can do.
impl PartBox {
    // Tells its name.
    fn name(&self, cx: &App) -> String {
        // See whose it is:
        match &self.title {
            // one of ours,
            Title::Usual(index) => PARTS[*index].to_string(),
            // or what the writer typed.
            Title::Own(title) => title.read(cx).value().to_string(),
        }
    }

    // Tells whether this is the box for its name.
    fn has(&self, field: &Entity<InputState>) -> bool {
        // Only the writer's own parts have one.
        matches!(&self.title, Title::Own(title) if title == field)
    }
}

// Takes a shared file, so that nobody else can use it at the same time.
fn lock(file: &Mutex<SceneFile>) -> std::sync::MutexGuard<'_, SceneFile> {
    // Wait for our turn, even if another job broke while it had the file.
    file.lock().unwrap_or_else(PoisonError::into_inner)
}

// Saves a profile.
fn save(file: &Mutex<SceneFile>, text: &str, revision: u64) -> store::Result<()> {
    // Wait for our turn, and save it in the careful way.
    lock(file).save(text, revision)
}

// Tells whether a text is a whole number, like 34.
fn is_whole_number(text: &str) -> bool {
    // Every letter of it has to be a digit.
    text.chars().all(|letter| letter.is_ascii_digit())
}

// The middle of the page, in its usual width.
fn column() -> Div {
    // Fill the width, but no more than this, with 12 points at both sides.
    div().w_full().max_w(px(WIDTH)).px(px(12.))
}

// A box to type one line in, without a frame.
fn plain_input(field: &Entity<InputState>, label: &'static str) -> Input {
    // Start with the toolkit's box.
    Input::new(field)
        // Leave out its own line.
        .appearance(false)
        // Tell screen readers what it is for.
        .aria_label(label)
        // Make it 24 points tall,
        .h(px(24.))
        // with no space at the sides,
        .px(px(0.))
        // or above and below.
        .py(px(0.))
        // Make the text 16 points in size.
        .text_size(px(16.))
}

// A small heading with a box under it.
fn fact(id: &'static str, label: &'static str, field: &Entity<InputState>) -> Stateful<Div> {
    // Start a box.
    div()
        // Give it this name.
        .id(id)
        // Start from no width, so that the space is shared out.
        .flex_basis(px(0.))
        // Let it shrink if it has to.
        .min_w_0()
        // Start with the heading:
        .child(
            // in a box
            div()
                // with text 14 points in size,
                .text_size(px(14.))
                // a little bold,
                .font_weight(FontWeight::SEMIBOLD)
                // and grey.
                .text_color(color(TEXT_MUTED))
                // This is the heading.
                .child(label),
        )
        // This is the box to type in, 4 points under it.
        .child(div().mt(px(4.)).child(plain_input(field, label)))
}

// The place for a picture that isn't there yet.
fn empty_picture() -> Div {
    // Start a box.
    div()
        // Make it as big as a picture.
        .size(px(132.))
        // Lay its contents out from top to bottom,
        .flex()
        // under each other,
        .flex_col()
        // in the middle,
        .items_center()
        // and halfway up.
        .justify_center()
        // Leave 6 points between them.
        .gap(px(6.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Fill it with the panel colour.
        .bg(color(CARD))
        // Draw a thin line around it,
        .border_1()
        // in our line colour.
        .border_color(color(LINE))
        // Light it up when the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
        // Write in grey,
        .text_color(color(TEXT_MUTED))
        // with text 14 points in size.
        .text_size(px(14.))
        // Start with a small picture,
        .child(icon("icons/image.svg").text_color(color(TEXT_MUTED)))
        // and then the words.
        .child("Add a picture")
}

// How the page is drawn.
impl Render for Characters {
    // Draws it.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Make sure that the name in the box is the right one.
        self.refresh_name(window, cx);
        // Start a box.
        div()
            // Name it “characters-page”.
            .id("characters-page")
            // Let our tests find it.
            .test_support()
            // Let it have the keyboard when no box has it.
            .track_focus(&self.focus)
            // Fill the space there is.
            .size_full()
            // Look at each key before a box gets it:
            .capture_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                // if it is Escape,
                if event.keystroke.key == "escape" {
                    // use it ourselves,
                    page.escape(window, cx);
                    // and keep it from the others.
                    cx.stop_propagation();
                }
            }))
            // Fill it:
            .child(match &self.open {
                // with a profile,
                Some(open) => self.open_profile(open, cx),
                // or with everyone.
                None => self.everyone(window, cx),
            })
            // The menu goes on top, if it is open.
            .children(self.menu(cx))
    }
}
