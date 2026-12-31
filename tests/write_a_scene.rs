//! Uses Zamysel the way a writer does, in a window that isn't shown.
//! Pictures of each step go into `target/screenshots`.

use std::{fs, path::Path, sync::Arc, time::Duration};

use gpui_kit::{test::TestWindowExt, *};
use zamysel::{
    app::{Zamysel, bind_keys},
    store::Library,
    style::{Icons, set_theme},
};

struct Writer {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
}

impl Writer {
    fn opens_zamysel(folder: &Path) -> Self {
        let mut cx = HeadlessAppContext::with_platform(
            platform::current_platform(true).text_system(),
            Arc::new(Icons),
            platform::current_headless_renderer,
        );
        cx.update(|cx| {
            gpui_kit::init(cx);
            set_theme(cx);
            bind_keys(cx);
        });
        let library = Library::new(folder);
        let window = cx
            .open_window(size(px(1200.), px(820.)), |window, cx| {
                cx.new(|cx| Zamysel::new(library, window, cx))
            })
            .unwrap()
            .into();
        Self { cx, window }
    }

    fn acts(&mut self, act: impl FnOnce(&mut Window, &mut App)) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx);
                window.render_frame(cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn clicks(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        self.acts(|window, cx| window.click(id, cx));
    }

    fn right_clicks(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        self.acts(|window, cx| window.right_click(id, cx));
    }

    /// Picks up `from` and stops over `to`: 0 is its top edge, 1 its bottom.
    fn drags(&mut self, from: impl Into<ElementId>, to: impl Into<ElementId>, down: f32) {
        let (from, to) = (from.into(), to.into());
        self.acts(|window, cx| {
            let (from, to) = (window.find(from).bounds(), window.find(to).bounds());
            let to = point(to.center().x, to.top() + to.size.height * down);
            window.drag(from.center(), to, cx);
        });
    }

    fn types(&mut self, text: &str) {
        self.acts(|window, cx| window.input(text, cx));
    }

    fn presses(&mut self, key: &str) {
        self.acts(|window, cx| window.press(key, cx));
    }

    fn waits(&mut self, seconds: u64) {
        self.cx.advance_clock(Duration::from_secs(seconds));
        self.cx.run_until_parked();
    }

    fn sees(&mut self, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        let mut found = false;
        self.acts(|window, _| found = window.try_find(id).is_some());
        found
    }

    /// The first and last rows of bright text, in points from the top.
    fn bright_rows(&mut self) -> (f32, f32) {
        self.acts(|_, _| {});
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        let scale = picture.height() as f32 / 820.;
        let mut rows = picture
            .enumerate_rows()
            .filter(|(_, row)| {
                row.clone()
                    .any(|(_, _, p)| p.0[..3].iter().all(|&c| c > 235))
            })
            .map(|(y, _)| y as f32 / scale);
        let first = rows.next().expect("some bright text");
        (first, rows.last().unwrap_or(first))
    }

    /// The bright paragraph is one line, in the middle of the window.
    fn line_is_in_the_middle(&mut self, when: &str) {
        let (top, bottom) = self.bright_rows();
        assert!(
            bottom - top < 29.,
            "{when}: one bright line, not {top} to {bottom}"
        );
        let middle = (top + bottom) / 2.;
        assert!(
            (middle - 410.).abs() < 6.,
            "{when}: the line is at {middle}"
        );
    }

    fn scrolls(&mut self, by: f32) {
        self.acts(|window, cx| {
            let position = point(px(600.), px(500.));
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    ..Default::default()
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(by))),
                    ..Default::default()
                }),
                cx,
            );
        });
    }

    fn takes_picture(&mut self, name: &str) {
        self.acts(|_, _| {});
        fs::create_dir_all("target/screenshots").unwrap();
        self.cx
            .capture_screenshot(self.window)
            .unwrap()
            .save(format!("target/screenshots/{name}.png"))
            .unwrap();
    }
}

