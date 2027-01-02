//! The writing page: the project's scenes on the left, the open scene in the middle.

// Borrow these from Rust itself:
use std::{
    // a list where nothing is in twice,
    collections::HashSet,
    // places on the disk,
    path::{Path, PathBuf},
    // ways to share something safely between two jobs,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    // and lengths of time.
    time::Duration,
};

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its ready-made pieces:
    component::{
        // the boxes to type in, and news from them,
        input::{Input, InputEvent, InputState},
    },
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow these from our own files:
use crate::{
    // the page with every scene's notes, and what it tells us,
    book_notes::{BookNotes, NoteClicked},
    // everyone in the story,
    cast::Cast,
    // the page about them, and what it tells us,
    characters::{Characters, CharactersEvent},
    // the box for the story, and what it tells us,
    editor::{CloseMenu, Edited, Editor},
    // the bar for finding words,
    find_bar::{FindBar, FindClosed},
    // the goals,
    goals::{self, Goals},
    // what goes on in the scene list,
    manage::{Dragged, Item, Landing, Managing},
    // a note on the page with all of them,
    note_list::{Chapter, Note},
    // a scene's notes,
    notes::SceneNotes,
    // the panel on the right, and what it tells us,
    panel::{Changed, ScenePanel, TagClicked, TagsDone},
    // the stats and goals, and what they tell us,
    progress::{Numbers, Progress, ProgressEvent},
    // numbers with commas,
    project::with_commas,
    // the counts for a scene,
    stats::Stats,
    // the storage code,
    store::{self, OpenProject, Scene, SceneFile},
    // our colours and shared pieces,
    style::*,
    // the rules for tags,
    tags,
    // and how wide the panels are.
    widths::{self, Side},
};

// Takes a shared file, so that nobody else can use it at the same time.
fn lock(file: &Mutex<SceneFile>) -> MutexGuard<'_, SceneFile> {
    // Wait for our turn, even if another job broke while it had the file.
    file.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Words reach the disk at most this long after they're typed.
const SAVE_EVERY: Duration = Duration::from_secs(1);
// How wide the box for the story is, with 12 points on both sides of the text.
// Typewriter mode uses it too, so that the lines stay the same.
pub(crate) const COLUMN: f32 = 714.;
// How long to wait after a save that failed: 5 seconds.
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// Asks the app to go back to the home page.
pub struct HomeRequested;

// Let the writing page send that message.
impl EventEmitter<HomeRequested> for WritingPage {}

// The page where the writing happens.
pub struct WritingPage {
    // The project that is open.
    pub(crate) project: OpenProject,
    // Which scene is open, counting from 0.
    pub(crate) current: usize,
    /// Chapters folded shut in the sidebar.
    pub(crate) folded: HashSet<String>,
    // What is going on in the scene list.
    pub(crate) managing: Managing,
    // A message to show, if there is one.
    pub(crate) notice: Option<String>,
    // Whether the Markdown symbols are shown.
    markdown: bool,
    /// Only scenes with this tag are in the sidebar.
    shown_tag: Option<String>,
    /// The list of all tags is open.
    pub(crate) listing_tags: bool,
    /// The bar for finding words, which keeps what was last looked for.
    pub(crate) find_bar: Entity<FindBar>,
    /// Whether that bar is open.
    pub(crate) finding: bool,
    // Listens for the bar asking to be closed.
    _find_events: Subscription,
    /// The page with every scene's notes, which keeps what was last looked for.
    book_notes: Entity<BookNotes>,
    /// The page about the characters.
    pub(crate) characters: Entity<Characters>,
    // Keeps us listening for news from it.
    _characters_events: Subscription,
    /// Which page is in the middle.
    pub(crate) shown: Shown,
    /// The edge of a panel that is being dragged, if there is one.
    resizing: Option<Resizing>,
    // Keeps us listening for news from it.
    _notes_events: Subscription,
    // The open scene, with its boxes.
    scene: OpenScene,
    // The counts for it.
    stats: Stats,
    // The stats and goals at the bottom of the panel.
    progress: Entity<Progress>,
    // Keeps us listening to them.
    _progress_events: Subscription,
    /// Counts every save asked for, so an old one can't replace a new one.
    revision: u64,
    // Whether the last save failed.
    save_failed: bool,
    /// The scene was renamed or became a copy, so the name at the top is out of date.
    pub(crate) name_is_old: bool,
    /// Something changed since the last save was started.
    unsaved: bool,
    /// A save that is waiting or running.
    saving: Option<Task<()>>,
}

// Let it be copied and compared.
#[derive(Clone, Copy, PartialEq)]
/// What can be in the middle of the window.
pub(crate) enum Shown {
    /// The open scene.
    Scene,
    /// Every scene's notes.
    Notes,
    /// The characters.
    Characters,
}

// The scene that is open.
struct OpenScene {
    /// Shared with the background save.
    file: Arc<Mutex<SceneFile>>,
    // The box the story is typed in.
    editor: Entity<Editor>,
    // The box the scene's name is typed in.
    name: Entity<InputState>,
    // The panel on the right.
    panel: Entity<ScenePanel>,
    // The file with the notes, shared in the same way.
    notes_file: Arc<Mutex<SceneFile>>,
    /// Where the notes should be. If saving put them elsewhere, it made a copy.
    notes_path: PathBuf,
    // Keeps us listening to all of these.
    _events: [Subscription; 5],
}

/// Where the open scene was before a change to the project.
pub(crate) struct OpenFile {
    // Where its file was.
    path: PathBuf,
    // Where its notes were.
    notes: PathBuf,
}

/// The edge of a panel, while it is being dragged.
struct Resizing {
    // Which panel it belongs to.
    side: Side,
    /// Where the mouse was.
    from: Pixels,
    /// How wide the panel was then.
    width: f32,
    /// It has moved, so there is something to save.
    moved: bool,
}

/// Everything read from disk for a scene, before any of it is shown.
struct Files {
    // The scene's name.
    name: String,
    // The file with the story.
    file: SceneFile,
    // The story.
    text: String,
    // The file with the notes.
    notes_file: SceneFile,
    // The notes, taken apart.
    notes: SceneNotes,
    // Where the notes are.
    notes_path: PathBuf,
}

// How these are read.
impl Files {
    // Reads everything for one scene.
    fn read(project: &OpenProject, scene: &Scene) -> store::Result<Self> {
        // Open the story, or stop if that fails.
        let (file, text) = SceneFile::open(project.full_path(scene))?;
        // Work out where the notes are.
        let notes_path = project.notes_path(scene);
        // Open the notes, or start new ones.
        let (notes_file, notes) = SceneFile::open_or_new(notes_path.clone());
        // Hand it all back:
        Ok(Self {
            // the name,
            name: scene.name().into(),
            // the story's file,
            file,
            // the story,
            text,
            // the notes' file,
            notes_file,
            // the notes, taken apart,
            notes: SceneNotes::parse(&notes),
            // and where they are.
            notes_path,
        })
    }
}

// How an open scene is made.
impl OpenScene {
    // Makes the boxes for a scene that has been read.
    fn new(
        // What was read.
        files: Files,
        // Whether typewriter mode is on.
        typewriter: bool,
        // Whether the Markdown symbols are shown.
        markdown: bool,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for the writing page.
        cx: &mut Context<WritingPage>,
        // It gives back the open scene.
    ) -> Self {
        // Take the files apart into:
        let Files {
            // the name,
            name,
            // the story's file,
            file,
            // the story,
            text,
            // the notes' file,
            notes_file,
            // the notes,
            notes,
            // and where they are.
            notes_path,
            // All of it comes from what we read.
        } = files;
        // Make the box for the story:
        let editor = cx.new(|cx| {
            // Put the story in. The cursor goes to the end, where the writing stopped.
            let mut editor = Editor::new(text, cx);
            // Use typewriter mode if it is on.
            editor.set_typewriter(typewriter, cx);
            // Give it the keyboard, so that the writing can start.
            editor.focus_handle(cx).focus(window, cx);
            // If the symbols should be shown:
            if markdown {
                // Show them.
                editor.show_symbols(true, window, cx);
            }
            // Hand back the box.
            editor
        });
        // Make the box for the name.
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        // Make the panel on the right.
        let panel = cx.new(|cx| ScenePanel::new(notes, window, cx));
        // Listen to all of them:
        let events = [
            // when the story has changed, save soon.
            cx.subscribe(&editor, |page, _, _: &Edited, cx| page.changed(cx)),
            // When something in the panel changes:
            cx.subscribe(&panel, |page, _, _: &Changed, cx| {
                // Bring the tags up to date.
                page.refresh_tags(cx);
                // Save soon.
                page.changed(cx);
            }),
            // When a tag is clicked:
            cx.subscribe_in(&panel, window, |page, _, TagClicked(tag), window, cx| {
                // show only its scenes, or all of them again.
                page.show_tag(tag, window, cx)
            }),
            // When the writer is done with tags:
            cx.subscribe_in(&panel, window, |page, _, _: &TagsDone, window, cx| {
                // put the cursor back in the story.
                page.focus_editor(window, cx)
            }),
            // When something happens to the name:
            cx.subscribe_in(&name, window, |page, _, event, window, cx| match event {
                // If it was Enter:
                InputEvent::PressEnter { .. } => {
                    // Use the new name.
                    page.rename(window, cx);
                    // Put the cursor back in the story.
                    page.focus_editor(window, cx);
                }
                // If the writer clicked somewhere else:
                InputEvent::Blur => {
                    // Use the new name.
                    page.rename(window, cx);
                }
                // Ignore anything else.
                _ => {}
            }),
        ];
        // Make a new one with:
        Self {
            // the story's file, ready to be shared,
            file: Arc::new(Mutex::new(file)),
            // the box for the story,
            editor,
            // the box for the name,
            name,
            // the panel,
            panel,
            // the notes' file, ready to be shared,
            notes_file: Arc::new(Mutex::new(notes_file)),
            // where the notes are,
            notes_path,
            // Go on listening for news from it.
            _events: events,
        }
    }

    // Takes the story's file for a moment.
    fn file(&self) -> MutexGuard<'_, SceneFile> {
        // Wait for our turn with it.
        lock(&self.file)
    }

    // Takes the notes' file for a moment.
    fn notes_file(&self) -> MutexGuard<'_, SceneFile> {
        // Wait for our turn with it.
        lock(&self.notes_file)
    }
}

