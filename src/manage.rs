//! Managing scenes in the sidebar: the right-click menu, renaming in place,
//! dragging, and deleting with Undo.

use std::time::Duration;

use gpui_kit::{
    component::input::{InputEvent, InputState},
    prelude::*,
    *,
};

use crate::{
    store::{self, Deleted},
    style::*,
    trash::move_to_trash,
    writing::WritingPage,
};

const UNDO_FOR: Duration = Duration::from_secs(10);

/// A scene, by its path, or a chapter.
#[derive(Clone, PartialEq)]
pub enum Item {
    Scene(String),
    Chapter(String),
}

pub struct Menu {
    pub item: Item,
    pub at: Point<Pixels>,
}

pub struct Renaming {
    pub item: Item,
    pub field: Entity<InputState>,
    _events: Subscription,
}

/// The scene being dragged, which is also drawn beside the pointer.
#[derive(Clone)]
pub struct Dragged {
    pub path: String,
    pub name: String,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Below the pointer, so it doesn't hide the line where it will land.
        div().pt(px(22.)).pl(px(14.)).child(
            div()
                .w(px(196.))
                .h(px(36.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(6.))
                .bg(rgb(SELECTED))
                .shadow_lg()
                .text_color(rgb(TEXT))
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon("icons/file-text.svg").size(px(20.)))
                .child(div().flex_1().truncate().child(self.name.clone())),
        )
    }
}

/// Where a dragged scene will go: in front of the scene `before`, or last in
/// the chapter.
#[derive(Clone, PartialEq)]
pub struct Landing {
    pub chapter: String,
    pub before: Option<String>,
}

/// What the sidebar is in the middle of.
#[derive(Default)]
pub struct Managing {
    pub menu: Option<Menu>,
    pub renaming: Option<Renaming>,
    pub dragged: Option<String>,
    pub landing: Option<Landing>,
    pub deleted: Option<Deleted>,
    /// The deleted scene was the open one, so Undo opens it again.
    reopen: Option<String>,
    hide_undo: Option<Task<()>>,
}

impl WritingPage {
    pub fn open_menu(
        &mut self,
        item: Item,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Leave the keyboard where it was, so Escape reaches the page.
        window.prevent_default();
        self.managing.menu = Some(Menu { item, at });
        cx.notify();
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.managing.menu = None;
        cx.notify();
    }

