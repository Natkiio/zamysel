//! The writing page: the project's scenes on the left, the open scene in the middle.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use gpui_kit::{
    component::{
        RopeExt as _,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::*,
    *,
};

use crate::{
    goals::{self, Goals},
    manage::{Dragged, Item, Landing, Managing},
    notes::SceneNotes,
    panel::{Changed, ScenePanel, TagClicked, TagsDone},
    progress::{Numbers, Progress, ProgressEvent},
    project::with_commas,
    stats::Stats,
    store::{self, OpenProject, Scene, SceneFile},
    style::*,
    tags,
    typewriter::Typewriter,
};

fn lock(file: &Mutex<SceneFile>) -> MutexGuard<'_, SceneFile> {
    file.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Words reach the disk at most this long after they're typed.
const SAVE_EVERY: Duration = Duration::from_secs(1);
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// Asks the app to go back to the home page.
pub struct HomeRequested;

impl EventEmitter<HomeRequested> for WritingPage {}

pub struct WritingPage {
    pub(crate) project: OpenProject,
    pub(crate) current: usize,
    /// Chapters folded shut in the sidebar.
    pub(crate) folded: HashSet<String>,
    pub(crate) managing: Managing,
    pub(crate) notice: Option<String>,
    pub(crate) typewriter: Typewriter,
    /// Only scenes with this tag are in the sidebar.
    shown_tag: Option<String>,
    /// The list of all tags is open.
    pub(crate) listing_tags: bool,
    scene: OpenScene,
    stats: Stats,
    progress: Entity<Progress>,
    _progress_events: Subscription,
    /// Counts every save asked for, so an old one can't replace a new one.
    revision: u64,
    save_failed: bool,
    /// The scene was renamed or became a copy, so the name at the top is out of date.
    pub(crate) name_is_old: bool,
    /// Something changed since the last save was started.
    unsaved: bool,
    /// A save that is waiting or running.
    saving: Option<Task<()>>,
}

struct OpenScene {
    /// Shared with the background save.
    file: Arc<Mutex<SceneFile>>,
    editor: Entity<TextareaState>,
    name: Entity<InputState>,
    panel: Entity<ScenePanel>,
    notes_file: Arc<Mutex<SceneFile>>,
    /// Where the notes should be. If saving put them elsewhere, it made a copy.
    notes_path: PathBuf,
    _events: [Subscription; 6],
}

/// Where the open scene was before a change to the project.
pub(crate) struct OpenFile {
    path: PathBuf,
    notes: PathBuf,
}

/// Everything read from disk for a scene, before any of it is shown.
struct Files {
    name: String,
    file: SceneFile,
    text: String,
    notes_file: SceneFile,
    notes: SceneNotes,
    notes_path: PathBuf,
}

impl Files {
    fn read(project: &OpenProject, scene: &Scene) -> store::Result<Self> {
        let (file, text) = SceneFile::open(project.full_path(scene))?;
        let notes_path = project.notes_path(scene);
        let (notes_file, notes) = SceneFile::open_or_new(notes_path.clone());
        Ok(Self {
            name: scene.name().into(),
            file,
            text,
            notes_file,
            notes: SceneNotes::parse(&notes),
            notes_path,
        })
    }
}