// What the writing page can do.
impl WritingPage {
    // Opens a project and makes its page.
    pub fn open(folder: &Path, window: &mut Window, cx: &mut App) -> store::Result<Entity<Self>> {
        // Open the project, or stop if that fails.
        let mut project = OpenProject::open(folder)?;
        // Find the scene that was open last.
        let current = project.last_scene();
        // Read that scene, or stop if that fails.
        let files = Files::read(&project, &project.scenes[current])?;
        // Count what is in it.
        let stats = Stats::of(&files.text);
        // Remember how many words it has.
        project.scenes[current].words = stats.words;
        // Make the page:
        Ok(cx.new(|cx| {
            // Gather the numbers to show.
            let numbers = numbers(&project, stats);
            // Gather the goals:
            let goals = Goals {
                // the scene's goal is with its notes,
                scene: files.notes.goal,
                // and the others are with the project.
                ..project.goals()
            };
            // Make the stats and goals.
            let progress = cx.new(|cx| Progress::new(numbers, goals, window, cx));
            // Listen to them:
            let progress_events = cx.subscribe_in(
                // this is who we listen to,
                &progress,
                // the window,
                window,
                // and this is what we do:
                |page: &mut Self, _, event, window, cx| match event {
                    // If a goal was changed:
                    ProgressEvent::GoalsChanged(goals) => {
                        // Give the new goals to the project.
                        page.project.set_goals(*goals);
                        // In the open scene,
                        page.scene
                            // in its panel,
                            .panel
                            // keep the scene's own goal.
                            .update(cx, |panel, _| panel.set_goal(goals.scene));
                        // Save soon.
                        page.changed(cx);
                    }
                    // If the writer is done, put the cursor back in the story.
                    ProgressEvent::Done => page.focus_editor(window, cx),
                },
            );
            // Open the scene.
            let scene = OpenScene::new(files, project.typewriter(), false, window, cx);
            // Make the bar for finding words in it.
            let find_bar = cx.new(|cx| FindBar::new(scene.editor.clone(), window, cx));
            // When it asks to be closed, close it.
            let find_events = cx.subscribe_in(
                // Listen to the bar,
                &find_bar,
                // in this window.
                window,
                // When it says so:
                |page: &mut Self, _, _: &FindClosed, window, cx| {
                    // The cursor goes to what was found.
                    page.stop_finding(window, cx)
                },
            );
            // Make the page with every scene's notes.
            let book_notes = cx.new(|cx| BookNotes::new(window, cx));
            // Listen to it:
            let notes_events = cx.subscribe_in(
                // this page,
                &book_notes,
                // in this window.
                window,
                // When a note is clicked, go to its scene.
                |page: &mut Self, _, NoteClicked(note), window, cx| {
                    // This is how to do that.
                    page.go_to_note(note, window, cx)
                },
            );
            // Read who is in the story.
            let cast = Cast::read(project.characters_folder());
            // See how the writer likes to see them.
            let as_list = project.characters_as_list();
            // Make the page about them.
            let characters = cx.new(|cx| Characters::new(cast, as_list, window, cx));
            // Listen to it:
            let characters_events = cx.subscribe_in(
                // this page,
                &characters,
                // in this window.
                window,
                // When it has news, look at that.
                |page: &mut Self, _, event, window, cx| page.characters_news(event, window, cx),
            );
            // Put the page together:
            let mut page = Self {
                // the open scene,
                scene,
                // the bar for finding words,
                find_bar,
                // which is closed,
                finding: false,
                // Go on listening to it.
                _find_events: find_events,
                // the page with every scene's notes,
                book_notes,
                // the page about the characters,
                characters,
                // what we listen to in it,
                _characters_events: characters_events,
                // the open scene in the middle,
                shown: Shown::Scene,
                // no edge being dragged,
                resizing: None,
                // what we listen to in it,
                _notes_events: notes_events,
                // its counts,
                stats,
                // the stats and goals,
                progress,
                // our way of listening to them,
                _progress_events: progress_events,
                // the project,
                project,
                // which scene is open,
                current,
                // no chapters folded,
                folded: HashSet::new(),
                // nothing going on in the list,
                managing: Managing::default(),
                // no message,
                notice: None,
                // the Markdown symbols hidden,
                markdown: false,
                // every scene shown,
                shown_tag: None,
                // the list of tags closed,
                listing_tags: false,
                // no saves yet,
                revision: 0,
                // so none that failed,
                save_failed: false,
                // the right name at the top,
                name_is_old: false,
                // nothing to save,
                unsaved: false,
                // and no save running.
                saving: None,
            };
            // Tell the panel which tags there are.
            page.refresh_tags(cx);
            // Hand back the page.
            page
        }))
    }

    /// The scenes changed, so the numbers and tags may have too.
    pub(crate) fn show_progress(&mut self, cx: &mut Context<Self>) {
        // Bring the tags up to date.
        self.refresh_tags(cx);
        // Gather the numbers to show.
        let numbers = numbers(&self.project, self.stats);
        // In the stats and goals,
        self.progress
            // show them.
            .update(cx, |progress, cx| progress.show(numbers, cx));
    }

    /// Shares the open scene's tags with the scene list, and all the tags with
    /// the panel.
    fn refresh_tags(&mut self, cx: &mut Context<Self>) {
        // Take another handle on the panel.
        let panel = self.scene.panel.clone();
        // Copy the open scene's tags into the list of scenes.
        self.project.scenes[self.current].tags = panel.read(cx).tags().to_vec();
        // Do the same with its notes.
        self.project.scenes[self.current].notes = panel.read(cx).notes(cx);
        // If the page with every scene's notes is shown:
        if self.shown == Shown::Notes {
            // take the scenes that have some,
            let chapters = self.chapters_with_notes();
            // and let it show them.
            self.book_notes
                // It stays where it is if nothing changed.
                .update(cx, |notes, cx| notes.show(chapters, cx));
        }
        // Count all the tags.
        let all = self.all_tags();
        // Show every scene again once none have the tag.
        let shown = self.shown_tag.take();
        // Keep the chosen tag only if some scene still has it.
        self.shown_tag = shown.filter(|tag| all.iter().any(|(other, _)| tags::same(other, tag)));
        // Make a copy of it for the panel.
        let shown = self.shown_tag.clone();
        // Give both to the panel.
        panel.update(cx, |panel, cx| panel.show_tags(all, shown, cx));
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Finds every tag in the project, with how many scenes have it.
    fn all_tags(&self) -> Vec<(String, usize)> {
        // Count the tags of every scene.
        tags::count(self.project.scenes.iter().map(|scene| &scene.tags[..]))
    }

    /// Shows only the scenes with a tag, or every scene if it's already on.
    fn show_tag(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        // See if this tag is chosen already.
        let on = self.shown_tag.as_ref().is_some_and(|t| tags::same(t, tag));
        // If it is, choose none. If not, choose it.
        self.shown_tag = (!on).then(|| tag.to_string());
        // The scenes are listed on the left, so open that if it is closed.
        if !on
            // This is whether it is.
            && !self.project.sidebar_open()
            // Try to open it. If the choice can't be saved:
            && let Err(problem) = self.project.set_sidebar_open(true)
        {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
        // Close the list of tags.
        self.listing_tags = false;
        // Bring everything up to date.
        self.refresh_tags(cx);
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
    }

    // Lists the scenes that have notes, under their chapters.
    fn chapters_with_notes(&self) -> Vec<Chapter> {
        // Take the chapters in order.
        let chapters = self.project.chapters().into_iter();
        // For each one:
        let chapters = chapters.map(|(chapter, scenes)| {
            // take its scenes,
            let scenes = scenes.iter().map(|&i| &self.project.scenes[i]);
            // keep the ones with notes,
            let scenes = scenes.filter(|scene| !scene.notes.is_empty());
            // and put them under its name.
            (chapter_name(chapter), scenes.cloned().collect::<Vec<_>>())
        });
        // Leave out chapters with nothing in them.
        chapters.filter(|(_, scenes)| !scenes.is_empty()).collect()
    }

    /// Shows every scene's notes in place of the open scene.
    fn open_book_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If it is shown already, or the open scene isn't safe yet, stay here.
        if self.shown == Shown::Notes || !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // Another app may have changed some, so read them again.
        self.project.reread_notes();
        // Show the page.
        self.shown = Shown::Notes;
        // Give it the notes.
        self.refresh_tags(cx);
        // Put the cursor in its search box.
        self.focus_editor(window, cx);
    }

    /// Shows everyone in the story in place of the open scene.
    fn open_characters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If something isn't safe yet, stay here.
        if !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // Close any menu.
        self.cancel(window, cx);
        // Show the page.
        self.shown = Shown::Characters;
        // Put everyone on it.
        self.characters.update(cx, |page, cx| {
            // Read them again,
            page.show(window, cx);
            // and put the cursor in the search box.
            page.focus(window, cx);
        });
        // Ask for this to be drawn again.
        cx.notify();
    }