    /// Escape closes the menu, or stops renaming. True if there was either.
    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let managing = &mut self.managing;
        let had = managing.menu.take().is_some() | managing.renaming.take().is_some();
        if had {
            self.focus_editor(window, cx);
            cx.notify();
        }
        had
    }

    fn start_renaming(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        self.managing.menu = None;
        let name = match &item {
            Item::Scene(path) => match self.project.position(path) {
                Some(index) => self.project.scenes[index].name().to_string(),
                None => return,
            },
            Item::Chapter(chapter) => chapter.rsplit('/').next().unwrap_or_default().into(),
        };
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        let events = cx.subscribe_in(&field, window, |page, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                page.finish_renaming(window, cx);
                page.focus_editor(window, cx);
            }
            InputEvent::Blur => page.finish_renaming(window, cx),
            _ => {}
        });
        self.managing.renaming = Some(Renaming {
            item,
            field,
            _events: events,
        });
        cx.notify();
    }

    fn finish_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Renaming { item, field, .. }) = self.managing.renaming.take() else {
            return;
        };
        cx.notify();
        let typed = field.read(cx).value().to_string();
        self.change(window, cx, |page, find| match &item {
            Item::Scene(path) => match find(page, path) {
                Some(index) => page.project.rename_scene(index, &typed),
                None => Ok(()),
            },
            Item::Chapter(chapter) => {
                let new = page.project.rename_chapter(chapter, &typed)?;
                if page.folded.remove(chapter) {
                    page.folded.insert(new);
                }
                Ok(())
            }
        });
        // The name at the top may be the one that changed.
        self.name_is_old = true;
    }

    /// Notes where the dragged scene would land, for the line and the drop.
    pub fn drag_over(&mut self, dragged: &str, landing: Landing, cx: &mut Context<Self>) {
        if self.managing.landing.as_ref() != Some(&landing) {
            self.managing.dragged = Some(dragged.to_string());
            self.managing.landing = Some(landing);
            cx.notify();
        }
    }

    pub fn drop_scene(&mut self, dragged: &Dragged, window: &mut Window, cx: &mut Context<Self>) {
        self.managing.dragged = None;
        self.focus_editor(window, cx);
        let Some(landing) = self.managing.landing.take() else {
            return;
        };
        cx.notify();
        self.change(window, cx, |page, find| {
            let Some(from) = find(page, &dragged.path) else {
                return Ok(());
            };
            let before = landing.before.and_then(|path| find(page, &path));
            let before = before.unwrap_or_else(|| {
                let scenes = &page.project.scenes;
                let last = scenes.iter().rposition(|s| s.chapter() == landing.chapter);
                last.map_or(scenes.len(), |i| i + 1)
            });
            page.project
                .move_scene(from, &landing.chapter, before)
                .map(|_| ())
        });
    }

    /// Saves, makes a change to the project's files, then finds the open scene
    /// again, as it may have a new place or a new path.
    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        make: impl FnOnce(&mut Self, &dyn Fn(&Self, &str) -> Option<usize>) -> store::Result<()>,
    ) {
        // Saving can rename the open scene, so its old path has to lead to it.
        let open = self.project.scenes[self.current].path.clone();
        if !self.leave(window, cx) {
            return;
        }
        let find = move |page: &Self, path: &str| match path == open {
            true => Some(page.current),
            false => page.project.position(path),
        };
        let file = self.open_file();
        let result = make(self, &find);
        self.find_open_scene(file);
        self.notice = result.err();
        self.show_progress(cx);
        cx.notify();
    }

    fn delete(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        self.managing.menu = None;
        cx.notify();
        let was_open = match &item {
            Item::Scene(path) => self.project.position(path) == Some(self.current),
            Item::Chapter(chapter) => self.project.scenes[self.current].chapter() == chapter,
        };
        if !self.leave(window, cx) {
            return;
        }
        // Saving may have given the open scene a new path.
        let open = self.project.scenes[self.current].path.clone();
        let index = match &item {
            Item::Scene(_) if was_open => Some(self.current),
            Item::Scene(path) => self.project.position(path),
            Item::Chapter(_) => None,
        };
        let result = match (&item, index) {
            (Item::Scene(_), None) => return,
            (Item::Scene(_), Some(index)) => self.project.delete_scene(index, move_to_trash),
            (Item::Chapter(chapter), _) => self.project.delete_chapter(chapter, move_to_trash),
        };
        match self.project.position(&open) {
            Some(index) => self.current = index,
            // The open scene is gone, so show the one that took its place.
            None => {
                let next = self.current.min(self.project.scenes.len() - 1);
                self.current = next;
                self.show_scene(next, window, cx);
            }
        }
        match result {
            Ok(deleted) => {
                self.managing.reopen = was_open.then_some(open);
                self.managing.deleted = Some(deleted);
                self.managing.hide_undo = Some(cx.spawn(async move |page, cx| {
                    cx.background_executor().timer(UNDO_FOR).await;
                    let _ = page.update(cx, |page, cx| {
                        page.managing.deleted = None;
                        cx.notify();
                    });
                }));
            }
            Err(problem) => self.notice = Some(problem),
        }
        self.show_progress(cx);
        self.focus_editor(window, cx);
    }

    fn undo_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut deleted) = self.managing.deleted.take() else {
            return;
        };
        let open = self.project.scenes[self.current].path.clone();
        let result = self.project.restore(&mut deleted);
        self.current = self.project.position(&open).unwrap_or(self.current);
        match result {
            Ok(()) => {
                let reopen = self.managing.reopen.take();
                if let Some(index) = reopen.and_then(|path| self.project.position(&path)) {
                    self.choose_scene(index, window, cx);
                }
            }
            Err(problem) => {
                self.notice = Some(problem);
                // Keep what isn't back yet, so Undo can be pressed again.
                self.managing.deleted = Some(deleted);
                self.managing.hide_undo = None;
            }
        }
        self.show_progress(cx);
        self.focus_editor(window, cx);
        cx.notify();
    }

    pub fn menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.managing.menu.as_ref()?;
        let (rename, delete) = (menu.item.clone(), menu.item.clone());
        Some(deferred(
            anchored().position(menu.at).snap_to_window().child(
                div()
                    .id("menu")
                    .occlude()
                    .w(px(180.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .bg(rgb(HOVER))
                    .border_1()
                    .border_color(rgb(LINE))
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|page, _, _, cx| page.close_menu(cx)))
                    .child(menu_row("rename", "Rename").on_click(cx.listener(
                        move |page, _, window, cx| page.start_renaming(rename.clone(), window, cx),
                    )))
                    .child(div().mx(px(8.)).my(px(3.)).h(px(1.)).bg(rgb(LINE)))
                    .child(menu_row("delete", "Move to Trash").on_click(cx.listener(
                        move |page, _, window, cx| page.delete(delete.clone(), window, cx),
                    ))),
            ),
        ))
    }

    pub fn undo_message(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let deleted = self.managing.deleted.as_ref()?;
        Some(
            div()
                .pl(px(18.))
                .pr(px(8.))
                .h(px(44.))
                .flex()
                .items_center()
                .gap(px(24.))
                .rounded(px(8.))
                .bg(rgb(CARD))
                .border_1()
                .border_color(rgb(LINE))
                .shadow_lg()
                .child(format!("“{}” is in the Trash", deleted.name))
                .child(
                    div()
                        .id("undo")
                        .test_support()
                        .px(px(10.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(HOVER)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Undo")
                        .on_click(cx.listener(|page, _, window, cx| page.undo_delete(window, cx))),
                ),
        )
    }
}

fn menu_row(id: &'static str, label: &'static str) -> impl Clickable {
    div()
        .id(id)
        .test_support()
        .h(px(34.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(SELECTED)))
        .child(label)
}