impl OpenScene {
    fn new(files: Files, window: &mut Window, cx: &mut Context<WritingPage>) -> Self {
        let Files {
            name,
            file,
            text,
            notes_file,
            notes,
            notes_path,
        } = files;
        let editor = cx.new(|cx| {
            let mut editor = TextareaState::new(window, cx).placeholder("Begin…");
            editor.set_value(text, window, cx);
            // Carry on from the end, where the writing stopped.
            let end = editor.text().offset_to_position(editor.text().len());
            editor.set_cursor_position(end, window, cx);
            editor
        });
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let panel = cx.new(|cx| ScenePanel::new(notes, window, cx));
        let events = [
            cx.subscribe(&editor, |page, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    page.follow_cursor();
                    page.changed(cx);
                }
            }),
            cx.observe(&editor, |page, _, cx| {
                // The paragraph with the cursor in it may have changed.
                if page.project.typewriter() {
                    cx.notify();
                }
            }),
            cx.subscribe(&panel, |page, _, _: &Changed, cx| {
                page.refresh_tags(cx);
                page.changed(cx);
            }),
            cx.subscribe_in(&panel, window, |page, _, TagClicked(tag), window, cx| {
                page.show_tag(tag, window, cx)
            }),
            cx.subscribe_in(&panel, window, |page, _, _: &TagsDone, window, cx| {
                page.focus_editor(window, cx)
            }),
            cx.subscribe_in(&name, window, |page, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    page.rename(window, cx);
                    page.focus_editor(window, cx);
                }
                InputEvent::Blur => {
                    page.rename(window, cx);
                }
                _ => {}
            }),
        ];
        Self {
            file: Arc::new(Mutex::new(file)),
            editor,
            name,
            panel,
            notes_file: Arc::new(Mutex::new(notes_file)),
            notes_path,
            _events: events,
        }
    }

    fn file(&self) -> MutexGuard<'_, SceneFile> {
        lock(&self.file)
    }

    fn notes_file(&self) -> MutexGuard<'_, SceneFile> {
        lock(&self.notes_file)
    }
}

impl WritingPage {
    pub fn open(folder: &Path, window: &mut Window, cx: &mut App) -> store::Result<Entity<Self>> {
        let mut project = OpenProject::open(folder)?;
        let current = project.last_scene();
        let files = Files::read(&project, &project.scenes[current])?;
        let stats = Stats::of(&files.text);
        project.scenes[current].words = stats.words;
        Ok(cx.new(|cx| {
            let numbers = numbers(&project, stats);
            let goals = Goals {
                scene: files.notes.goal,
                ..project.goals()
            };
            let progress = cx.new(|cx| Progress::new(numbers, goals, window, cx));
            let progress_events = cx.subscribe_in(
                &progress,
                window,
                |page: &mut Self, _, event, window, cx| match event {
                    ProgressEvent::GoalsChanged(goals) => {
                        page.project.set_goals(*goals);
                        page.scene
                            .panel
                            .update(cx, |panel, _| panel.set_goal(goals.scene));
                        page.changed(cx);
                    }
                    ProgressEvent::Done => page.focus_editor(window, cx),
                },
            );
            let mut page = Self {
                scene: OpenScene::new(files, window, cx),
                stats,
                progress,
                _progress_events: progress_events,
                project,
                current,
                folded: HashSet::new(),
                managing: Managing::default(),
                notice: None,
                typewriter: Typewriter::default(),
                shown_tag: None,
                listing_tags: false,
                revision: 0,
                save_failed: false,
                name_is_old: false,
                unsaved: false,
                saving: None,
            };
            page.refresh_tags(cx);
            page
        }))
    }

    /// The scenes changed, so the numbers and tags may have too.
    pub(crate) fn show_progress(&mut self, cx: &mut Context<Self>) {
        self.refresh_tags(cx);
        let numbers = numbers(&self.project, self.stats);
        self.progress
            .update(cx, |progress, cx| progress.show(numbers, cx));
    }

    /// Shares the open scene's tags with the scene list, and all the tags with
    /// the panel.
    fn refresh_tags(&mut self, cx: &mut Context<Self>) {
        let panel = self.scene.panel.clone();
        self.project.scenes[self.current].tags = panel.read(cx).tags().to_vec();
        let all = self.all_tags();
        // Show every scene again once none have the tag.
        let shown = self.shown_tag.take();
        self.shown_tag = shown.filter(|tag| all.iter().any(|(other, _)| tags::same(other, tag)));
        let shown = self.shown_tag.clone();
        panel.update(cx, |panel, cx| panel.show_tags(all, shown, cx));
        cx.notify();
    }

    fn all_tags(&self) -> Vec<(String, usize)> {
        tags::count(self.project.scenes.iter().map(|scene| &scene.tags[..]))
    }