fn main() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("Zamysel");
    let book = library.join("The Clockmaker");
    let read = |file: &str| fs::read_to_string(book.join(file)).unwrap();
    let mut writer = Writer::opens_zamysel(&library);
    writer.takes_picture("1-first-time");

    // Cancelling makes nothing.
    writer.clicks("new-project");
    writer.types("Oops");
    writer.presses("escape");
    assert!(!writer.sees("create"), "Escape closes the window");
    assert!(!library.exists());

    // Make a project and begin writing, without touching the mouse.
    writer.clicks("new-project");
    writer.types("The Clockmaker");
    writer.takes_picture("2-new-project");
    writer.presses("enter");
    writer.takes_picture("3-begin");
    writer.types("“You told her,” Anna said. She had not taken off her coat.");
    writer.presses("enter");
    writer.presses("enter");
    writer.types("Pyotr kept his eyes on the clock he was mending. There were eleven others on the wall behind him, and no two of them agreed.");
    writer.waits(2);
    let scene = read("Chapter 1/Scene 1.md");
    assert!(scene.starts_with("“You told her,” Anna said."));
    assert!(scene.ends_with("coat.\n\nPyotr kept his eyes on the clock he was mending. There were eleven others on the wall behind him, and no two of them agreed."));

    // Typing during a save is saved too.
    writer.types(" One");
    writer.waits(1);
    writer.types(" more.");
    writer.waits(2);
    assert!(read("Chapter 1/Scene 1.md").ends_with("agreed. One more."));

    // A second scene. Leaving straight after typing loses nothing.
    writer.types(" Last words.");
    writer.presses("cmd-n");
    assert!(read("Chapter 1/Scene 1.md").ends_with("Last words."));
    writer.types("The kitchen was cold.");
    writer.clicks(("scene", 0usize));
    assert_eq!(read("Chapter 1/Scene 2.md"), "The kitchen was cold.");
    writer.types(" Back again.");
    writer.clicks("add-chapter");
    assert!(read("Chapter 1/Scene 1.md").ends_with("Last words. Back again."));
    writer.types("Chapter two begins.");

    // Rename the open scene by typing over its name.
    writer.clicks("scene-name");
    writer.presses("cmd-a");
    writer.types("Arrival");
    writer.presses("enter");
    assert_eq!(read("Chapter 2/Arrival.md"), "Chapter two begins.");
    assert!(!book.join("Chapter 2/Scene 1.md").exists());
    writer.types(" It rained.");

    // The idea and notes, in the panel on the right.
    writer.clicks("idea");
    writer.types("Anna confronts Pyotr for telling. She comes in angry, and leaves knowing it was her own fault.");
    writer.clicks("add-note");
    writer.types("Whose is the twelfth clock?");
    writer.clicks("add-note");
    writer.types("Check: would the trams still be running this late?");
    writer.waits(2);
    let notes = read("Scene notes/Chapter 2/Arrival.md");
    assert!(notes.starts_with("## The idea\n\nAnna confronts Pyotr"));
    assert_eq!(notes.matches("## Note\n").count(), 2);
    writer.takes_picture("4-writing");

    // Stats and Goals are folded until they're wanted.
    let settings = || read("zamysel.toml");
    let scene_notes = || read("Scene notes/Chapter 2/Arrival.md");
    assert!(!writer.sees("scene-goal"));
    writer.clicks("stats");
    writer.clicks("goals");
    writer.clicks("scene-goal");
    writer.types("800");
    writer.clicks("project-goal");
    writer.types("10000");
    writer.clicks("deadline");
    writer.types("07/08/2027");
    writer.presses("enter");
    writer.waits(2);
    assert!(scene_notes().starts_with("## Goal\n\n800\n\n## The idea"));
    assert!(settings().contains("goal = 10000"));
    assert!(settings().contains("deadline = \"2027-08-07\""));
    writer.takes_picture("4b-goals");
    // Letters aren't a goal, so the old one stays. Clearing the field removes it.
    writer.clicks("scene-goal");
    writer.presses("cmd-a");
    writer.types("lots");
    writer.waits(2);
    assert!(scene_notes().starts_with("## Goal\n\n800\n\n## The idea"));
    writer.presses("cmd-a");
    writer.presses("backspace");
    writer.presses("enter");
    writer.waits(2);
    assert!(!scene_notes().contains("## Goal"));
    writer.clicks("scene-goal");
    writer.types("800");
    writer.presses("enter");
    // The next scene has no goal of its own, and this one keeps its goal.
    writer.clicks(("scene", 0usize));
    writer.takes_picture("4c-no-goal");
    writer.types(" ");
    writer.waits(2);
    assert!(!book.join("Scene notes/Chapter 1").exists());
    writer.clicks(("scene", 2usize));
    assert!(scene_notes().starts_with("## Goal\n\n800"));
    writer.clicks("scene-goal");
    writer.presses("enter");
    writer.waits(2);
    assert!(scene_notes().starts_with("## Goal\n\n800"));
    writer.clicks("goals");
    writer.clicks("stats");

    // Notes follow a rename, and stay with their own scene.
    writer.clicks("scene-name");
    writer.presses("cmd-a");
    writer.types("The Argument");
    writer.presses("enter");
    writer.clicks(("note", 0usize));
    writer.presses("cmd-right");
    writer.types("!");
    writer.clicks(("scene", 0usize));
    assert!(read("Scene notes/Chapter 2/The Argument.md").contains("clock?!"));
    assert!(!book.join("Scene notes/Chapter 2/Arrival.md").exists());
    assert!(
        !writer.sees(("note", 0usize)),
        "another scene has its own notes"
    );
    assert!(!book.join("Scene notes/Chapter 1").exists());
    writer.clicks(("scene", 2usize));
    assert!(writer.sees(("note", 1usize)));
    writer.clicks("scene-name");
    writer.presses("cmd-a");
    writer.types("Arrival");
    writer.presses("enter");

    // Another app changes the notes while they're open. Both are kept.
    let notes = book.join("Scene notes/Chapter 2/Arrival.md");
    fs::write(&notes, "## Note\n\nFrom Obsidian.\n").unwrap();
    writer.clicks(("note", 0usize));
    writer.presses("cmd-right");
    writer.types("?");
    writer.waits(2);
    assert!(
        fs::read_to_string(&notes)
            .unwrap()
            .contains("From Obsidian.")
    );
    let ours = notes.with_file_name("Arrival (Zamysel copy).md");
    let ours_text = fs::read_to_string(&ours).unwrap();
    assert!(ours_text.contains("twelfth clock?!?"), "{ours_text}");
    // Put things back for the rest of the story.
    writer.clicks(("scene", 0usize));
    fs::rename(&ours, &notes).unwrap();
    writer.clicks(("scene", 2usize));

    // The panel closes, and stays closed next time.
    writer.clicks("toggle-panel");
    assert!(!writer.sees("scene-panel"));

    // Home shows it, and Carry on writing goes back to the same place.
    writer.clicks("home");
    assert_eq!(
        read("Chapter 2/Arrival.md"),
        "Chapter two begins. It rained."
    );
    writer.takes_picture("5-home");
    writer.clicks("carry-on");
    assert!(!writer.sees("scene-panel"));
    writer.clicks("toggle-panel");
    assert!(writer.sees(("note", 1usize)));
    writer.types(" It stopped.");
    writer.waits(2);
    assert!(read("Chapter 2/Arrival.md").ends_with("It rained. It stopped."));

    // Another app edits the file while it's open here. Both versions are kept.
    fs::write(book.join("Chapter 2/Arrival.md"), "From Obsidian.").unwrap();
    writer.types(" Mine.");
    writer.waits(2);
    assert_eq!(read("Chapter 2/Arrival.md"), "From Obsidian.");
    assert!(read("Chapter 2/Arrival (Zamysel copy).md").ends_with("It stopped. Mine."));
    writer.takes_picture("6-copy");
    assert!(read("Scene notes/Chapter 2/Arrival (Zamysel copy).md").contains("## Goal\n\n800"));
    let copied = read("Scene notes/Chapter 2/Arrival (Zamysel copy).md");
    assert_eq!(copied, read("Scene notes/Chapter 2/Arrival.md"));
    writer.clicks("home");
    assert!(writer.sees("carry-on"), "a copy doesn't stop you leaving");

    // The same, but leaving before the save has had time to notice.
    writer.clicks("carry-on");
    fs::write(book.join("Chapter 2/Arrival (Zamysel copy).md"), "Again.").unwrap();
    writer.types(" Quick.");
    writer.clicks("home");
    assert!(writer.sees("carry-on"));
    assert_eq!(read("Chapter 2/Arrival (Zamysel copy).md"), "Again.");
    assert!(read("Chapter 2/Arrival (Zamysel copy 2).md").ends_with("Mine. Quick."));

    manages_scenes();
    writes_in_typewriter_mode();
    tags_scenes();
    println!("write_a_scene: ok");
}