    // The page about the characters has news.
    fn characters_news(
        // The page, which we may change.
        &mut self,
        // What it is.
        event: &CharactersEvent,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // See what happened:
        match event {
            // the writer wants a new one,
            CharactersEvent::New => match self.project.make_characters_folder() {
                // so with a folder, open an empty profile,
                Ok(folder) => self
                    // on that page,
                    .characters
                    // like this.
                    .update(cx, |page, cx| page.start_new(folder, window, cx)),
                // and without one, say why.
                Err(problem) => self.notice = Some(problem),
            },
            // the writer likes another way to see them,
            CharactersEvent::ListChosen(list) => {
                // so remember that. If it can't be saved:
                if let Err(problem) = self.project.set_characters_as_list(*list) {
                    // say why.
                    self.notice = Some(problem);
                }
            }
            // someone was deleted, so offer Undo,
            CharactersEvent::Deleted(deleted) => self.character_deleted(deleted, cx),
            // or there is a message, or an old one can go.
            CharactersEvent::Notice(notice) => self.notice = notice.clone(),
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// Gets ready to leave the character that is open, if there is one. Returns
    /// false if they aren't safe yet.
    pub(crate) fn leave_characters(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // The page about them knows how.
        self.characters
            // so let it do that.
            .update(cx, |page, cx| page.leave(window, cx))
    }

    /// Shows a scene in place of another page. False if it couldn't be opened.
    fn go_to_scene(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Remember what was shown.
        let before = std::mem::replace(&mut self.shown, Shown::Scene);
        // If it isn't the open scene:
        if index != self.current {
            // open it.
            self.show_scene(index, window, cx);
        }
        // See if that worked.
        let there = index == self.current;
        // If it didn't:
        if !there {
            // stay on the page we were on.
            self.shown = before;
        }
        // Put the cursor where it belongs.
        self.focus_editor(window, cx);
        // Ask for this to be drawn again.
        cx.notify();
        // Say whether it worked.
        there
    }

    // Opens a note's scene, with the cursor in the note.
    fn go_to_note(&mut self, note: &Note, window: &mut Window, cx: &mut Context<Self>) {
        // If the open scene isn't safe yet, stay here.
        if !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // Find the scene. If it is gone, or it can't be opened, stay here.
        let index = self.project.position(&note.scene);
        // Try to go there.
        if !index.is_some_and(|index| self.go_to_scene(index, window, cx)) {
            // Stop here.
            return;
        }
        // If the panel is closed, open it. If that can't be saved:
        if !self.project.panel_open()
            // This is what went wrong.
            && let Err(problem) = self.project.set_panel_open(true)
        {
            // Show the writer.
            self.notice = Some(problem);
        }
        // Go to the note in the panel.
        self.scene.panel.update(cx, |panel, cx| {
            // This is how to do that.
            panel.go_to_note(note.index, &note.text, window, cx)
        });
    }

    // Puts the cursor in the story.
    pub(crate) fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        // If the characters are shown instead, their page takes the cursor.
        if self.shown == Shown::Characters {
            // Let it decide where,
            self.characters
                // like this,
                .update(cx, |page, cx| page.focus(window, cx));
            // and stop here.
            return;
        }
        // If the notes are shown instead, the cursor goes to their search box.
        if self.shown == Shown::Notes {
            // Put it there,
            self.book_notes
                // This is how to do that.
                .update(cx, |notes, cx| notes.focus(window, cx));
            // and stop here.
            return;
        }
        // In the open scene,
        self.scene
            // take what holds the keyboard for the story,
            .editor
            // which the box can hand over,
            .focus_handle(cx)
            // and give it the keyboard.
            .focus(window, cx);
    }

    // Something was typed, so it has to be saved.
    fn changed(&mut self, cx: &mut Context<Self>) {
        // Remember that there is something to save.
        self.unsaved = true;
        // Save in a moment.
        self.save_soon(SAVE_EVERY, cx);
    }

    /// Saves in the background, so that typing never waits for the disk.
    /// Changes made while a save is waiting are included in it.
    fn save_soon(&mut self, wait: Duration, cx: &mut Context<Self>) {
        // If a save is waiting already:
        if self.saving.is_some() {
            // Stop here.
            return;
        }
        // Start a job beside everything else:
        self.saving = Some(cx.spawn(async move |page, cx| {
            // Wait a little.
            cx.background_executor().timer(wait).await;
            // Then take what we need from the page:
            let Ok((file, text, notes_file, notes, revision)) = page.update(cx, |page, cx| {
                // What we take now counts as saved.
                page.unsaved = false;
                // Give this save the next number.
                page.revision += 1;
                // Look at the open scene.
                let scene = &page.scene;
                (
                    // Take the story's file,
                    scene.file.clone(),
                    // the story as it is now,
                    scene.editor.read(cx).story().text().to_string(),
                    // the notes' file,
                    scene.notes_file.clone(),
                    // the notes, if they have changed,
                    scene.panel.read(cx).to_save(cx),
                    // and this save's number.
                    page.revision,
                )
            }) else {
                // If the page is gone by now:
                // Stop here.
                return;
            };
            // Do the slow part away from the screen, so typing stays smooth:
            let (result, stats) = cx
                // start a job in the background,
                .background_spawn(async move {
                    // save it and the notes,
                    let result = save_both(&file, &text, &notes_file, notes, revision);
                    // and count what is in it.
                    (result, Stats::of(&text))
                })
                // Wait until that is done.
                .await;
            // Then, if the page is still there:
            let _ = page.update(cx, |page, cx| {
                // No save is running any more.
                page.saving = None;
                // Look at how it went. If it failed:
                if !page.after_save(result, stats, cx) {
                    // try again a little later.
                    page.save_soon(TRY_AGAIN_AFTER, cx);
                } else if page.unsaved {
                    // If more was typed in the meantime:
                    // save that too.
                    page.save_soon(SAVE_EVERY, cx);
                }
            });
        }));
    }

    /// Gets ready to leave the scene. Returns false if it isn't safe to yet.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Use the names being typed, and save. All of it has to work.
        self.leave_characters(window, cx) && self.rename(window, cx) && self.save_now(cx)
    }

    /// Saves straight away. Returns false if the words aren't safe yet.
    pub fn save_now(&mut self, cx: &mut Context<Self>) -> bool {
        // Save the open character too, if there is one.
        let characters_saved = self.characters.update(cx, |page, cx| page.save_now(cx));
        // Forget any save that is waiting, as we do it now.
        self.saving = None;
        // Give this save the next number.
        self.revision += 1;
        // Take the story.
        let text = self.scene.editor.read(cx).story().text().to_string();
        // Take the notes, if they have changed.
        let notes = self.scene.panel.read(cx).to_save(cx);
        // Take both files.
        let (file, notes_file) = (&self.scene.file, &self.scene.notes_file);
        // Save them.
        let result = save_both(file, &text, notes_file, notes, self.revision);
        // Nothing is left to save.
        self.unsaved = false;
        // Look at how it went.
        let saved = self.after_save(result, Stats::of(&text), cx);
        // If it failed:
        if !saved {
            // try again a little later.
            self.save_soon(TRY_AGAIN_AFTER, cx);
        }
        // Say whether it is all safe.
        saved && characters_saved
    }

    // Looks at how a save went, and says whether it worked.
    fn after_save(
        // This object, which we may change.
        &mut self,
        // How it went.
        result: store::Result<()>,
        // The counts for what was saved.
        stats: Stats,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // The answer is yes or no.
    ) -> bool {
        // Ask for this to be drawn again.
        cx.notify();
        // If something went wrong:
        if let Err(problem) = result {
            // Tell the writer:
            self.notice = Some(format!(
                // what it was, and that the words aren't lost.
                "{problem}. Your words are still here. Trying again."
            ));
            // Remember that it failed.
            self.save_failed = true;
            // Stop here and answer no.
            return false;
        }
        // If the save before this one failed:
        if self.save_failed {
            // it is all right again now,
            self.save_failed = false;
            // so take the message away.
            self.notice = None;
        }
        // See which file was written.
        let path = self.scene.file().path().to_path_buf();
        // If it isn't the scene's own file:
        if path != self.project.full_path(&self.project.scenes[self.current]) {
            // it was saved as a copy, so go on there.
            self.moved_to_copy(&path);
        }
        // Remember how many words the scene has.
        self.project.scenes[self.current].words = stats.words;
        // Keep the new counts.
        self.stats = stats;
        // Bring the numbers and tags up to date.
        self.show_progress(cx);

        // See which notes file was written.
        let notes_path = self.scene.notes_file().path().to_path_buf();
        // If it isn't the one we expected:
        if notes_path != self.scene.notes_path {
            // Remember where the notes are now.
            self.scene.notes_path = notes_path;
            // Tell the writer:
            self.notice = Some(
                // what happened, and where to look.
                "Another app changed this scene's notes. Both versions are in the Scene notes folder."
                    // (Turn the words into a text of our own.)
                    .into(),
            );
        }
        // Wait for a pause, so typing never waits for this.
        if !self.unsaved
            // Save the project's goals. If that fails:
            && let Err(problem) = self.project.save_goals()
        {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
        // Answer yes.
        true
    }

    /// Another app changed the scene, so ours was saved beside it.
    fn moved_to_copy(&mut self, path: &Path) {
        // Look for the project's files again, as there is a new one.
        self.project.rescan();
        // Take the list of scenes.
        let scenes = &self.project.scenes;
        // Look in it
        if let Some(i) = scenes
            // Go through them one at a time.
            .iter()
            // for the copy.
            .position(|scene| self.project.full_path(scene) == path)
        {
            // That is the open scene now.
            self.current = i;
        }
        // Carry on in the copy next time too. The words are already safe, so
        // failing to remember this isn't worth another message.
        let _ = self.project.remember_scene(self.current);
        // Give the copy its own notes.
        self.copy_notes();
        // The name at the top has to change.
        self.name_is_old = true;
        // Tell the writer:
        self.notice = Some(
            // what happened, and that nothing is lost.
            "Another app changed this scene. Its version is untouched, and yours is now in a copy."
                // (Turn the words into a text of our own.)
                .into(),
        );
    }

    /// The copy of a scene starts with the same notes.
    fn copy_notes(&mut self) {
        // Work out where the copy's notes go.
        let new = self.project.notes_path(&self.project.scenes[self.current]);
        // Copy them. If that worked:
        if store::copy_notes(&self.scene.notes_path, &new).is_ok() {
            // save there from now on,
            self.scene.notes_file().moved_to(new.clone());
            // and remember the place.
            self.scene.notes_path = new;
        }
    }

    // Opens another scene.
    pub(crate) fn show_scene(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Try to read it:
        match Files::read(&self.project, &self.project.scenes[index]) {
            // If it worked:
            Ok(files) => {
                // Count what is in it.
                self.stats = Stats::of(&files.text);
                // Remember how many words it has.
                self.project.scenes[index].words = self.stats.words;
                // See if typewriter mode is on.
                let typewriter = self.project.typewriter();
                // Make its boxes.
                self.scene = OpenScene::new(files, typewriter, self.markdown, window, cx);
                // Take its story, and whether words are being looked for.
                let (editor, finding) = (self.scene.editor.clone(), self.finding);
                // Look for them in this scene too.
                self.find_bar
                    // It looks in the new story.
                    .update(cx, |bar, cx| bar.show_editor(editor, finding, window, cx));
                // This is the open scene now.
                self.current = index;
                // Write that down, and say so if it fails.
                self.notice = self.project.remember_scene(index).err();
                // Gather the numbers to show.
                let numbers = numbers(&self.project, self.stats);
                // Take the scene's goal.
                let goal = self.scene.panel.read(cx).goal();
                // In the stats and goals:
                self.progress.update(cx, |progress, cx| {
                    // show both.
                    progress.show_scene(numbers, goal, window, cx)
                });
                // Bring the tags up to date.
                self.refresh_tags(cx);
            }
            // If it failed, show the writer why.
            Err(problem) => self.notice = Some(problem),
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Goes to the scene that was clicked.
    pub(crate) fn choose_scene(
        // This object, which we may change.
        &mut self,
        // Which one, counting from 0.
        index: usize,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // If something else is shown, and the open scene is safe:
        if (index != self.current || self.shown != Shown::Scene) && self.leave(window, cx) {
            // show the chosen one.
            self.go_to_scene(index, window, cx);
        }
    }

    // Adds a scene or a chapter.
    fn add(
        // This object, which we may change.
        &mut self,
        // How to make it.
        make: impl FnOnce(&mut OpenProject, &str) -> store::Result<usize>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // If the words cannot be saved yet:
        if !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // Take the chapter we are in.
        let chapter = self.project.scenes[self.current].chapter().to_string();
        // Try to make the new scene:
        match make(&mut self.project, &chapter) {
            // If it worked:
            Ok(index) => {
                // See which chapter it is in.
                let chapter = self.project.scenes[index].chapter().to_string();
                // Unfold that chapter.
                self.folded.remove(&chapter);
                // A new scene has no tags, so it would be hidden.
                self.shown_tag = None;
                // Leave any other page.
                self.shown = Shown::Scene;
                // Open the new scene.
                self.show_scene(index, window, cx);
            }
            // If it failed:
            Err(problem) => {
                // Show the writer what went wrong.
                self.notice = Some(problem);
                // Ask for this to be drawn again.
                cx.notify();
            }
        }
    }

    // Adds a scene to this chapter.
    pub fn add_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Make it in the chapter we are in.
        self.add(|project, chapter| project.add_scene(chapter), window, cx);
    }

    // Adds a chapter.
    fn add_chapter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Make it at the end.
        self.add(|project, _| project.add_chapter(), window, cx);
    }

    // Puts the right name at the top, if it has changed.
    fn refresh_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // See if it has changed, and note that we have seen it:
        if std::mem::take(&mut self.name_is_old) {
            // Take the scene's name.
            let name = self.project.scenes[self.current].name().to_string();
            // In the open scene,
            self.scene
                // in the box for the name,
                .name
                // write it.
                .update(cx, |field, cx| field.set_value(name, window, cx));
        }
    }