    /// Shows only the scenes with a tag, or every scene if it's already on.
    fn show_tag(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let on = self.shown_tag.as_ref().is_some_and(|t| tags::same(t, tag));
        self.shown_tag = (!on).then(|| tag.to_string());
        self.listing_tags = false;
        self.refresh_tags(cx);
        self.focus_editor(window, cx);
    }

    pub(crate) fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.scene
            .editor
            .update(cx, |editor, cx| editor.focus(window, cx));
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.unsaved = true;
        self.save_soon(SAVE_EVERY, cx);
    }

    /// Saves in the background, so that typing never waits for the disk.
    /// Changes made while a save is waiting are included in it.
    fn save_soon(&mut self, wait: Duration, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }
        self.saving = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(wait).await;
            let Ok((file, text, notes_file, notes, revision)) = page.update(cx, |page, cx| {
                page.unsaved = false;
                page.revision += 1;
                let scene = &page.scene;
                (
                    scene.file.clone(),
                    scene.editor.read(cx).text().clone(),
                    scene.notes_file.clone(),
                    scene.panel.read(cx).to_save(cx),
                    page.revision,
                )
            }) else {
                return;
            };
            let (result, stats) = cx
                .background_spawn(async move {
                    let text = text.to_string();
                    let result = save_both(&file, &text, &notes_file, notes, revision);
                    (result, Stats::of(&text))
                })
                .await;
            let _ = page.update(cx, |page, cx| {
                page.saving = None;
                if !page.after_save(result, stats, cx) {
                    page.save_soon(TRY_AGAIN_AFTER, cx);
                } else if page.unsaved {
                    page.save_soon(SAVE_EVERY, cx);
                }
            });
        }));
    }

    /// Gets ready to leave the scene. Returns false if it isn't safe to yet.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.rename(window, cx) && self.save_now(cx)
    }

    /// Saves straight away. Returns false if the words aren't safe yet.
    pub fn save_now(&mut self, cx: &mut Context<Self>) -> bool {
        self.saving = None;
        self.revision += 1;
        let text = self.scene.editor.read(cx).value();
        let notes = self.scene.panel.read(cx).to_save(cx);
        let (file, notes_file) = (&self.scene.file, &self.scene.notes_file);
        let result = save_both(file, &text, notes_file, notes, self.revision);
        self.unsaved = false;
        let saved = self.after_save(result, Stats::of(&text), cx);
        if !saved {
            self.save_soon(TRY_AGAIN_AFTER, cx);
        }
        saved
    }

    fn after_save(
        &mut self,
        result: store::Result<()>,
        stats: Stats,
        cx: &mut Context<Self>,
    ) -> bool {
        cx.notify();
        if let Err(problem) = result {
            self.notice = Some(format!(
                "{problem}. Your words are still here. Trying again."
            ));
            self.save_failed = true;
            return false;
        }
        if self.save_failed {
            self.save_failed = false;
            self.notice = None;
        }
        let path = self.scene.file().path().to_path_buf();
        if path != self.project.full_path(&self.project.scenes[self.current]) {
            self.moved_to_copy(&path);
        }
        self.project.scenes[self.current].words = stats.words;
        self.stats = stats;
        self.show_progress(cx);

        let notes_path = self.scene.notes_file().path().to_path_buf();
        if notes_path != self.scene.notes_path {
            self.scene.notes_path = notes_path;
            self.notice = Some(
                "Another app changed this scene's notes. Both versions are in the Scene notes folder."
                    .into(),
            );
        }
        // Wait for a pause, so typing never waits for this.
        if !self.unsaved
            && let Err(problem) = self.project.save_goals()
        {
            self.notice = Some(problem);
        }
        true
    }

    /// Another app changed the scene, so ours was saved beside it.
    fn moved_to_copy(&mut self, path: &Path) {
        self.project.rescan();
        let scenes = &self.project.scenes;
        if let Some(i) = scenes
            .iter()
            .position(|scene| self.project.full_path(scene) == path)
        {
            self.current = i;
        }
        // Carry on in the copy next time too. The words are already safe, so
        // failing to remember this isn't worth another message.
        let _ = self.project.remember_scene(self.current);
        self.copy_notes();
        self.name_is_old = true;
        self.notice = Some(
            "Another app changed this scene. Its version is untouched, and yours is now in a copy."
                .into(),
        );
    }

    /// The copy of a scene starts with the same notes.
    fn copy_notes(&mut self) {
        let new = self.project.notes_path(&self.project.scenes[self.current]);
        if store::copy_notes(&self.scene.notes_path, &new).is_ok() {
            self.scene.notes_file().moved_to(new.clone());
            self.scene.notes_path = new;
        }
    }

    pub(crate) fn show_scene(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        match Files::read(&self.project, &self.project.scenes[index]) {
            Ok(files) => {
                self.stats = Stats::of(&files.text);
                self.project.scenes[index].words = self.stats.words;
                self.scene = OpenScene::new(files, window, cx);
                self.typewriter = Typewriter::default();
                self.current = index;
                self.notice = self.project.remember_scene(index).err();
                let numbers = numbers(&self.project, self.stats);
                let goal = self.scene.panel.read(cx).goal();
                self.progress.update(cx, |progress, cx| {
                    progress.show_scene(numbers, goal, window, cx)
                });
                self.refresh_tags(cx);
            }
            Err(problem) => self.notice = Some(problem),
        }
        cx.notify();
    }

    pub(crate) fn choose_scene(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index != self.current && self.leave(window, cx) {
            self.show_scene(index, window, cx);
        }
    }

    fn add(
        &mut self,
        make: impl FnOnce(&mut OpenProject, &str) -> store::Result<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.leave(window, cx) {
            return;
        }
        let chapter = self.project.scenes[self.current].chapter().to_string();
        match make(&mut self.project, &chapter) {
            Ok(index) => {
                let chapter = self.project.scenes[index].chapter().to_string();
                self.folded.remove(&chapter);
                // A new scene has no tags, so it would be hidden.
                self.shown_tag = None;
                self.show_scene(index, window, cx);
            }
            Err(problem) => {
                self.notice = Some(problem);
                cx.notify();
            }
        }
    }

    pub fn add_scene(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add(|project, chapter| project.add_scene(chapter), window, cx);
    }

    fn add_chapter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add(|project, _| project.add_chapter(), window, cx);
    }

    fn refresh_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.name_is_old) {
            let name = self.project.scenes[self.current].name().to_string();
            self.scene
                .name
                .update(cx, |field, cx| field.set_value(name, window, cx));
        }
    }

    /// Gives the scene the name typed at the top. False if it couldn't.
    fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.refresh_name(window, cx);
        let typed = self.scene.name.read(cx).value();
        let old = self.project.scenes[self.current].name().to_string();
        if typed.trim() == old {
            return true;
        }
        if !self.save_now(cx) {
            return false;
        }
        if self.name_is_old {
            // That save made a copy. Keep its name, which says what happened.
            self.refresh_name(window, cx);
            return true;
        }
        cx.notify();
        let file = self.open_file();
        match self.project.rename_scene(self.current, &typed) {
            Ok(()) => {
                self.find_open_scene(file);
                self.notice = None;
                true
            }
            Err(problem) => {
                self.notice = Some(problem);
                self.scene
                    .name
                    .update(cx, |name, cx| name.set_value(old, window, cx));
                false
            }
        }
    }

    /// The open scene as it is now, to pass to `find_open_scene` after a change.
    pub(crate) fn open_file(&self) -> OpenFile {
        let scene = &self.project.scenes[self.current];
        OpenFile {
            path: self.project.full_path(scene),
            notes: self.project.notes_path(scene),
        }
    }

    /// Scenes were moved or renamed. Finds the open one again, so that it goes
    /// on being saved in the right place.
    pub(crate) fn find_open_scene(&mut self, old: OpenFile) {
        // The project follows the open scene when its path changes.
        let Some(index) = self.project.remembered() else {
            return;
        };
        self.current = index;
        let scene = &self.project.scenes[index];
        let (path, notes) = (
            self.project.full_path(scene),
            self.project.notes_path(scene),
        );
        if path != old.path {
            self.scene.file().moved_to(path);
        }
        // Notes that were saved as a copy stay where they are.
        if notes != old.notes && self.scene.notes_path == old.notes {
            self.scene.notes_file().moved_to(notes.clone());
            self.scene.notes_path = notes;
        }
    }

    pub(crate) fn editor(&self) -> &Entity<TextareaState> {
        &self.scene.editor
    }

    pub(crate) fn name(&self) -> &Entity<InputState> {
        &self.scene.name
    }

    fn toggle_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = !self.project.panel_open();
        if let Err(problem) = self.project.set_panel_open(open) {
            self.notice = Some(problem);
        }
        self.focus_editor(window, cx);
        cx.notify();
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div()
            .id("scenes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(8.))
            .pt(px(4.))
            .on_drop(cx.listener(|page, dragged: &Dragged, window, cx| {
                page.drop_scene(dragged, window, cx)
            }));
        for (chapter, scenes) in self.project.chapters() {
            let scenes = match &self.shown_tag {
                Some(tag) => {
                    let has = |&i: &usize| tags::has(&self.project.scenes[i].tags, tag);
                    scenes.into_iter().filter(has).collect()
                }
                None => scenes,
            };
            if scenes.is_empty() {
                continue;
            }
            let folded = self.folded.contains(chapter) && self.shown_tag.is_none();
            list = list.child(self.chapter_row(chapter, &scenes, folded, cx));
            if !folded {
                for (i, &index) in scenes.iter().enumerate() {
                    let next = scenes.get(i + 1).copied();
                    list = list.child(self.scene_row(index, next, cx));
                }
            }
        }
        div()
            .w(px(240.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(CARD))
            .child(
                div()
                    .mx(px(16.))
                    .pt(px(12.))
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(icon("icons/files.svg"))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(18.))
                            .font_weight(FontWeight::BOLD)
                            .child("Scenes"),
                    )
                    .when(!self.all_tags().is_empty(), |row| {
                        row.child(
                            div()
                                .id("all-tags")
                                .test_support()
                                .p(px(4.))
                                .mr(px(-8.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .when(self.listing_tags, |button| button.bg(rgb(SELECTED)))
                                .hover(|style| style.bg(rgb(HOVER)))
                                .child(icon("icons/tag.svg").size(px(20.)))
                                .on_click(cx.listener(|page, _, window, cx| {
                                    page.listing_tags = true;
                                    page.focus_editor(window, cx);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        div()
                            .id("add-scene")
                            .test_support()
                            .p(px(3.))
                            .mr(px(-3.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(HOVER)))
                            .child(icon("icons/plus.svg"))
                            .on_click(
                                cx.listener(|page, _, window, cx| page.add_scene(window, cx)),
                            ),
                    ),
            )
            .children(self.shown_tag_row(cx))
            .child(list)
            .child(
                sidebar_row("add-chapter")
                    .mx(px(8.))
                    .mb(px(8.))
                    .gap(px(8.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(
                        icon("icons/plus.svg")
                            .size(px(18.))
                            .text_color(rgb(TEXT_MUTED)),
                    )
                    .child("New chapter")
                    .on_click(cx.listener(|page, _, window, cx| page.add_chapter(window, cx))),
            )
    }

    /// Says which tag the list is showing. Clicking it shows every scene.
    fn shown_tag_row(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let tag = self.shown_tag.clone()?;
        let has = |scene: &&Scene| tags::has(&scene.tags, &tag);
        let count = self.project.scenes.iter().filter(has).count();
        let scenes = if count == 1 { "scene" } else { "scenes" };
        Some(
            div()
                .mx(px(16.))
                .mt(px(10.))
                .mb(px(4.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    pill("shown-tag", true)
                        .min_w_0()
                        .gap(px(6.))
                        .child(div().truncate().child(tag.clone()))
                        .child(
                            icon("icons/x.svg")
                                .size(px(13.))
                                .text_color(rgb(BACKGROUND)),
                        )
                        .on_click(
                            cx.listener(move |page, _, window, cx| page.show_tag(&tag, window, cx)),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(14.))
                        .text_color(rgb(TEXT_MUTED))
                        .child(format!("{count} {scenes}")),
                ),
        )
    }

    /// Every tag in the project, to pick one from.
    fn tag_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.listing_tags {
            return None;
        }
        let rows = self.all_tags().into_iter().enumerate();
        let rows = rows.map(|(i, (tag, count))| {
            let on = self.shown_tag.as_ref().is_some_and(|t| tags::same(t, &tag));
            tag_row(("all-tags", i), tag.clone(), Some(count))
                .when(on, |row| row.bg(rgb(SELECTED)))
                .on_click(cx.listener(move |page, _, window, cx| page.show_tag(&tag, window, cx)))
        });
        // A click anywhere else closes the list.
        Some(
            div()
                .id("close-tags")
                .occlude()
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|page, _, window, cx| {
                        page.listing_tags = false;
                        window.prevent_default();
                        cx.notify();
                    }),
                )
                .child(
                    popup()
                        .id("tag-list")
                        .absolute()
                        .left(px(52.))
                        .top(px(92.))
                        .w(px(184.))
                        .max_h(px(420.))
                        .overflow_y_scroll()
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                        })
                        .children(rows.collect::<Vec<_>>()),
                ),
        )
    }

    fn chapter_row(
        &self,
        chapter: &str,
        scenes: &[usize],
        folded: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let words: usize = scenes.iter().map(|&i| self.project.scenes[i].words).sum();
        let arrow = match folded {
            true => "icons/chevron-right.svg",
            false => "icons/chevron-down.svg",
        };
        // Scenes that aren't in any folder.
        let label = match chapter {
            "" => "Unplaced".to_string(),
            chapter => chapter.replace('/', " / "),
        };
        let chapter = chapter.to_string();
        let item = Item::Chapter(chapter.clone());
        // Dropping on a chapter puts the scene first, or last if it's folded.
        let first = scenes.first().filter(|_| !folded);
        let landing = Landing {
            chapter: chapter.clone(),
            before: first.map(|&i| self.project.scenes[i].path.clone()),
        };
        let lands_here = folded && self.lands(&landing, cx);
        sidebar_row(SharedString::from(format!("chapter {chapter}")))
            .gap(px(6.))
            .when(lands_here || self.has_menu(&item), |row| row.bg(rgb(HOVER)))
            .on_drag_move(
                cx.listener(move |page, event: &DragMoveEvent<Dragged>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let dragged = event.drag(cx).path.clone();
                        page.drag_over(&dragged, landing.clone(), cx);
                    }
                }),
            )
            // Scenes outside any folder aren't a real chapter. While only some
            // scenes are shown, deleting a chapter could delete hidden ones.
            .when(!chapter.is_empty() && self.shown_tag.is_none(), |row| {
                let item = item.clone();
                row.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                        page.open_menu(item.clone(), event.position, window, cx)
                    }),
                )
            })
            .child(icon(arrow).size(px(20.)).text_color(rgb(TEXT_MUTED)))
            .child(
                self.row_name(&item, label)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when(self.shown_tag.is_none(), |row| {
                row.child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(TEXT_MUTED))
                        .child(with_commas(words as u32)),
                )
            })
            .on_click(cx.listener(move |page, _, window, cx| {
                page.focus_editor(window, cx);
                if page.shown_tag.is_some() {
                    return;
                }
                if !page.folded.remove(&chapter) {
                    page.folded.insert(chapter.clone());
                }
                cx.notify();
            }))
    }

    /// Whether a scene being dragged would go here.
    fn lands(&self, here: &Landing, cx: &App) -> bool {
        cx.has_active_drag() && self.managing.landing.as_ref() == Some(here)
    }

    fn has_menu(&self, item: &Item) -> bool {
        matches!(&self.managing.menu, Some(menu) if menu.item == *item)
    }

    /// The name in a row, or a field to change it.
    fn row_name(&self, item: &Item, name: String) -> Div {
        let row = div().flex_1().min_w_0();
        match &self.managing.renaming {
            Some(renaming) if renaming.item == *item => row
                .ml(px(-8.))
                .rounded(px(6.))
                .bg(rgb(BACKGROUND))
                .border_1()
                .border_color(rgb(TEXT_MUTED))
                .child(
                    Input::new(&renaming.field)
                        .appearance(false)
                        .aria_label("New name")
                        .h(px(30.))
                        .px(px(7.))
                        .text_size(px(16.)),
                ),
            _ => row.truncate().child(name),
        }
    }

    fn scene_row(
        &self,
        index: usize,
        next: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let scene = &self.project.scenes[index];
        let item = Item::Scene(scene.path.clone());
        let dragged = Dragged {
            path: scene.path.clone(),
            name: scene.name().into(),
        };
        let landing = |before: Option<&Scene>| Landing {
            chapter: scene.chapter().into(),
            before: before.map(|scene| scene.path.clone()),
        };
        let above = landing(Some(scene));
        let below = landing(next.map(|i| &self.project.scenes[i]));
        let line_above = self.lands(&above, cx);
        let line_below = next.is_none() && self.lands(&below, cx);
        let is_dragged =
            cx.has_active_drag() && self.managing.dragged.as_ref() == Some(&scene.path);
        let is_renaming = matches!(&self.managing.renaming, Some(r) if r.item == item);
        let open = index == self.current;
        let colour = if open { TEXT } else { TEXT_MUTED };
        sidebar_row(("scene", index))
            .relative()
            .when(is_dragged, |row| row.opacity(0.4))
            .when(self.has_menu(&item) && !open, |row| row.bg(rgb(HOVER)))
            .when(line_above, |row| row.child(landing_line().top(px(-3.))))
            .when(line_below, |row| row.child(landing_line().bottom(px(-3.))))
            // While renaming, dragging selects the text instead. While only some
            // scenes are shown, you couldn't see where it would really go.
            .when(!is_renaming && self.shown_tag.is_none(), |row| {
                row.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            })
            .on_drag_move(
                cx.listener(move |page, event: &DragMoveEvent<Dragged>, _, cx| {
                    let pointer = event.event.position;
                    if event.bounds.contains(&pointer) {
                        let dragged = event.drag(cx).path.clone();
                        let top_half = pointer.y < event.bounds.center().y;
                        let landing = if top_half { &above } else { &below };
                        page.drag_over(&dragged, landing.clone(), cx);
                    }
                }),
            )
            .on_mouse_down(MouseButton::Right, {
                let item = item.clone();
                cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                    page.open_menu(item.clone(), event.position, window, cx)
                })
            })
            .pl(px(32.))
            .gap(px(10.))
            .text_color(rgb(colour))
            .when(open, |row| {
                row.bg(rgb(SELECTED)).font_weight(FontWeight::SEMIBOLD)
            })
            .child(
                icon("icons/file-text.svg")
                    .size(px(20.))
                    .text_color(rgb(colour)),
            )
            .child(self.row_name(&item, scene.name().to_string()))
            .when(!is_renaming, |row| {
                row.on_click(
                    cx.listener(move |page, _, window, cx| page.choose_scene(index, window, cx)),
                )
            })
    }

    fn page(&self) -> impl IntoElement {
        let chapter = self.project.scenes[self.current].chapter().to_string();
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(24.))
            .child(
                div()
                    .pt(px(18.))
                    .mb(px(12.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(chapter),
            )
            .child(
                div()
                    .id("scene-name")
                    .test_support()
                    .w_full()
                    .max_w(px(714.))
                    .mb(px(18.))
                    .child(
                        Input::new(&self.scene.name)
                            .appearance(false)
                            .aria_label("Scene name")
                            .h(px(52.))
                            .text_center()
                            .text_size(px(40.))
                            .line_height(px(52.)),
                    ),
            )
            .child(
                div().w_full().max_w(px(714.)).flex_1().min_h_0().child(
                    Textarea::new(&self.scene.editor)
                        .appearance(false)
                        .aria_label("Scene")
                        .h(relative(1.))
                        .text_size(px(20.))
                        .line_height(relative(1.45)),
                ),
            )
    }
}