/// Renames, reorders, deletes and brings back scenes and chapters.
fn manages_scenes() {
    let dir = tempfile::tempdir().unwrap();
    let trash = dir.path().join("Trash");
    fs::create_dir(&trash).unwrap();
    // SAFETY: nothing else is running that reads the environment.
    unsafe { std::env::set_var("ZAMYSEL_TRASH", &trash) };
    let library = dir.path().join("Zamysel");
    let book = library.join("Book");
    let read = |file: &str| fs::read_to_string(book.join(file)).unwrap();
    let mut writer = Writer::opens_zamysel(&library);
    writer.clicks("new-project");
    writer.types("Book");
    writer.presses("enter");
    writer.types("First.");
    writer.clicks("idea");
    writer.types("An idea.");
    writer.presses("cmd-n");
    writer.types("Second.");
    writer.clicks("add-chapter");
    writer.types("Third.");
    let order = || -> Vec<String> {
        let settings: toml::Table = read("zamysel.toml").parse().unwrap();
        let order = settings["order"].as_array().unwrap();
        order
            .iter()
            .map(|path| path.as_str().unwrap().into())
            .collect()
    };
    assert_eq!(
        order(),
        [
            "Chapter 1/Scene 1.md",
            "Chapter 1/Scene 2.md",
            "Chapter 2/Scene 1.md"
        ]
    );

    // Rename a scene that isn't open. Escape leaves it alone.
    writer.right_clicks(("scene", 0usize));
    writer.takes_picture("7-menu");
    writer.presses("escape");
    assert!(!writer.sees("rename"));
    writer.right_clicks(("scene", 0usize));
    writer.clicks("rename");
    writer.types("No");
    writer.presses("escape");
    writer.right_clicks(("scene", 0usize));
    writer.clicks("rename");
    writer.takes_picture("8-rename");
    writer.types("Arrival");
    writer.presses("enter");
    assert_eq!(read("Chapter 1/Arrival.md"), "First.");
    assert!(read("Scene notes/Chapter 1/Arrival.md").contains("An idea."));

    // Rename the open scene, then its chapter. Typing goes on being saved.
    writer.types(" More.");
    writer.right_clicks(("scene", 2usize));
    writer.clicks("rename");
    writer.types("The Letter");
    writer.presses("enter");
    writer.types(" And more.");
    writer.right_clicks("chapter Chapter 2");
    writer.clicks("rename");
    writer.types("Winter");
    writer.presses("enter");
    writer.types(" Still.");
    writer.waits(2);
    assert_eq!(
        read("Winter/The Letter.md"),
        "Third. More. And more. Still."
    );
    assert!(!book.join("Chapter 2").exists());

    // Drag the open scene to the top half of the first scene.
    writer.drags(("scene", 2usize), ("scene", 0usize), 0.2);
    assert_eq!(
        order(),
        [
            "Chapter 1/The Letter.md",
            "Chapter 1/Arrival.md",
            "Chapter 1/Scene 2.md"
        ]
    );
    writer.types(" Moved.");
    writer.waits(2);
    assert!(read("Chapter 1/The Letter.md").ends_with("Still. Moved."));
    assert_eq!(
        read("Chapter 1/Arrival.md"),
        "First.",
        "only the open scene changed"
    );
    // And below the last one.
    writer.drags(("scene", 1usize), ("scene", 2usize), 0.8);
    assert_eq!(
        order(),
        [
            "Chapter 1/The Letter.md",
            "Chapter 1/Scene 2.md",
            "Chapter 1/Arrival.md"
        ]
    );

    // Delete the open scene straight after typing, then undo.
    writer.types(" Last.");
    writer.right_clicks(("scene", 0usize));
    writer.clicks("delete");
    writer.takes_picture("9-deleted");
    assert_eq!(order(), ["Chapter 1/Scene 2.md", "Chapter 1/Arrival.md"]);
    let in_trash = trash.join("The Letter/Chapter 1/The Letter.md");
    assert!(
        fs::read_to_string(in_trash)
            .unwrap()
            .ends_with("Moved. Last.")
    );
    writer.types(" Here.");
    writer.clicks("undo");
    assert_eq!(read("Chapter 1/Scene 2.md"), "Second. Here.");
    assert_eq!(order()[0], "Chapter 1/The Letter.md");
    writer.types(" Back.");
    writer.waits(2);
    assert!(read("Chapter 1/The Letter.md").ends_with("Moved. Last. Back."));

    // The message goes by itself, and the last chapter can't be deleted.
    writer.right_clicks(("scene", 2usize));
    writer.clicks("delete");
    assert!(writer.sees("undo"));
    writer.waits(11);
    assert!(!writer.sees("undo"));
    writer.right_clicks("chapter Chapter 1");
    writer.clicks("delete");
    assert_eq!(order().len(), 2);

    // Delete a whole chapter while writing in it.
    writer.clicks("add-chapter");
    writer.types("Other.");
    writer.right_clicks("chapter Chapter 2");
    writer.clicks("delete");
    assert!(!book.join("Chapter 2").exists());
    writer.types(" Safe.");
    writer.waits(2);
    assert!(read("Chapter 1/Scene 2.md").ends_with("Here. Safe."));
    assert!(
        !book.join("Chapter 2").exists(),
        "a deleted scene stays deleted"
    );
}

