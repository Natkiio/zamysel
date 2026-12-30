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

    println!("write_a_scene: ok");
}
