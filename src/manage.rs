//! Managing scenes in the sidebar: the right-click menu, renaming in place,
//! dragging, and deleting with Undo.

// Borrow Rust's way of measuring time.
use std::time::Duration;

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // the box to type in, and news from it,
    component::input::{InputEvent, InputState},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Borrow these from our own files:
use crate::{
    // a character that was deleted,
    cast::DeletedCharacter,
    // the storage code, and what it hands back for Undo,
    store::{self, Deleted},
    // our colours and shared pieces,
    style::*,
    // the way to put things in the Trash,
    trash::move_to_trash,
    // and the writing page, which all of this is part of.
    writing::WritingPage,
};

// How long the Undo message stays: 10 seconds.
const UNDO_FOR: Duration = Duration::from_secs(10);

/// A scene, by its path, or a chapter.
#[derive(Clone, PartialEq)]
// Something in the scene list.
pub enum Item {
    // A scene, by its path.
    Scene(String),
    // A chapter, by its path.
    Chapter(String),
}

// The right-click menu.
pub struct Menu {
    // What was right-clicked.
    pub item: Item,
    // Where on the screen it was.
    pub at: Point<Pixels>,
}

// A new name being typed.
pub struct Renaming {
    // What is being renamed.
    pub item: Item,
    // The box the name is typed in.
    pub field: Entity<InputState>,
    // Keeps us listening for news from it.
    _events: Subscription,
}

/// The scene being dragged, which is also drawn beside the pointer.
#[derive(Clone)]
// A scene being dragged.
pub struct Dragged {
    // Which scene it is.
    pub path: String,
    // The name to show while it moves.
    pub name: String,
}

// How it looks under the pointer.
impl Render for Dragged {
    // Draws this part of the page.
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Below the pointer, so it doesn't hide the line where it will land.
        div().pt(px(22.)).pl(px(14.)).child(
            // Start a box.
            div()
                // Make it 196 points wide.
                .w(px(196.))
                // Make it 36 points tall.
                .h(px(36.))
                // Leave 12 points inside it, on the left and right.
                .px(px(12.))
                // Lay its contents out in a line.
                .flex()
                // Line them up along the middle.
                .items_center()
                // Leave 8 points between them.
                .gap(px(8.))
                // Round its corners by 6 points.
                .rounded(px(6.))
                // Fill it with the chosen colour.
                .bg(color(SELECTED))
                // Give it a soft shadow.
                .shadow_lg()
                // Make the text or picture the main text colour.
                .text_color(color(TEXT))
                // Make the text 16 points in size.
                .text_size(px(16.))
                // Make the text fairly bold.
                .font_weight(FontWeight::SEMIBOLD)
                // A small page picture,
                .child(icon("icons/file-text.svg").size(px(20.)))
                // and the scene's name, cut short if it is long.
                .child(div().flex_1().truncate().child(self.name.clone())),
        )
    }
}

/// Where a dragged scene will go: in front of the scene `before`, or last in
/// the chapter.
#[derive(Clone, PartialEq)]
// Where a dragged scene would land.
pub struct Landing {
    // The chapter it would be in.
    pub chapter: String,
    // The scene it would go before. None means the end of the chapter.
    pub before: Option<String>,
}

/// What the sidebar is in the middle of.
#[derive(Default)]
// Everything that can be going on in the scene list.
pub struct Managing {
    // The right-click menu, if it is open.
    pub menu: Option<Menu>,
    // The name being typed, if there is one.
    pub renaming: Option<Renaming>,
    // The scene being dragged, if there is one.
    pub dragged: Option<String>,
    // Where it would land.
    pub landing: Option<Landing>,
    // What was just deleted, for Undo.
    pub deleted: Option<Deleted>,
    /// A character that Undo can still bring back. Only one of the two is kept.
    deleted_character: Option<DeletedCharacter>,
    /// The deleted scene was the open one, so Undo opens it again.
    reopen: Option<String>,
    // The timer that hides the Undo message.
    hide_undo: Option<Task<()>>,
}