    /// Gives the scene the name typed at the top. False if it couldn't.
    fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Make sure that the name in the box is the right one.
        self.refresh_name(window, cx);
        // Read what is in the box.
        let typed = self.scene.name.read(cx).value();
        // Take the name the scene has now.
        let old = self.project.scenes[self.current].name().to_string();
        // If they are the same:
        if typed.trim() == old {
            // Stop here and answer yes.
            return true;
        }
        // Save the words first. If that fails:
        if !self.save_now(cx) {
            // Stop here and answer no.
            return false;
        }
        // If saving moved us to a copy, the typed name was for the other file:
        if self.name_is_old {
            // That save made a copy. Keep its name, which says what happened.
            self.refresh_name(window, cx);
            // Stop here and answer yes.
            return true;
        }
        // Ask for this to be drawn again.
        cx.notify();
        // Take a note of which file is open.
        let file = self.open_file();
        // Try to rename the scene:
        match self.project.rename_scene(self.current, &typed) {
            // If it worked:
            Ok(()) => {
                // Find the scene again under its new name.
                self.find_open_scene(file);
                // Take away any old message.
                self.notice = None;
                // Answer yes.
                true
            }
            // If it failed:
            Err(problem) => {
                // Show the writer what went wrong.
                self.notice = Some(problem);
                // In the open scene,
                self.scene
                    // in the box for the name,
                    .name
                    // put the old name back.
                    .update(cx, |name, cx| name.set_value(old, window, cx));
                // Answer no.
                false
            }
        }
    }

    /// The open scene as it is now, to pass to `find_open_scene` after a change.
    pub(crate) fn open_file(&self) -> OpenFile {
        // Take the open scene.
        let scene = &self.project.scenes[self.current];
        // Hand back:
        OpenFile {
            // where its file is,
            path: self.project.full_path(scene),
            // and where its notes are.
            notes: self.project.notes_path(scene),
        }
    }

    /// Scenes were moved or renamed. Finds the open one again, so that it goes
    /// on being saved in the right place.
    pub(crate) fn find_open_scene(&mut self, old: OpenFile) {
        // The project follows the open scene when its path changes.
        let Some(index) = self.project.remembered() else {
            // Stop here.
            return;
        };
        // That is its place now.
        self.current = index;
        // Take the scene.
        let scene = &self.project.scenes[index];
        // Work out where these are now:
        let (path, notes) = (
            // its file,
            self.project.full_path(scene),
            // and its notes.
            self.project.notes_path(scene),
        );
        // If the file has moved:
        if path != old.path {
            // save it there from now on.
            self.scene.file().moved_to(path);
        }
        // Notes that were saved as a copy stay where they are.
        if notes != old.notes && self.scene.notes_path == old.notes {
            // save them at the new place from now on,
            self.scene.notes_file().moved_to(notes.clone());
            // and remember the place.
            self.scene.notes_path = notes;
        }
    }

    // Lets the rest of the app use the box for the story.
    pub(crate) fn editor(&self) -> &Entity<Editor> {
        // It belongs to the open scene.
        &self.scene.editor
    }

    // Lets the rest of the app use the box for the name.
    pub(crate) fn name(&self) -> &Entity<InputState> {
        // It belongs to the open scene.
        &self.scene.name
    }

    /// Opens the bar for finding words, or goes back to it.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If the characters are shown, look for one of them instead.
        if self.shown == Shown::Characters {
            // Go to their search box,
            self.characters
                // like this,
                .update(cx, |page, cx| page.start_search(window, cx));
            // and stop here.
            return;
        }
        // If the notes are shown, look for words in them instead.
        if self.shown == Shown::Notes {
            // Go to their search box,
            self.book_notes
                // This is how to do that.
                .update(cx, |notes, cx| notes.start_search(window, cx));
            // and stop here.
            return;
        }
        // Close any menu.
        self.cancel(window, cx);
        // Take the story,
        let editor = self.scene.editor.read(cx);
        // and see if the writer is in it.
        let writing = editor.focus_handle(cx).is_focused(window) || !self.finding;
        // Take what is selected there.
        let selected = editor.story().selection();
        // Look for it, if it is a few words on one line.
        let words = (writing && !selected.is_empty() && selected.start.line == selected.end.line)
            // Take those words.
            .then(|| editor.story().words(selected));
        // The bar is open now.
        self.finding = true;
        // Get it ready.
        self.find_bar
            // It gets the keyboard.
            .update(cx, |bar, cx| bar.open(words, window, cx));
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// Goes to the next place with the words, or back. Opens the bar if it's closed.
    pub fn find_next(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The other pages have no next place to go to.
        if self.shown != Shown::Scene {
            // Stop here.
            return;
        }
        // If the bar is closed:
        if !self.finding {
            // It is open now.
            self.finding = true;
            // Look for what was looked for last time.
            self.find_bar
                // It keeps the words it has.
                .update(cx, |bar, cx| bar.open(None, window, cx));
            // Start from the cursor.
            self.scene
                // Take the story,
                .editor
                // and tell it.
                .update(cx, |editor, _| editor.look_from_cursor(back));
        }
        // Go there.
        self.find_bar.update(cx, |bar, cx| bar.go(back, cx));
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Closes the bar and goes back to the story.
    fn stop_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // It is closed now.
        self.finding = false;
        // If the writer is already in the story, the cursor stays where it is.
        let away = !self.scene.editor.focus_handle(cx).is_focused(window);
        // Otherwise it goes to what was found.
        self.scene
            // Take the story,
            .editor
            // and tell it to stop looking.
            .update(cx, |editor, cx| editor.stop_search(away, window, cx));
        // Put the keyboard in the story.
        self.focus_editor(window, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// Whether the Markdown symbols are shown.
    pub fn markdown_on(&self) -> bool {
        // Hand over the answer.
        self.markdown
    }

    /// Shows or hides the Markdown symbols. The other scenes follow when they open.
    pub fn toggle_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Take the opposite of what it is now.
        self.markdown = !self.markdown;
        // Close any open menu.
        self.cancel(window, cx);
        // Keep the choice for the box.
        let on = self.markdown;
        // Take another handle on the box.
        let editor = self.scene.editor.clone();
        // Show or hide them there.
        editor.update(cx, |editor, cx| editor.show_symbols(on, window, cx));
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
    }

    // Opens or closes the panel on the right.
    fn toggle_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Take the opposite of what it is now.
        let open = !self.project.panel_open();
        // Save the choice. If that fails:
        if let Err(problem) = self.project.set_panel_open(open) {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Opens or closes the list of scenes on the left.
    fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Close any menu that belongs to it.
        self.cancel(window, cx);
        // Take the opposite of what it is now.
        let open = !self.project.sidebar_open();
        // Save the choice. If that fails:
        if let Err(problem) = self.project.set_sidebar_open(open) {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// How much room there is for the panels and the writing.
    fn space(window: &Window) -> f32 {
        // It is the window's width, without the 12 points at both sides.
        f32::from(window.viewport_size().width) - 24.
    }

    /// How wide the panels are drawn. One that isn't shown is `None`.
    fn widths(&self, window: &Window) -> (Option<f32>, Option<f32>) {
        // See if the list of scenes is open.
        let left = self.project.sidebar_open();
        // The panel is about one scene, so it isn't beside the other pages.
        let right = self.project.panel_open() && self.shown == Shown::Scene;
        // Take the widths that the writer wants,
        let left = left.then(|| self.project.width(Side::Left));
        // for both of them,
        let right = right.then(|| self.project.width(Side::Right));
        // and make them fit.
        widths::fit(Self::space(window), left, right)
    }

    // The mouse went down on a panel's edge.
    fn start_resizing(
        // The page, which we may change.
        &mut self,
        // Which panel it is.
        side: Side,
        // Where, and how many times.
        event: &MouseDownEvent,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back nothing.
    ) {
        // Leave the keyboard where it is,
        window.prevent_default();
        // and keep the click to ourselves.
        cx.stop_propagation();
        // Ask for this to be drawn again.
        cx.notify();
        // If it is a double-click:
        if event.click_count == 2 {
            // go back to the usual width,
            self.project.set_width(side, None);
            // save that,
            self.save_widths();
            // and stop here.
            return;
        }
        // See how wide both are now.
        let (left, right) = self.widths(window);
        // Take the right one of the two.
        let width = match side {
            // This is the list of scenes,
            Side::Left => left,
            // and this the panel.
            Side::Right => right,
        };
        // Remember where we started:
        self.resizing = width.map(|width| Resizing {
            // with this panel,
            side,
            // here,
            from: event.position.x,
            // when it was this wide.
            width,
            // Nothing has changed yet.
            moved: false,
        });
    }

    // The mouse moved while it holds an edge.
    fn resize(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        // If the button isn't down any more, we missed the end of it.
        if event.pressed_button != Some(MouseButton::Left) {
            // End it now,
            self.stop_resizing(cx);
            // and stop here.
            return;
        }
        // See how wide both are now.
        let (left, right) = self.widths(window);
        // If no edge is held, there is nothing to do.
        let Some(resizing) = &mut self.resizing else {
            // Stop here.
            return;
        };
        // See how far the mouse is from where it started.
        let by = f32::from(event.position.x - resizing.from);
        // Work out the new width:
        let (wanted, other) = match resizing.side {
            // moving right makes the list of scenes wider,
            Side::Left => (resizing.width + by, right),
            // and the panel narrower.
            Side::Right => (resizing.width - by, left),
        };
        // Keep to the limits.
        let width = widths::dragged(resizing.side, wanted, Self::space(window), other);
        // If it hasn't moved at all yet, wait until it does.
        if by == 0. && !resizing.moved {
            // Stop here.
            return;
        }
        // There is something to save now.
        resizing.moved = true;
        // Keep the new width.
        self.project.set_width(resizing.side, Some(width));
        // Ask for this to be drawn again.
        cx.notify();
    }

    // The mouse let go of the edge.
    fn stop_resizing(&mut self, cx: &mut Context<Self>) {
        // If it was moved:
        if self.resizing.take().is_some_and(|resizing| resizing.moved) {
            // remember the new width.
            self.save_widths();
        }
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Saves how wide the panels are.
    fn save_widths(&mut self) {
        // Try it. If that fails:
        if let Err(problem) = self.project.write_settings() {
            // Show the writer what went wrong.
            self.notice = Some(problem);
        }
    }

    /// The edge of a panel, to drag. It shows a line when the mouse is over it.
    fn edge(&self, side: Side, width: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // See if this one is being dragged.
        let held = matches!(&self.resizing, Some(resizing) if resizing.side == side);
        // Work out how far it is from its side of the window, without half its own width.
        let away = px(12. + width - 5.);
        // Pick a name for it.
        let id = match side {
            // This is the list of scenes,
            Side::Left => "sidebar-edge",
            // and this the panel.
            Side::Right => "panel-edge",
        };
        // Start a box.
        div()
            // Give it that name.
            .id(id)
            // Let our tests find it.
            .test_support()
            // Let the line know when the mouse is over it.
            .group("edge")
            // Keep the mouse away from what is behind it.
            .occlude()
            // Place it ourselves,
            .absolute()
            // from the top
            .top_0()
            // to the bottom of the panel.
            .bottom(px(12.))
            // Measure from its own side:
            .map(|edge| match side {
                // the left,
                Side::Left => edge.left(away),
                // or the right.
                Side::Right => edge.right(away),
            })
            // Make it wide enough to catch easily.
            .w(px(10.))
            // Lay its contents out in a line,
            .flex()
            // in the middle.
            .justify_center()
            // Show the pointer for making things wider.
            .cursor(CursorStyle::ResizeLeftRight)
            // Put the line in it:
            .child(
                // Start a box.
                div()
                    // Make it 2 points wide,
                    .w(px(2.))
                    // and as tall as the panel.
                    .h_full()
                    // Fill it with a strong colour.
                    .bg(color(TYPING))
                    // Hide it, unless it is being dragged
                    .opacity(if held { 1. } else { 0. })
                    // or the mouse is over it.
                    .group_hover("edge", |line| line.opacity(1.)),
            )
            // When the mouse goes down on it, start dragging.
            .on_mouse_down(
                // This is for the left button.
                MouseButton::Left,
                // This is how to do that.
                cx.listener(move |page, event, window, cx| {
                    // Say which side it is.
                    page.start_resizing(side, event, window, cx)
                }),
            )
    }

    /// Covers the window while an edge is dragged, and follows the mouse.
    fn resizing_cover(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // If nothing is being dragged, there is nothing to draw.
        self.resizing.as_ref()?;
        // Take a handle on this page.
        let page = cx.entity();
        // Listen to the whole window, as the mouse may even leave it:
        let follow = move |_, _, window: &mut Window, _: &mut App| {
            // take another handle, for when the mouse moves.
            let moving = page.clone();
            // When it does:
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                // each move comes by twice, so only use it once,
                if phase == DispatchPhase::Capture {
                    // and move the edge.
                    moving.update(cx, |page, cx| page.resize(event, window, cx));
                }
            });
            // When the button comes up:
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                // this comes by twice as well,
                if phase == DispatchPhase::Capture {
                    // and ends the dragging.
                    page.update(cx, |page, cx| page.stop_resizing(cx));
                }
            });
        };
        // Draw it:
        Some(
            // Start a box.
            div()
                // Keep the mouse away from what is behind it.
                .occlude()
                // Put it on top of the rest,
                .absolute()
                // and cover the whole window.
                .inset_0()
                // Keep showing the pointer for making things wider.
                .cursor(CursorStyle::ResizeLeftRight)
                // This listens, and draws nothing.
                .child(canvas(|_, _, _| (), follow).size_full()),
        )
    }

    // Draws the list of scenes on the left.
    fn sidebar(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Start with a box for the list.
        let mut list = div()
            // Name it “scenes”.
            .id("scenes")
            // Let it take up the free space.
            .flex_1()
            // Let it shrink in height if it has to.
            .min_h_0()
            // Let it scroll up and down.
            .overflow_y_scroll()
            // Leave 8 points inside it, on the left and right.
            .px(px(8.))
            // Leave 4 points inside it, at the top.
            .pt(px(4.))
            // When a scene is dropped on the list:
            .on_drop(cx.listener(|page, dragged: &Dragged, window, cx| {
                // put it where the line is.
                page.drop_scene(dragged, window, cx)
            }));
        // For each chapter, with its scenes:
        for (chapter, scenes) in self.project.chapters() {
            // Choose which scenes to show:
            let scenes = match &self.shown_tag {
                // if a tag is chosen,
                Some(tag) => {
                    // look for it on each scene,
                    let has = |&i: &usize| tags::has(&self.project.scenes[i].tags, tag);
                    // and keep only the ones that have it,
                    scenes.into_iter().filter(has).collect()
                }
                // and otherwise show them all.
                None => scenes,
            };
            // If there are none:
            if scenes.is_empty() {
                // leave the chapter out.
                continue;
            }
            // See if it is folded. While a tag is chosen, nothing is.
            let folded = self.folded.contains(chapter) && self.shown_tag.is_none();
            // Add a row for the chapter.
            list = list.child(self.chapter_row(chapter, &scenes, folded, cx));
            // If it isn't folded:
            if !folded {
                // For each scene in it:
                for (i, &index) in scenes.iter().enumerate() {
                    // See which scene comes after it.
                    let next = scenes.get(i + 1).copied();
                    // Add a row for the scene.
                    list = list.child(self.scene_row(index, next, cx));
                }
            }
        }
        // Start a box.
        div()
            // Make it as wide as the writer wants.
            .w(px(width))
            // Never squash or stretch it.
            .flex_none()
            // Make it as tall as it can be.
            .h_full()
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Fill it with the panel colour.
            .bg(color(CARD))
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Leave 16 points of space on the left and right.
                    .mx(px(16.))
                    // Leave 12 points inside it, at the top.
                    .pt(px(12.))
                    // Leave 6 points inside it, at the bottom.
                    .pb(px(6.))
                    // Lay its contents out in a line.
                    .flex()
                    // Line them up along the middle.
                    .items_center()
                    // Leave 10 points between them.
                    .gap(px(10.))
                    // Draw a thin line under it.
                    .border_b_1()
                    // Make that line the line colour.
                    .border_color(color(LINE))
                    // Put the “files” picture in it.
                    .child(icon("icons/files.svg"))
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Let it take up the free space.
                            .flex_1()
                            // Make the text 18 points in size.
                            .text_size(px(18.))
                            // Make the text bold.
                            .font_weight(FontWeight::BOLD)
                            // Write “Scenes” in it.
                            .child("Scenes"),
                    )
                    // If there are any tags:
                    .when(!self.all_tags().is_empty(), |row| {
                        // Add the button for them.
                        row.child(
                            // Start a box.
                            div()
                                // Name it “all-tags”.
                                .id("all-tags")
                                // Let our tests find it.
                                .test_support()
                                // Leave 4 points inside it, on every side.
                                .p(px(4.))
                                // Let it stick out by 8 points to its right.
                                .mr(px(-8.))
                                // Round its corners by 6 points.
                                .rounded(px(6.))
                                // Show the hand pointer over it.
                                .cursor_pointer()
                                // Fill it with grey while the list of tags is open.
                                .when(self.listing_tags, |button| button.bg(color(SELECTED)))
                                // Fill it with the pointed-at colour while the mouse is over it.
                                .hover(|style| style.bg(color(HOVER)))
                                // Put a tag picture in it.
                                .child(icon("icons/tag.svg").size(px(20.)))
                                // When it is clicked:
                                .on_click(cx.listener(|page, _, window, cx| {
                                    // Open the list of tags.
                                    page.listing_tags = true;
                                    // Put the cursor back in the story.
                                    page.focus_editor(window, cx);
                                    // Ask for this to be drawn again.
                                    cx.notify();
                                })),
                        )
                    })
                    // Put this inside it:
                    .child(
                        // Start a box.
                        div()
                            // Name it “add-scene”.
                            .id("add-scene")
                            // Let our tests find it.
                            .test_support()
                            // Leave 3 points inside it, on every side.
                            .p(px(3.))
                            // Let it stick out by 3 points to its right.
                            .mr(px(-3.))
                            // Round its corners by 6 points.
                            .rounded(px(6.))
                            // Show the hand pointer over it.
                            .cursor_pointer()
                            // Fill it with the pointed-at colour while the mouse is over it.
                            .hover(|style| style.bg(color(HOVER)))
                            // Put the “plus” picture in it.
                            .child(icon("icons/plus.svg"))
                            // When the + is clicked,
                            .on_click(
                                // add a scene.
                                cx.listener(|page, _, window, cx| page.add_scene(window, cx)),
                            ),
                    ),
            )
            // If a tag is chosen, say which one.
            .children(self.shown_tag_row(cx))
            // Put the list under it.
            .child(list)
            // Put this inside it:
            .child(
                // At the bottom, the button for a new chapter.
                sidebar_row("add-chapter")
                    // Leave 8 points of space on the left and right.
                    .mx(px(8.))
                    // Leave 8 points of space below it.
                    .mb(px(8.))
                    // Leave 8 points between them.
                    .gap(px(8.))
                    // Make the text or picture the quiet colour.
                    .text_color(color(TEXT_MUTED))
                    // Put this inside it:
                    .child(
                        // A small +,
                        icon("icons/plus.svg")
                            // Make it 18 points wide and tall.
                            .size(px(18.))
                            // Make the text or picture the quiet colour.
                            .text_color(color(TEXT_MUTED)),
                    )
                    // Write “New chapter” in it.
                    .child("New chapter")
                    // Clicking it adds a chapter.
                    .on_click(cx.listener(|page, _, window, cx| page.add_chapter(window, cx))),
            )
            // Put the other pages at the bottom.
            .child(self.page_rows(cx))
    }

    // Draws the rows that open the other pages, with how much is on them.
    fn page_rows(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Count every scene's notes.
        let notes: usize = self.project.scenes.iter().map(|s| s.notes.len()).sum();
        // Count the characters.
        let characters = self.characters.read(cx).count();
        // Start a box.
        div()
            // Leave 16 points around the line at both sides.
            .mx(px(16.))
            // Leave 8 points above the rows,
            .pt(px(8.))
            // and 4 under them.
            .pb(px(4.))
            // Draw a thin line above them,
            .border_t_1()
            // in our line colour.
            .border_color(color(LINE))
            // Put the characters first,
            .child(
                // in a row of their own.
                page_row(
                    // This is its name for our tests,
                    "characters",
                    // its picture,
                    "icons/users.svg",
                    // its words,
                    "Characters",
                    // and its number.
                    characters,
                    // It stands out if the page is shown.
                    self.shown == Shown::Characters,
                )
                // When it is clicked, show the page.
                .on_click(cx.listener(|page, _, window, cx| page.open_characters(window, cx))),
            )
            // and then the notes,
            .child(
                // in the same way.
                page_row(
                    // This is its name for our tests,
                    "book-notes",
                    // its picture,
                    "icons/sticky-note.svg",
                    // its words,
                    "Book notes",
                    // and its number.
                    notes,
                    // It stands out if the page is shown.
                    self.shown == Shown::Notes,
                )
                // When it is clicked, show the page.
                .on_click(cx.listener(|page, _, window, cx| page.open_book_notes(window, cx))),
            )
    }

    /// Says which tag the list is showing. Clicking it shows every scene.
    fn shown_tag_row(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // Take the chosen tag, or draw nothing if there isn't one.
        let tag = self.shown_tag.clone()?;
        // A way to see if a scene has it.
        let has = |scene: &&Scene| tags::has(&scene.tags, &tag);
        // Count the scenes that do.
        let count = self.project.scenes.iter().filter(has).count();
        // Choose “scene” or “scenes”.
        let scenes = if count == 1 { "scene" } else { "scenes" };
        // Draw the row:
        Some(
            // Start a box.
            div()
                // Leave 16 points of space on the left and right.
                .mx(px(16.))
                // Leave 10 points of space above it.
                .mt(px(10.))
                // Leave 4 points of space below it.
                .mb(px(4.))
                // Lay its contents out in a line.
                .flex()
                // Line them up along the middle.
                .items_center()
                // Push them to opposite ends.
                .justify_between()
                // Leave 8 points between them.
                .gap(px(8.))
                // Put this inside it:
                .child(
                    // The tag, in its bright colours.
                    pill("shown-tag", true)
                        // Let it shrink in width if it has to.
                        .min_w_0()
                        // Leave 6 points between them.
                        .gap(px(6.))
                        // Write the tag in it, cut short if it is long.
                        .child(div().truncate().child(tag.clone()))
                        // Put this inside it:
                        .child(
                            // A small ×,
                            icon("icons/x.svg")
                                // Make it 13 points wide and tall.
                                .size(px(13.))
                                // Make the text or picture the page colour.
                                .text_color(color(BACKGROUND)),
                        )
                        // When it is clicked,
                        .on_click(
                            // show every scene again.
                            cx.listener(move |page, _, window, cx| page.show_tag(&tag, window, cx)),
                        ),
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
                        // Write how many scenes there are.
                        .child(format!("{count} {scenes}")),
                ),
        )
    }

    /// Every tag in the project, to pick one from.
    fn tag_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        // If the list is closed:
        if !self.listing_tags {
            // draw nothing.
            return None;
        }
        // Take every tag, numbered.
        let rows = self.all_tags().into_iter().enumerate();
        // Draw a row for each one:
        let rows = rows.map(|(i, (tag, count))| {
            // See if it is the chosen one.
            let on = self.shown_tag.as_ref().is_some_and(|t| tags::same(t, &tag));
            // Write the tag and how many scenes have it.
            tag_row(("all-tags", i), tag.clone(), Some(count))
                // If it is chosen, fill it with grey.
                .when(on, |row| row.bg(color(SELECTED)))
                // Clicking it shows its scenes.
                .on_click(cx.listener(move |page, _, window, cx| page.show_tag(&tag, window, cx)))
        });
        // A click anywhere else closes the list.
        Some(
            // Start a box.
            div()
                // Name it “close-tags”.
                .id("close-tags")
                // Stop clicks reaching what is behind it.
                .occlude()
                // Place it freely, on top of the rest.
                .absolute()
                // Stretch it over the whole area.
                .inset_0()
                // When the mouse is pressed
                .on_mouse_down(
                    // with the left button,
                    MouseButton::Left,
                    // anywhere outside the list:
                    cx.listener(|page, _, window, cx| {
                        // Close the list.
                        page.listing_tags = false;
                        // Leave the keyboard where it is.
                        window.prevent_default();
                        // Ask for this to be drawn again.
                        cx.notify();
                    }),
                )
                // Put this inside it:
                .child(
                    // The box for the list.
                    popup()
                        // Name it “tag-list”.
                        .id("tag-list")
                        // Place it freely, on top of the rest.
                        .absolute()
                        // Place it 52 points from the left edge.
                        .left(px(52.))
                        // Place it 92 points from the top edge.
                        .top(px(92.))
                        // Make it 184 points wide.
                        .w(px(184.))
                        // Never let it be taller than 420 points.
                        .max_h(px(420.))
                        // Let it scroll up and down.
                        .overflow_y_scroll()
                        // A click inside the list shouldn't close it:
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            // Leave the keyboard where it is.
                            window.prevent_default();
                            // Let nothing else react to this.
                            cx.stop_propagation();
                        })
                        // Put the rows in it.
                        .children(rows.collect::<Vec<_>>()),
                ),
        )
    }

    // Draws the row for a chapter.
    fn chapter_row(
        // This object, only to look at.
        &self,
        // The chapter.
        chapter: &str,
        // Which scenes to show in it.
        scenes: &[usize],
        // Whether it is folded.
        folded: bool,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back something to draw.
    ) -> impl IntoElement {
        // Add up the words in its scenes.
        let words: usize = scenes.iter().map(|&i| self.project.scenes[i].words).sum();
        // Choose which way the arrow points:
        let arrow = match folded {
            // to the right when it is folded,
            true => "icons/chevron-right.svg",
            // and down when it isn't.
            false => "icons/chevron-down.svg",
        };
        // Work out what to call it.
        let label = chapter_name(chapter);
        // Make a copy of its name to keep.
        let chapter = chapter.to_string();
        // This is what the menu will be about.
        let item = Item::Chapter(chapter.clone());
        // Dropping on a chapter puts the scene first, or last if it's folded.
        let first = scenes.first().filter(|_| !folded);
        // So a scene dropped here would land:
        let landing = Landing {
            // in this chapter,
            chapter: chapter.clone(),
            // before its first scene.
            before: first.map(|&i| self.project.scenes[i].path.clone()),
        };
        // See if one is being held over it right now.
        let lands_here = folded && self.lands(&landing, cx);
        // Start the row, named after the chapter.
        sidebar_row(SharedString::from(format!("chapter {chapter}")))
            // Leave 6 points between them.
            .gap(px(6.))
            // If a scene would land here, or its menu is open, fill it with grey.
            .when(lands_here || self.has_menu(&item), |row| {
                // with the pointed-at colour.
                row.bg(color(HOVER))
            })
            // When something is dragged,
            .on_drag_move(
                // look at where it is:
                cx.listener(move |page, event: &DragMoveEvent<Dragged>, _, cx| {
                    // If it is over this row:
                    if event.bounds.contains(&event.event.position) {
                        // See which scene it is.
                        let dragged = event.drag(cx).path.clone();
                        // Remember that it would land here.
                        page.drag_over(&dragged, landing.clone(), cx);
                    }
                }),
            )
            // Scenes outside any folder aren't a real chapter. While only some
            // scenes are shown, deleting a chapter could delete hidden ones.
            .when(!chapter.is_empty() && self.shown_tag.is_none(), |row| {
                // Keep a copy for the menu.
                let item = item.clone();
                // When the mouse is pressed
                row.on_mouse_down(
                    // with the right button,
                    MouseButton::Right,
                    // on this row:
                    cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                        // open the menu there.
                        page.open_menu(item.clone(), event.position, window, cx)
                    }),
                )
            })
            // Put the arrow first, in grey.
            .child(icon(arrow).size(px(20.)).text_color(color(TEXT_MUTED)))
            // Put this inside it:
            .child(
                // Then the name, or the box to change it.
                self.row_name(&item, label)
                    // Make the text fairly bold.
                    .font_weight(FontWeight::SEMIBOLD),
            )
            // While every scene is shown:
            .when(self.shown_tag.is_none(), |row| {
                // Put the number of words on the right.
                row.child(
                    // Start a box.
                    div()
                        // Make the text 14 points in size.
                        .text_size(px(14.))
                        // Make the text or picture the quiet colour.
                        .text_color(color(TEXT_MUTED))
                        // Write it with commas.
                        .child(with_commas(words as u32)),
                )
            })
            // When the row is clicked:
            .on_click(cx.listener(move |page, _, window, cx| {
                // Put the cursor back in the story.
                page.focus_editor(window, cx);
                // While only some scenes are shown:
                if page.shown_tag.is_some() {
                    // Stop here.
                    return;
                }
                // Unfold the chapter. If it wasn't folded:
                if !page.folded.remove(&chapter) {
                    // fold it.
                    page.folded.insert(chapter.clone());
                }
                // Ask for this to be drawn again.
                cx.notify();
            }))
    }

    /// Whether a scene being dragged would go here.
    fn lands(&self, here: &Landing, cx: &App) -> bool {
        // It would if one is being dragged, and this is the place we remember.
        cx.has_active_drag() && self.managing.landing.as_ref() == Some(here)
    }

    // Tells whether the right-click menu is open for this.
    fn has_menu(&self, item: &Item) -> bool {
        // See if there is a menu, and if it is about the same thing.
        matches!(&self.managing.menu, Some(menu) if menu.item == *item)
    }

    /// The name in a row, or a field to change it.
    fn row_name(&self, item: &Item, name: String) -> Div {
        // Start with the space for the name.
        let row = div().flex_1().min_w_0();
        // See if something is being renamed:
        match &self.managing.renaming {
            // if it is this one,
            Some(renaming) if renaming.item == *item => row
                // Let it stick out by 8 points to its left.
                .ml(px(-8.))
                // Round its corners by 6 points.
                .rounded(px(6.))
                // Fill it with the page colour.
                .bg(color(BACKGROUND))
                // Draw a thin line around it.
                .border_1()
                // Make that line the quiet colour.
                .border_color(color(TEXT_MUTED))
                // Put this inside it:
                .child(
                    // put the box in,
                    Input::new(&renaming.field)
                        // Leave out the toolkit's own box around it.
                        .appearance(false)
                        // Tell screen readers it is “New name”.
                        .aria_label("New name")
                        // Make it 30 points tall.
                        .h(px(30.))
                        // Leave 7 points inside it, on the left and right.
                        .px(px(7.))
                        // Make the text 16 points in size.
                        .text_size(px(16.)),
                ),
            // and if not, just write the name.
            _ => row.truncate().child(name),
        }
    }

    // Draws the row for a scene.
    fn scene_row(
        // This object, only to look at.
        &self,
        // Which one, counting from 0.
        index: usize,
        // The scene after it, if there is one.
        next: Option<usize>,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives back something to draw.
    ) -> impl IntoElement {
        // Take the scene.
        let scene = &self.project.scenes[index];
        // This is what the menu will be about.
        let item = Item::Scene(scene.path.clone());
        // This is what moves when it is dragged:
        let dragged = Dragged {
            // which scene it is,
            path: scene.path.clone(),
            // and its name.
            name: scene.name().into(),
        };
        // A way to describe a landing place:
        let landing = |before: Option<&Scene>| Landing {
            // in this chapter,
            chapter: scene.chapter().into(),
            // before a scene, or at the end.
            before: before.map(|scene| scene.path.clone()),
        };
        // The place above this row.
        let above = landing(Some(scene));
        // The place below it.
        let below = landing(next.map(|i| &self.project.scenes[i]));
        // See if a dragged scene would land above.
        let line_above = self.lands(&above, cx);
        // See if it would land below. Only the last row has to show that.
        let line_below = next.is_none() && self.lands(&below, cx);
        // See if this is the scene being dragged:
        let is_dragged =
            // something is, and it has this path.
            cx.has_active_drag() && self.managing.dragged.as_ref() == Some(&scene.path);
        // See if this scene is being renamed.
        let is_renaming = matches!(&self.managing.renaming, Some(r) if r.item == item);
        // See if this is the open scene.
        let open = index == self.current && self.shown == Shown::Scene;
        // The open one stands out, and the others are quiet.
        let colour = if open { TEXT } else { TEXT_MUTED };
        // Start the row, named after its number.
        sidebar_row(("scene", index))
            // Let things inside be placed from its corners.
            .relative()
            // While it is being dragged, fade it.
            .when(is_dragged, |row| row.opacity(0.4))
            // While its menu is open, fill it with grey.
            .when(self.has_menu(&item) && !open, |row| row.bg(color(HOVER)))
            // Draw the landing line above it if needed.
            .when(line_above, |row| row.child(landing_line().top(px(-3.))))
            // Draw the landing line below it if needed.
            .when(line_below, |row| row.child(landing_line().bottom(px(-3.))))
            // While renaming, dragging selects the text instead. While only some
            // scenes are shown, you couldn't see where it would really go.
            .when(!is_renaming && self.shown_tag.is_none(), |row| {
                // Let it be dragged, and show its name under the pointer.
                row.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            })
            // When something is dragged,
            .on_drag_move(
                // look at where it is:
                cx.listener(move |page, event: &DragMoveEvent<Dragged>, _, cx| {
                    // Take the pointer's place.
                    let pointer = event.event.position;
                    // If it is over this row:
                    if event.bounds.contains(&pointer) {
                        // See which scene is being dragged.
                        let dragged = event.drag(cx).path.clone();
                        // See if the pointer is in the top half.
                        let top_half = pointer.y < event.bounds.center().y;
                        // If so, it lands above, and otherwise below.
                        let landing = if top_half { &above } else { &below };
                        // Remember that.
                        page.drag_over(&dragged, landing.clone(), cx);
                    }
                }),
            )
            // When the right button is pressed:
            .on_mouse_down(MouseButton::Right, {
                // Keep a copy for the menu.
                let item = item.clone();
                // On that click,
                cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                    // open the menu there.
                    page.open_menu(item.clone(), event.position, window, cx)
                })
            })
            // Leave 32 points inside it, on the left.
            .pl(px(32.))
            // Leave 10 points between them.
            .gap(px(10.))
            // Use the colour we chose.
            .text_color(color(colour))
            // If it is the open scene:
            .when(open, |row| {
                // Fill it with grey, and make its name bold.
                row.bg(color(SELECTED)).font_weight(FontWeight::SEMIBOLD)
            })
            // Put this inside it:
            .child(
                // A small page picture,
                icon("icons/file-text.svg")
                    // Make it 20 points wide and tall.
                    .size(px(20.))
                    // in the same colour.
                    .text_color(color(colour)),
            )
            // Then the name, or the box to change it.
            .child(self.row_name(&item, scene.name().to_string()))
            // Unless it is being renamed:
            .when(!is_renaming, |row| {
                // when it is clicked,
                row.on_click(
                    // open the scene.
                    cx.listener(move |page, _, window, cx| page.choose_scene(index, window, cx)),
                )
            })
    }

    // Draws the bar for finding words, with some space around it, if it is open.
    pub(crate) fn find_row(&self) -> Option<impl IntoElement + use<>> {
        // If it is open:
        self.finding.then(|| {
            // Start a box.
            div()
                // Never squash or stretch it.
                .flex_none()
                // Lay its contents out in a line,
                .flex()
                // in the middle.
                .justify_center()
                // Leave 12 points inside it, on the left and right,
                .px(px(12.))
                // and 8 points under the bar.
                .pb(px(8.))
                // Put the bar in it.
                .child(self.find_bar.clone())
        })
    }

    // Draws the page to write on.
    fn page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Take the chapter's name.
        let chapter = self.project.scenes[self.current].chapter().to_string();
        // Start a box.
        div()
            // Let it take up the free space.
            .flex_1()
            // Let it shrink in height if it has to.
            .min_h_0()
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Line them up along the middle.
            .items_center()
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Leave 18 points inside it, at the top.
                    .pt(px(18.))
                    // Leave 12 points of space below it.
                    .mb(px(12.))
                    // Make the text or picture the quiet colour.
                    .text_color(color(TEXT_MUTED))
                    // Write the chapter at the top.
                    .child(chapter),
            )
            // Put this inside it:
            .child(
                // Start a box as wide as the page.
                div()
                    // Make it as wide as it can be.
                    .w_full()
                    // Lay its contents out in a line,
                    .flex()
                    // in the middle.
                    .justify_center()
                    // Leave 24 points inside it, on the left and right.
                    .px(px(24.))
                    // Put the name in it:
                    .child(
                        // Start a box.
                        div()
                            // Name it “scene-name”.
                            .id("scene-name")
                            // Let our tests find it.
                            .test_support()
                            // Make it as wide as it can be.
                            .w_full()
                            // Never let it be wider than the story.
                            .max_w(px(COLUMN))
                            // Leave 18 points of space below it.
                            .mb(px(18.))
                            // Put this inside it:
                            .child(
                                // Under it, the box for the scene's name.
                                Input::new(&self.scene.name)
                                    // Leave out the toolkit's own box around it.
                                    .appearance(false)
                                    // Tell screen readers it is “Scene name”.
                                    .aria_label("Scene name")
                                    // Make it 52 points tall.
                                    .h(px(52.))
                                    // Centre the text.
                                    .text_center()
                                    // Make the text 40 points in size.
                                    .text_size(px(40.))
                                    // Make each line 52 points tall.
                                    .line_height(px(52.)),
                            ),
                    ),
            )
            // Put this inside it:
            .child(
                // Then a box for the story, as wide as the page.
                div()
                    // Name it “story-row”.
                    .id("story-row")
                    // Let our tests find it.
                    .test_support()
                    // Let the scrollbar be placed from its corners.
                    .relative()
                    // Make it as wide as it can be.
                    .w_full()
                    // Let it take up the free space.
                    .flex_1()
                    // Let it shrink in height if it has to.
                    .min_h_0()
                    // Lay its contents out in a line,
                    .flex()
                    // in the middle.
                    .justify_center()
                    // Leave 24 points inside it, on the left and right.
                    .px(px(24.))
                    // When the writer scrolls beside the text:
                    .on_scroll(cx.listener(|page, event: &ScrollEvent, _, cx| {
                        // Take another handle on the box for the story.
                        let editor = page.editor().clone();
                        // Scroll it.
                        editor.update(cx, |editor, cx| editor.scroll_by(event, cx));
                    }))
                    // Put the story in it:
                    .child(
                        // Start a box that isn't too wide to read.
                        div()
                            // Make it as wide as it can be.
                            .w_full()
                            // Every full line is this long, however wide the page is.
                            .max_w(px(COLUMN))
                            // Make it as tall as it can be.
                            .h_full()
                            // Make the text 20 points in size.
                            .text_size(px(20.))
                            // Put the story in it.
                            .child(self.scene.editor.clone()),
                    )
                    // Its scrollbar is at the edge of the page, not of the text.
                    .child(self.scene.editor.read(cx).scrollbar()),
            )
    }
}