impl Render for WritingPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_name(window, cx);
        let typewriter = self.project.typewriter();
        let (left, right) = match (typewriter, self.project.panel_open()) {
            (true, _) => (24., 24.),
            (false, true) => (264., 304.),
            (false, false) => (264., 24.),
        };
        div()
            .relative()
            .size_full()
            .capture_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && page.cancel(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(44.))
                    .flex_none()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .text_color(rgb(if typewriter { FADED } else { TEXT_MUTED }))
                    .child(self.project.title().to_string())
                    .when(!typewriter, |bar| {
                        bar.child(
                            div()
                                .id("home")
                                .test_support()
                                .absolute()
                                .left(px(88.))
                                .top(px(9.))
                                .p(px(4.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(HOVER)))
                                .child(icon("icons/house.svg").size(px(18.)))
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(HomeRequested))),
                        )
                        .child(
                            div()
                                .id("toggle-panel")
                                .test_support()
                                .absolute()
                                .right(px(12.))
                                .top(px(7.))
                                .p(px(4.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(HOVER)))
                                .child(icon("icons/panel-right.svg"))
                                .on_click(
                                    cx.listener(|page, _, window, cx| {
                                        page.toggle_panel(window, cx)
                                    }),
                                ),
                        )
                    }),
            )
            .child(if typewriter {
                self.typewriter_page(window, cx).into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .px(px(12.))
                    .pb(px(12.))
                    .child(self.sidebar(cx))
                    .child(self.page())
                    .when(self.project.panel_open(), |row| {
                        row.child(
                            div()
                                .w(px(280.))
                                .flex_none()
                                .h_full()
                                .flex()
                                .flex_col()
                                .bg(rgb(CARD))
                                .child(div().flex_1().min_h_0().child(self.scene.panel.clone()))
                                .child(self.progress.clone()),
                        )
                    })
                    .into_any_element()
            })
            .child(
                div()
                    .absolute()
                    .bottom(px(24.))
                    .left(px(left))
                    .right(px(right))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .children(self.notice.clone().map(notice))
                    .children(self.undo_message(cx)),
            )
            .children(self.menu(cx))
            .children(self.tag_list(cx))
    }
}

fn numbers(project: &OpenProject, scene: Stats) -> Numbers {
    Numbers {
        scene,
        project_words: project.words(),
        today: goals::today(),
    }
}

/// Saves the scene and its notes. A problem with one doesn't stop the other.
fn save_both(
    file: &Mutex<SceneFile>,
    text: &str,
    notes_file: &Mutex<SceneFile>,
    notes: Option<String>,
    revision: u64,
) -> store::Result<()> {
    let scene = lock(file).save(text, revision);
    let notes = notes.map_or(Ok(()), |notes| lock(notes_file).save(&notes, revision));
    scene.and(notes)
}

/// Shows where a dragged scene will land.
fn landing_line() -> Div {
    div()
        .absolute()
        .left(px(32.))
        .right(px(8.))
        .h(px(2.))
        .rounded(px(1.))
        .bg(rgb(TEXT))
}

fn sidebar_row(id: impl Into<ElementId>) -> impl Clickable {
    div()
        .id(id)
        .test_support()
        .flex()
        .items_center()
        .h(px(36.))
        .mb(px(4.))
        .px(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(HOVER)))
}