/// The current line stays in the middle, and only its paragraph is bright.
fn writes_in_typewriter_mode() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("Zamysel");
    let scene = library.join("Book/Chapter 1/Scene 1.md");
    let mut writer = Writer::opens_zamysel(&library);
    writer.clicks("new-project");
    writer.types("Book");
    writer.presses("enter");
    writer.presses("cmd-shift-t");
    assert!(writer.sees("typewriter"));
    assert!(
        !writer.sees("add-scene") && !writer.sees("idea"),
        "both panels hide"
    );
    writer.types("The first line.");
    writer.line_is_in_the_middle("at the start");

    // A scene much taller than the window.
    let long = "She counted the clocks again, and got twelve. ".repeat(6);
    for _ in 0..12 {
        writer.presses("enter");
        writer.types(&long);
    }
    writer.presses("enter");
    writer.types("The last line.");
    writer.line_is_in_the_middle("at the end");
    writer.presses("cmd-up");
    writer.line_is_in_the_middle("back at the start");
    writer.presses("down");
    let (top, bottom) = writer.bright_rows();
    assert!(
        top > 395. && bottom - top > 60.,
        "a whole paragraph is bright: {top} to {bottom}"
    );
    writer.presses("cmd-down");
    writer.line_is_in_the_middle("back at the end");

    // Scrolling by hand works, and stops at the ends. Writing comes back.
    writer.scrolls(200.);
    let (top, _) = writer.bright_rows();
    assert!((top - 602.).abs() < 12., "scrolled down to {top}");
    writer.scrolls(-9000.);
    writer.line_is_in_the_middle("scrolled to the end");
    writer.scrolls(150.);
    writer.types("!");
    writer.line_is_in_the_middle("writing after scrolling");

    // Clicking doesn't move the text.
    writer.acts(|window, cx| {
        let middle = window.find("typewriter").bounds().size.center();
        window.click_at("typewriter", middle - point(px(0.), px(120.)), cx);
    });
    let (top, bottom) = writer.bright_rows();
    assert!(
        top < 330. && bottom < 400.,
        "the paragraph clicked is bright: {top} to {bottom}"
    );
    writer.presses("cmd-down");
    writer.takes_picture("11-typewriter");
    writer.waits(2);
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .ends_with("The last line.!")
    );

    // It's remembered, and the same keys turn it off.
    writer.presses("cmd-shift-h");
    let mut writer = Writer::opens_zamysel(&library);
    writer.clicks("carry-on");
    writer.line_is_in_the_middle("opened again");
    writer.presses("cmd-shift-t");
    assert!(writer.sees("add-scene") && writer.sees("idea"));
    writer.types(" More.");
    writer.takes_picture("12-typewriter-off");
    writer.waits(2);
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .ends_with("The last line.! More.")
    );
}