// How the writing page looks.
impl Render for WritingPage {
    // Draws this part of the page.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Make sure that the name in the box is the right one.
        self.refresh_name(window, cx);
        // See if typewriter mode is on.
        let typewriter = self.project.typewriter();
        // Work out how wide the panels are.
        let (sidebar, panel) = self.widths(window);
        // Work out how much room messages have to leave beside a panel:
        let beside = |width: Option<f32>| match width {
            // enough for the panel, unless typewriter mode hides it,
            Some(width) if !typewriter => px(24. + width),
            // or almost none.
            _ => px(24.),
        };
        // Start a box.
        div()
            // Let things inside be placed from its corners.
            .relative()
            // Fill all the space there is.
            .size_full()
            // Look at each key before anything else does:
            .capture_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                // If it is Escape, and there was something to close:
                if event.keystroke.key == "escape" && page.cancel(window, cx) {
                    // Let nothing else react to this.
                    cx.stop_propagation();
                }
            }))
            // When Escape is pressed in the story:
            .on_action(cx.listener(|page, _: &CloseMenu, window, cx| {
                // If the bar for finding words is open:
                match page.finding {
                    // close it,
                    true => page.stop_finding(window, cx),
                    // or let someone else have the key.
                    false => cx.propagate(),
                }
            }))
            // Lay its contents out in a line.
            .flex()
            // Stack them from top to bottom.
            .flex_col()
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Make it 44 points tall.
                    .h(px(44.))
                    // Never squash or stretch it.
                    .flex_none()
                    // Let things inside be placed from its corners.
                    .relative()
                    // Lay its contents out in a line.
                    .flex()
                    // Line them up along the middle.
                    .items_center()
                    // Keep them in the centre.
                    .justify_center()
                    // Make the text 14 points in size.
                    .text_size(px(14.))
                    // Fade it in typewriter mode.
                    .text_color(color(if typewriter { FADED } else { TEXT_MUTED }))
                    // Write the project's title.
                    .child(self.project.title().to_string())
                    // Unless typewriter mode is on:
                    .when(!typewriter, |bar| {
                        // Add the two buttons.
                        bar.child(
                            // Start a box.
                            div()
                                // Name it “home”.
                                .id("home")
                                // Let our tests find it.
                                .test_support()
                                // Place it freely, on top of the rest.
                                .absolute()
                                // A double-click on it isn't for the title bar.
                                .occlude()
                                // Place it 88 points from the left edge.
                                .left(px(88.))
                                // Place it 9 points from the top edge.
                                .top(px(9.))
                                // Leave 4 points inside it, on every side.
                                .p(px(4.))
                                // Round its corners by 6 points.
                                .rounded(px(6.))
                                // Show the hand pointer over it.
                                .cursor_pointer()
                                // Fill it with the pointed-at colour while the mouse is over it.
                                .hover(|style| style.bg(color(HOVER)))
                                // A small house,
                                .child(icon("icons/house.svg").size(px(18.)))
                                // which goes to the home page when it is clicked.
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(HomeRequested))),
                        )
                        // The button for the list of scenes:
                        .child(
                            // Start a box.
                            div()
                                // Name it “toggle-sidebar”.
                                .id("toggle-sidebar")
                                // Let our tests find it.
                                .test_support()
                                // Place it freely, on top of the rest.
                                .absolute()
                                // A double-click on it isn't for the title bar.
                                .occlude()
                                // Place it next to the house,
                                .left(px(118.))
                                // 7 points from the top edge.
                                .top(px(7.))
                                // Leave 4 points inside it, on every side.
                                .p(px(4.))
                                // Round its corners by 6 points.
                                .rounded(px(6.))
                                // Show the hand pointer over it.
                                .cursor_pointer()
                                // Fill it with the pointed-at colour while the mouse is over it.
                                .hover(|style| style.bg(color(HOVER)))
                                // Put the “panel-left” picture in it.
                                .child(icon("icons/panel-left.svg"))
                                // When it is clicked,
                                .on_click(
                                    // on this page,
                                    cx.listener(|page, _, window, cx| {
                                        // open or close the list of scenes.
                                        page.toggle_sidebar(window, cx)
                                    }),
                                ),
                        )
                        // The page with all the notes has no panel to open or close.
                        .when(self.shown == Shown::Scene, |bar| {
                            // The other pages have a button for it:
                            bar.child(
                                // Start a box.
                                div()
                                    // Name it “toggle-panel”.
                                    .id("toggle-panel")
                                    // Let our tests find it.
                                    .test_support()
                                    // Place it freely, on top of the rest.
                                    .absolute()
                                    // A double-click on it isn't for the title bar.
                                    .occlude()
                                    // Place it 12 points from the right edge.
                                    .right(px(12.))
                                    // Place it 7 points from the top edge.
                                    .top(px(7.))
                                    // Leave 4 points inside it, on every side.
                                    .p(px(4.))
                                    // Round its corners by 6 points.
                                    .rounded(px(6.))
                                    // Show the hand pointer over it.
                                    .cursor_pointer()
                                    // Fill it with the pointed-at colour while the mouse is over it.
                                    .hover(|style| style.bg(color(HOVER)))
                                    // Put the “panel-right” picture in it.
                                    .child(icon("icons/panel-right.svg"))
                                    // When the other one is clicked,
                                    .on_click(
                                        // on this page,
                                        cx.listener(|page, _, window, cx| {
                                            // open or close the panel.
                                            page.toggle_panel(window, cx)
                                        }),
                                    ),
                            )
                        })
                    }),
            )
            // Under the bar, if typewriter mode is on,
            .child(if typewriter {
                // draw its page.
                div()
                    // with the bar for finding words above it, if it is open,
                    .children(self.find_row())
                    // and the page under it.
                    .child(self.typewriter_page(window, cx))
                    // Make it the same kind of thing as the other way.
                    .into_any_element()
            } else {
                // Start a box.
                div()
                    // Let it take up the free space.
                    .flex_1()
                    // Let it shrink in height if it has to.
                    .min_h_0()
                    // Lay its contents out in a line.
                    .flex()
                    // Leave 12 points inside it, on the left and right.
                    .px(px(12.))
                    // Leave 12 points inside it, at the bottom.
                    .pb(px(12.))
                    // Let the edges of the panels be placed from its corners.
                    .relative()
                    // The list of scenes on the left, if it is open.
                    .children(sidebar.map(|width| self.sidebar(width, cx)))
                    // Then the page to write on,
                    .child(
                        // Start a box.
                        div()
                            // Let it take up the free space.
                            .flex_1()
                            // Let it shrink in width if it has to.
                            .min_w_0()
                            // Make it as tall as it can be.
                            .h_full()
                            // Lay its contents out in a line.
                            .flex()
                            // Stack them from top to bottom.
                            .flex_col()
                            // Fill it with one of these:
                            .map(|middle| match self.shown {
                                // every scene's notes,
                                Shown::Notes => middle.child(self.book_notes.clone()),
                                // the characters,
                                Shown::Characters => middle.child(self.characters.clone()),
                                // or the open scene, with the bar for finding words above it.
                                Shown::Scene => {
                                    middle.children(self.find_row()).child(self.page(cx))
                                }
                            }),
                    )
                    // If the panel is open:
                    .when_some(panel, |row, width| {
                        // Add it on the right.
                        row.child(
                            // Start a box.
                            div()
                                // Make it as wide as the writer wants.
                                .w(px(width))
                                // Never squash or stretch it.
                                .flex_none()
                                // Make it as tall as it can be.
                                .h_full()
                                // Lay its contents out in a line.
                                .flex()
                                // Stack them from top to bottom.
                                .flex_col()
                                // Fill it with the panel colour.
                                .bg(color(CARD))
                                // The panel for the scene, with all the free space.
                                .child(div().flex_1().min_h_0().child(self.scene.panel.clone()))
                                // The stats and goals under it.
                                .child(self.progress.clone()),
                        )
                    })
                    // The edge of the list of scenes goes on top,
                    .children(sidebar.map(|width| self.edge(Side::Left, width, cx)))
                    // and so does the edge of the panel.
                    .children(panel.map(|width| self.edge(Side::Right, width, cx)))
                    // Turn it into a general piece of the page.
                    .into_any_element()
            })
            // Put this inside it:
            .child(
                // Start a box.
                div()
                    // Place it freely, on top of the rest.
                    .absolute()
                    // Place it 24 points from the bottom edge.
                    .bottom(px(24.))
                    // Leave room on the left.
                    .left(beside(sidebar))
                    // Leave room on the right.
                    .right(beside(panel))
                    // Lay its contents out in a line.
                    .flex()
                    // Stack them from top to bottom.
                    .flex_col()
                    // Line them up along the middle.
                    .items_center()
                    // Leave 8 points between them.
                    .gap(px(8.))
                    // A message, if there is one.
                    .children(self.notice.clone().map(notice))
                    // The message with Undo, if something was deleted.
                    .children(self.undo_message(cx)),
            )
            // The right-click menu, if it is open.
            .children(self.menu(cx))
            // The list of tags, if it is open.
            .children(self.tag_list(cx))
            // The cover for dragging an edge, if that is going on.
            .children(self.resizing_cover(cx))
    }
}

