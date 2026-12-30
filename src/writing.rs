//! The writing page: the project's scenes on the left, the open scene in the middle.

use std::{
    collections::HashSet,
    path::Path,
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
    project::with_commas,
    store::{self, OpenProject, SceneFile},
    style::*,
    text::count_words,
};

/// Words reach the disk at most this long after they're typed.
const SAVE_EVERY: Duration = Duration::from_secs(1);
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// Asks the app to go back to the home page.
pub struct HomeRequested;

impl EventEmitter<HomeRequested> for WritingPage {}

pub struct WritingPage {
    project: OpenProject,
    current: usize,
    /// Chapters folded shut in the sidebar.
    folded: HashSet<String>,
    notice: Option<String>,
    scene: OpenScene,
    /// Counts every save asked for, so an old one can't replace a new one.
    revision: u64,
    save_failed: bool,
    /// The scene became a copy, so the name at the top is out of date.
    name_is_old: bool,
    /// A save that is waiting or running.
    saving: Option<Task<()>>,
}

struct OpenScene {
    /// Shared with the background save.
    file: Arc<Mutex<SceneFile>>,
    editor: Entity<TextareaState>,
    name: Entity<InputState>,
    _events: [Subscription; 2],
}

impl OpenScene {
    fn new(
        name: &str,
        file: SceneFile,
        text: String,
        window: &mut Window,
        cx: &mut Context<WritingPage>,
    ) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = TextareaState::new(window, cx).placeholder("Begin…");
            editor.set_value(text, window, cx);
            // Carry on from the end, where the writing stopped.
            let end = editor.text().offset_to_position(editor.text().len());
            editor.set_cursor_position(end, window, cx);
            editor
        });
        let name = name.to_string();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let events = [
            cx.subscribe(&editor, |page, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    page.save_soon(SAVE_EVERY, cx);
                }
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
            _events: events,
        }
    }

    fn file(&self) -> MutexGuard<'_, SceneFile> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl WritingPage {
    pub fn open(folder: &Path, window: &mut Window, cx: &mut App) -> store::Result<Entity<Self>> {
        let project = OpenProject::open(folder)?;
        let current = project.last_scene();
        let scene = &project.scenes[current];
        let (file, text) = SceneFile::open(project.full_path(scene))?;
        Ok(cx.new(|cx| Self {
            scene: OpenScene::new(project.scenes[current].name(), file, text, window, cx),
            project,
            current,
            folded: HashSet::new(),
            notice: None,
            revision: 0,
            save_failed: false,
            name_is_old: false,
            saving: None,
        }))
    }

    fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.scene
            .editor
            .update(cx, |editor, cx| editor.focus(window, cx));
    }

    /// Saves in the background, so that typing never waits for the disk.
    /// Changes made while a save is waiting are included in it.
    fn save_soon(&mut self, wait: Duration, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }
        self.saving = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(wait).await;
            let Ok((file, text, revision)) = page.update(cx, |page, cx| {
                page.revision += 1;
                let text = page.scene.editor.read(cx).text().clone();
                (page.scene.file.clone(), text, page.revision)
            }) else {
                return;
            };
            let (result, words, text) = cx
                .background_spawn(async move {
                    let text = text.to_string();
                    let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
                    (file.save(&text, revision), count_words(&text), text)
                })
                .await;
            let _ = page.update(cx, |page, cx| {
                page.saving = None;
                let saved = page.after_save(result, words, cx);
                let newer_words = page.scene.editor.read(cx).value() != text.as_str();
                if !saved {
                    page.save_soon(TRY_AGAIN_AFTER, cx);
                } else if newer_words {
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
        let result = self.scene.file().save(&text, self.revision);
        let saved = self.after_save(result, count_words(&text), cx);
        if !saved {
            self.save_soon(TRY_AGAIN_AFTER, cx);
        }
        saved
    }

    fn after_save(
        &mut self,
        result: store::Result<()>,
        words: usize,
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
        self.project.scenes[self.current].words = words;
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
        self.name_is_old = true;
        self.notice = Some(
            "Another app changed this scene. Its version is untouched, and yours is now in a copy."
                .into(),
        );
    }

    fn show_scene(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let scene = &self.project.scenes[index];
        match SceneFile::open(self.project.full_path(scene)) {
            Ok((file, text)) => {
                self.scene = OpenScene::new(scene.name(), file, text, window, cx);
                self.current = index;
                self.notice = self.project.remember_scene(index).err();
            }
            Err(problem) => self.notice = Some(problem),
        }
        cx.notify();
    }

    fn choose_scene(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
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
        match self.project.rename_scene(self.current, &typed) {
            Ok(()) => {
                let path = self.project.full_path(&self.project.scenes[self.current]);
                self.scene.file().moved_to(path);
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

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div()
            .id("scenes")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(8.))
            .pt(px(4.));
        for (chapter, scenes) in self.project.chapters() {
            let folded = self.folded.contains(chapter);
            list = list.child(self.chapter_row(chapter, &scenes, folded, cx));
            if !folded {
                for index in scenes {
                    list = list.child(self.scene_row(index, cx));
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
        sidebar_row(SharedString::from(format!("chapter {chapter}")))
            .gap(px(6.))
            .child(icon(arrow).size(px(20.)).text_color(rgb(TEXT_MUTED)))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(with_commas(words as u32)),
            )
            .on_click(cx.listener(move |page, _, _, cx| {
                if !page.folded.remove(&chapter) {
                    page.folded.insert(chapter.clone());
                }
                cx.notify();
            }))
    }

    fn scene_row(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let open = index == self.current;
        let colour = if open { TEXT } else { TEXT_MUTED };
        sidebar_row(("scene", index))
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
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .child(self.project.scenes[index].name().to_string()),
            )
            .on_click(cx.listener(move |page, _, window, cx| page.choose_scene(index, window, cx)))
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
        div()
            .relative()
            .size_full()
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
                    .text_color(rgb(TEXT_MUTED))
                    .child(self.project.title().to_string())
                    .child(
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
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .px(px(12.))
                    .pb(px(12.))
                    .child(self.sidebar(cx))
                    .child(self.page()),
            )
            .children(self.notice.clone().map(|message| {
                div()
                    .absolute()
                    .bottom(px(24.))
                    .left(px(264.))
                    .right(px(24.))
                    .flex()
                    .justify_center()
                    .child(notice(message))
            }))
    }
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