// What the writing page can do with its scenes.
impl WritingPage {
    // Opens the right-click menu.
    pub fn open_menu(
        // This object, which we may change.
        &mut self,
        // What was right-clicked.
        item: Item,
        // Where the menu goes.
        at: Point<Pixels>,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // It gives nothing back.
    ) {
        // Leave the keyboard where it was, so Escape reaches the page.
        window.prevent_default();
        // Remember the menu and its place.
        self.managing.menu = Some(Menu { item, at });
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Closes the right-click menu.
    fn close_menu(&mut self, cx: &mut Context<Self>) {
        // Forget the menu.
        self.managing.menu = None;
        // Ask for this to be drawn again.
        cx.notify();
    }

    /// Escape closes the menu, or stops renaming. True if there was either.
    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A shorter name for what is going on in the list.
        let managing = &mut self.managing;
        // Close the menu, and note if it was open.
        let had = managing.menu.take().is_some()
            // Stop renaming, and note if we were.
            | managing.renaming.take().is_some()
            // Close the list of tags, and note if it was open.
            | std::mem::take(&mut self.listing_tags);
        // If any of them was open:
        if had {
            // Put the cursor back in the story.
            self.focus_editor(window, cx);
            // Ask for this to be drawn again.
            cx.notify();
        }
        // Say whether there was anything to close.
        had
    }

    // Turns a name in the list into a box to type in.
    fn start_renaming(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        // Close the menu it was picked from.
        self.managing.menu = None;
        // Find the name it has now:
        let name = match &item {
            // for a scene, look it up in the project,
            Item::Scene(path) => match self.project.position(path) {
                // and use its name,
                Some(index) => self.project.scenes[index].name().to_string(),
                // or stop if it is gone.
                None => return,
            },
            // For a chapter, use the last part of its path.
            Item::Chapter(chapter) => chapter.rsplit('/').next().unwrap_or_default().into(),
        };
        // Make a box with that name in it.
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        // In the box:
        field.update(cx, |field, cx| {
            // put the cursor there,
            field.focus(window, cx);
            // and select the name, so typing replaces it.
            field.select_all(window, cx);
        });
        // Listen to the box.
        let events = cx.subscribe_in(&field, window, |page, _, event, window, cx| match event {
            // When Enter is pressed:
            InputEvent::PressEnter { .. } => {
                // Use the new name.
                page.finish_renaming(window, cx);
                // Put the cursor back in the story.
                page.focus_editor(window, cx);
            }
            // Clicking somewhere else uses the name too.
            InputEvent::Blur => page.finish_renaming(window, cx),
            // Ignore anything else.
            _ => {}
        });
        // Remember that we are renaming:
        self.managing.renaming = Some(Renaming {
            // what it is,
            item,
            // and the box,
            field,
            // Go on listening for news from it.
            _events: events,
        });
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Gives the scene or chapter the name that was typed.
    fn finish_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Take what we were renaming. If there is nothing,
        let Some(Renaming { item, field, .. }) = self.managing.renaming.take() else {
            // Stop here.
            return;
        };
        // Ask for this to be drawn again.
        cx.notify();
        // Read what was typed.
        let typed = field.read(cx).value().to_string();
        // Make the change safely. What it is depends on the item:
        self.change(window, cx, |page, find| match &item {
            // for a scene, find it again,
            Item::Scene(path) => match find(page, path) {
                // and rename it.
                Some(index) => page.project.rename_scene(index, &typed),
                // If it is gone, there is nothing to do.
                None => Ok(()),
            },
            // For a chapter:
            Item::Chapter(chapter) => {
                // Rename its folder.
                let new = page.project.rename_chapter(chapter, &typed)?;
                // If the chapter was folded away,
                if page.folded.remove(chapter) {
                    // keep it folded under its new name.
                    page.folded.insert(new);
                }
                // Say that it worked.
                Ok(())
            }
        });
        // The name at the top may be the one that changed.
        self.name_is_old = true;
    }