/// Adds and removes tags, and finds the scenes that have one.
fn tags_scenes() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("Zamysel");
    let book = library.join("Book");
    let notes =
        |file: &str| fs::read_to_string(book.join("Scene notes").join(file)).unwrap_or_default();
    let mut writer = Writer::opens_zamysel(&library);
    writer.clicks("new-project");
    writer.types("Book");
    writer.presses("enter");
    writer.types("One.");
    assert!(!writer.sees("all-tags"), "no button until there are tags");

    // Several in a row, then Escape goes back to the story.
    writer.clicks("add-tag");
    writer.types("needs work");
    writer.presses("enter");
    writer.types("Anna, clocks");
    writer.presses("enter");
    writer.presses("escape");
    writer.types(" More.");
    writer.waits(2);
    assert_eq!(
        notes("Chapter 1/Scene 1.md"),
        "## Tags\n\nneeds work, Anna, clocks\n"
    );
    assert_eq!(
        fs::read_to_string(book.join("Chapter 1/Scene 1.md")).unwrap(),
        "One. More."
    );

    // In another scene, Enter picks the tag that's already used, however it's
    // typed. The arrow keys reach the new one.
    writer.presses("cmd-n");
    writer.types("Two.");
    writer.clicks("add-tag");
    writer.types("ANN");
    writer.takes_picture("13-adding-a-tag");
    writer.presses("enter");
    writer.types("clock");
    writer.presses("down");
    writer.presses("enter");
    writer.types("cl");
    writer.clicks(("suggestion", 0usize));
    writer.types("half typed");
    writer.clicks("add-note");
    writer.waits(2);
    assert_eq!(
        notes("Chapter 1/Scene 2.md"),
        "## Tags\n\nAnna, clock, clocks\n"
    );

    // Only the scenes with a tag. Chapters without any go.
    writer.clicks("add-chapter");
    writer.types("Three.");
    writer.clicks("add-tag");
    writer.types("needs");
    writer.presses("enter");
    writer.presses("enter");
    writer.clicks(("tag", 0usize));
    assert!(writer.sees(("scene", 0usize)) && writer.sees(("scene", 2usize)));
    assert!(!writer.sees(("scene", 1usize)));
    writer.takes_picture("14-one-tag");
    writer.right_clicks("chapter Chapter 1");
    assert!(!writer.sees("delete"), "it would delete a hidden scene");
    writer.drags(("scene", 0usize), ("scene", 2usize), 0.8);
    assert!(
        book.join("Chapter 1/Scene 1.md").exists(),
        "dragging is off"
    );
    writer.clicks("shown-tag");
    writer.types(" Found.");
    assert!(writer.sees(("scene", 1usize)));

    // Any tag can be found from the list of them all.
    writer.clicks("all-tags");
    assert!(writer.sees(("all-tags", 0usize)));
    writer.takes_picture("15-all-tags");
    writer.presses("escape");
    assert!(!writer.sees(("all-tags", 0usize)));
    writer.clicks("all-tags");
    writer.clicks(("all-tags", 0usize));
    assert!(!writer.sees(("all-tags", 0usize)) && !writer.sees(("scene", 2usize)));
    assert!(writer.sees(("scene", 0usize)) && writer.sees(("scene", 1usize)));

    // A new scene has no tags, so all the scenes come back.
    writer.presses("cmd-n");
    assert!(!writer.sees("shown-tag") && writer.sees(("scene", 2usize)));

    // Taking a tag off its last scene ends the search. The rest stay.
    writer.clicks(("scene", 1usize));
    writer.clicks(("tag", 1usize));
    assert!(writer.sees("shown-tag"));
    writer.clicks(("remove-tag", 1usize));
    assert!(!writer.sees("shown-tag"));
    writer.waits(2);
    assert_eq!(notes("Chapter 1/Scene 2.md"), "## Tags\n\nAnna, clocks\n");

    // They're there next time, and follow a scene to its new name.
    writer.right_clicks(("scene", 1usize));
    writer.clicks("rename");
    writer.types("The Shop");
    writer.presses("enter");
    writer.presses("cmd-shift-h");
    let mut writer = Writer::opens_zamysel(&library);
    writer.clicks("carry-on");
    assert!(writer.sees(("tag", 1usize)) && !writer.sees(("tag", 2usize)));
    assert_eq!(notes("Chapter 1/The Shop.md"), "## Tags\n\nAnna, clocks\n");
}