/// What to call a chapter. The scenes in none of them are “Unplaced”.
fn chapter_name(chapter: &str) -> String {
    // Look at its folder:
    match chapter {
        // with none, say so,
        "" => "Unplaced".to_string(),
        // and otherwise use its name, with more space around a slash.
        chapter => chapter.replace('/', " / "),
    }
}

// Gathers the numbers for the stats and goals.
fn numbers(project: &OpenProject, scene: Stats) -> Numbers {
    // Put together:
    Numbers {
        // the scene's counts,
        scene,
        // the words in the whole project,
        project_words: project.words(),
        // and today's date.
        today: goals::today(),
    }
}

/// Saves the scene and its notes. A problem with one doesn't stop the other.
fn save_both(
    // The story's file.
    file: &Mutex<SceneFile>,
    // The story.
    text: &str,
    // The notes' file.
    notes_file: &Mutex<SceneFile>,
    // The notes, if they have changed.
    notes: Option<String>,
    // The number of this save.
    revision: u64,
    // It gives back whether it worked.
) -> store::Result<()> {
    // Save the story.
    let scene = lock(file).save(text, revision);
    // Save the notes, if there are any to save.
    let notes = notes.map_or(Ok(()), |notes| lock(notes_file).save(&notes, revision));
    // Say what went wrong first, if anything did.
    scene.and(notes)
}