    /// Notes where the dragged scene would land, for the line and the drop.
    pub fn drag_over(&mut self, dragged: &str, landing: Landing, cx: &mut Context<Self>) {
        // Only do something if the landing place has changed:
        if self.managing.landing.as_ref() != Some(&landing) {
            // Remember what is being dragged,
            self.managing.dragged = Some(dragged.to_string());
            // and where it would land.
            self.managing.landing = Some(landing);
            // Ask for this to be drawn again.
            cx.notify();
        }
    }

    // Puts a dragged scene where it was dropped.
    pub fn drop_scene(&mut self, dragged: &Dragged, window: &mut Window, cx: &mut Context<Self>) {
        // Nothing is being dragged now.
        self.managing.dragged = None;
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
        // Take the landing place. If there isn't one,
        let Some(landing) = self.managing.landing.take() else {
            // Stop here.
            return;
        };
        // Ask for this to be drawn again.
        cx.notify();
        // Make the change safely:
        self.change(window, cx, |page, find| {
            // Find the scene that was dragged. If it is gone,
            let Some(from) = find(page, &dragged.path) else {
                // Stop here: there is nothing to do.
                return Ok(());
            };
            // Find the scene it should go before.
            let before = landing.before.and_then(|path| find(page, &path));
            // If there isn't one, it goes at the end of the chapter:
            let before = before.unwrap_or_else(|| {
                // look at all the scenes,
                let scenes = &page.project.scenes;
                // find the last one in that chapter,
                let last = scenes.iter().rposition(|s| s.chapter() == landing.chapter);
                // and take the place after it.
                last.map_or(scenes.len(), |i| i + 1)
            });
            // In the project,
            page.project
                // move the scene there.
                .move_scene(from, &landing.chapter, before)
                // We only need to know whether it worked.
                .map(|_| ())
        });
    }