/// Shows where a dragged scene will land.
fn landing_line() -> Div {
    // Start a box.
    div()
        // Place it freely, on top of the rest.
        .absolute()
        // Place it 32 points from the left edge.
        .left(px(32.))
        // Place it 8 points from the right edge.
        .right(px(8.))
        // Make it 2 points tall.
        .h(px(2.))
        // Round its corners by 1 point.
        .rounded(px(1.))
        // Fill it with the main text colour.
        .bg(color(TEXT))
}

// A row at the bottom of the list of scenes that opens another page.
fn page_row(
    // Its name, for our tests.
    id: &'static str,
    // The picture in front.
    picture: &'static str,
    // The words.
    label: &'static str,
    // How much there is on the page.
    count: usize,
    // Whether the page is shown.
    on: bool,
    // It gives back the row.
) -> impl Clickable {
    // Start with our usual row,
    sidebar_row(id)
        // as wide as the rows above it.
        .mx(px(-8.))
        // Leave 10 points between its contents.
        .gap(px(10.))
        // If the page is shown:
        .when(on, |row| {
            // fill the row, and make it a little bold.
            row.bg(color(SELECTED)).font_weight(FontWeight::SEMIBOLD)
        })
        // Start with the picture,
        .child(icon(picture).size(px(20.)))
        // then the words,
        .child(div().flex_1().child(label))
        // and end with the number.
        .child(
            // It is in a box
            div()
                // with text 14 points in size,
                .text_size(px(14.))
                // never bold,
                .font_weight(FontWeight::NORMAL)
                // in grey.
                .text_color(color(TEXT_MUTED))
                // This is the number.
                .child(with_commas(count as u32)),
        )
}

// Makes a row for the scene list.
fn sidebar_row(id: impl Into<ElementId>) -> impl Clickable {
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
        // Make it 36 points tall.
        .h(px(36.))
        // Leave 4 points of space below it.
        .mb(px(4.))
        // Leave 8 points inside it, on the left and right.
        .px(px(8.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the pointed-at colour while the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
}