    /// Saves, makes a change to the project's files, then finds the open scene
    /// again, as it may have a new place or a new path.
    fn change(
        // This object, which we may change.
        &mut self,
        // The window we are in.
        window: &mut Window,
        // The connection to the app, for this object.
        cx: &mut Context<Self>,
        // The change to make. It is given a way to find scenes.
        make: impl FnOnce(&mut Self, &dyn Fn(&Self, &str) -> Option<usize>) -> store::Result<()>,
        // It gives nothing back.
    ) {
        // Saving can rename the open scene, so its old path has to lead to it.
        let open = self.project.scenes[self.current].path.clone();
        // If the words cannot be saved yet:
        if !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // A way to find a scene by its path. If it is the open one,
        let find = move |page: &Self, path: &str| match path == open {
            // we know where it is,
            true => Some(page.current),
            // and if not, look it up.
            false => page.project.position(path),
        };
        // Take a note of which file is open.
        let file = self.open_file();
        // Make the change.
        let result = make(self, &find);
        // Find the open scene again, as it may have moved.
        self.find_open_scene(file);
        // Show what went wrong, if anything did.
        self.notice = result.err();
        // Bring the numbers and tags up to date.
        self.show_progress(cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Moves a scene or a chapter to the Trash.
    fn delete(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        // Close the menu it was picked from.
        self.managing.menu = None;
        // Ask for this to be drawn again.
        cx.notify();
        // Work out whether the open scene is going too:
        let was_open = match &item {
            // it is, if it is the one being deleted,
            Item::Scene(path) => self.project.position(path) == Some(self.current),
            // or if it is in the chapter being deleted.
            Item::Chapter(chapter) => self.project.scenes[self.current].chapter() == chapter,
        };
        // If the words cannot be saved yet:
        if !self.leave(window, cx) {
            // Stop here.
            return;
        }
        // Saving may have given the open scene a new path.
        let open = self.project.scenes[self.current].path.clone();
        // Find the scene's place in the list:
        let index = match &item {
            // the open scene is where we are,
            Item::Scene(_) if was_open => Some(self.current),
            // another scene has to be looked up,
            Item::Scene(path) => self.project.position(path),
            // and a chapter doesn't need this.
            Item::Chapter(_) => None,
        };
        // Try to delete it:
        let result = match (&item, index) {
            // a scene that is gone needs nothing,
            (Item::Scene(_), None) => return,
            // a scene goes to the Trash,
            (Item::Scene(_), Some(index)) => self.project.delete_scene(index, move_to_trash),
            // and so does a chapter, with all its scenes.
            (Item::Chapter(chapter), _) => self.project.delete_chapter(chapter, move_to_trash),
        };
        // See if the open scene is still there:
        match self.project.position(&open) {
            // if it is, note its new place.
            Some(index) => self.current = index,
            // The open scene is gone, so show the one that took its place.
            None => {
                // If not, pick the scene that took its place, or the last one.
                let next = self.current.min(self.project.scenes.len() - 1);
                // Make that the open scene,
                self.current = next;
                // and show it.
                self.show_scene(next, window, cx);
            }
        }
        // See how the deleting went:
        match result {
            // If it worked:
            Ok(deleted) => {
                // Remember to open the scene again on Undo, if it was open.
                self.managing.reopen = was_open.then_some(open);
                // Keep what is needed for Undo.
                self.managing.deleted = Some(deleted);
                // Only the last thing can be brought back.
                self.managing.deleted_character = None;
                // Take the message away after a while.
                self.hide_undo_later(cx);
            }
            // If it failed, show the writer why.
            Err(problem) => self.notice = Some(problem),
        }
        // Bring the numbers and tags up to date.
        self.show_progress(cx);
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
    }

    // Takes the message with Undo away after a while.
    fn hide_undo_later(&mut self, cx: &mut Context<Self>) {
        // Start a job that waits:
        self.managing.hide_undo = Some(cx.spawn(async move |page, cx| {
            // wait a little.
            cx.background_executor().timer(UNDO_FOR).await;
            // Then, if the page is still there:
            let _ = page.update(cx, |page, cx| {
                // forget the scenes,
                page.managing.deleted = None;
                // and the character.
                page.managing.deleted_character = None;
                // Ask for this to be drawn again.
                cx.notify();
            });
        }));
    }

    /// A character went to the Trash, so offer to bring them back.
    pub fn character_deleted(&mut self, deleted: &DeletedCharacter, cx: &mut Context<Self>) {
        // Keep them.
        self.managing.deleted_character = Some(deleted.clone());
        // Only the last thing can be brought back.
        self.managing.deleted = None;
        // Take the message away after a while.
        self.hide_undo_later(cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Brings back what was just deleted.
    fn undo_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // If it was a character:
        if let Some(deleted) = self.managing.deleted_character.take() {
            // bring them back.
            let result = self
                // On their page,
                .characters
                // put them back.
                .update(cx, |page, cx| page.restore(&deleted, cx));
            // If that failed:
            if let Err(problem) = result {
                // say why,
                self.notice = Some(problem);
                // and keep them, so that it can be tried again.
                self.managing.deleted_character = Some(deleted);
                // The message stays until then.
                self.managing.hide_undo = None;
            }
            // Ask for this to be drawn again,
            cx.notify();
            // and stop here.
            return;
        }
        // Take what was deleted. If there is nothing,
        let Some(mut deleted) = self.managing.deleted.take() else {
            // Stop here.
            return;
        };
        // Take a note of which scene is open.
        let open = self.project.scenes[self.current].path.clone();
        // Bring the files back from the Trash.
        let result = self.project.restore(&mut deleted);
        // Find the open scene again, as the list has changed.
        self.current = self.project.position(&open).unwrap_or(self.current);
        // See how that went:
        match result {
            // If it worked:
            Ok(()) => {
                // Take the scene that was open before, if there was one.
                let reopen = self.managing.reopen.take();
                // If it can be found,
                if let Some(index) = reopen.and_then(|path| self.project.position(&path)) {
                    // open it again.
                    self.choose_scene(index, window, cx);
                }
            }
            // If it failed:
            Err(problem) => {
                // Show the writer what went wrong.
                self.notice = Some(problem);
                // Keep what isn't back yet, so Undo can be pressed again.
                self.managing.deleted = Some(deleted);
                // Stop the timer.
                self.managing.hide_undo = None;
            }
        }
        // Bring the numbers and tags up to date.
        self.show_progress(cx);
        // Put the cursor back in the story.
        self.focus_editor(window, cx);
        // Ask for this to be drawn again.
        cx.notify();
    }

    // Draws the right-click menu, if it is open.
    pub fn menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // Look at the menu, or draw nothing if there isn't one.
        let menu = self.managing.menu.as_ref()?;
        // Make a copy of the item for each choice.
        let (rename, delete) = (menu.item.clone(), menu.item.clone());
        // Draw it last, so that it is on top.
        Some(deferred(
            // Put it where the click was, but keep it inside the window.
            anchored().position(menu.at).snap_to_window().child(
                // The box behind the menu.
                popup()
                    // Name it “menu”.
                    .id("menu")
                    // Make it 180 points wide.
                    .w(px(180.))
                    // A click anywhere else closes it.
                    .on_mouse_down_out(cx.listener(|page, _, _, cx| page.close_menu(cx)))
                    // The first choice is Rename.
                    .child(menu_row("rename", "Rename").on_click(cx.listener(
                        // It turns the name into a box to type in.
                        move |page, _, window, cx| page.start_renaming(rename.clone(), window, cx),
                    )))
                    // A thin line between the two.
                    .child(div().mx(px(8.)).my(px(3.)).h(px(1.)).bg(color(LINE)))
                    // The second choice is Move to Trash.
                    .child(menu_row("delete", "Move to Trash").on_click(cx.listener(
                        // It deletes the scene or chapter.
                        move |page, _, window, cx| page.delete(delete.clone(), window, cx),
                    ))),
            ),
        ))
    }

    // Draws the message with the Undo button.
    pub fn undo_message(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        // Look at what was deleted, or draw nothing if there isn't anything.
        let scenes = self.managing.deleted.as_ref().map(|deleted| &deleted.name);
        // Or it was a character.
        let character = self
            // look at what we keep,
            .managing
            // if it is a character,
            .deleted_character
            // look at it, if there is one,
            .as_ref()
            // and take their name.
            .map(|deleted| &deleted.name);
        // Take the name, or draw nothing if there is none.
        let name = scenes.or(character)?;
        // Draw the message:
        Some(
            // Start a box.
            div()
                // Leave 18 points inside it, on the left.
                .pl(px(18.))
                // Leave 8 points inside it, on the right.
                .pr(px(8.))
                // Make it 44 points tall.
                .h(px(44.))
                // Lay its contents out in a line.
                .flex()
                // Line them up along the middle.
                .items_center()
                // Leave 24 points between them.
                .gap(px(24.))
                // Round its corners by 8 points.
                .rounded(px(8.))
                // Fill it with the panel colour.
                .bg(color(CARD))
                // Draw a thin line around it.
                .border_1()
                // Make that line the line colour.
                .border_color(color(LINE))
                // Give it a soft shadow.
                .shadow_lg()
                // Say what is in the Trash.
                .child(format!("“{name}” is in the Trash"))
                // Put this inside it:
                .child(
                    // Start a box.
                    div()
                        // Name it “undo”.
                        .id("undo")
                        // Let our tests find it.
                        .test_support()
                        // Leave 10 points inside it, on the left and right.
                        .px(px(10.))
                        // Leave 4 points inside it, above and below.
                        .py(px(4.))
                        // Round its corners by 6 points.
                        .rounded(px(6.))
                        // Show the hand pointer over it.
                        .cursor_pointer()
                        // Fill it with the pointed-at colour while the mouse is over it.
                        .hover(|style| style.bg(color(HOVER)))
                        // Make the text fairly bold.
                        .font_weight(FontWeight::SEMIBOLD)
                        // Write “Undo” in it.
                        .child("Undo")
                        // Clicking Undo brings it back.
                        .on_click(cx.listener(|page, _, window, cx| page.undo_delete(window, cx))),
                ),
        )
    }
}
