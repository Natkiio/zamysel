//! Uses Zamysel the way a writer does, in a window that isn't shown.
//! Pictures of each step go into `target/screenshots`.

// Borrow files, places on the disk, sharing and time from Rust.
use std::{fs, path::Path, sync::Arc, time::Duration};

// Borrow the toolkit, and its way of testing windows.
use gpui_kit::{
    // what the Edit menu asks for,
    component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
    // the tools for tests,
    test::TestWindowExt,
    // and everything else at its top level.
    *,
};
// Borrow these from our own app:
use zamysel::{
    // the app and its keys,
    app::{DarkMode, LightMode, Zamysel, bind_keys},
    // the library, which finds the projects,
    store::Library,
    // the pictures and the colours.
    style::Icons,
};

// Someone who uses the app, for the test.
struct Writer {
    // The app they are using.
    cx: HeadlessAppContext,
    // The window they are looking at.
    window: AnyWindowHandle,
}

// What they can do.
impl Writer {
    // Opens Zamysel with the projects in this folder.
    fn opens_zamysel(folder: &Path) -> Self {
        // Start the app without a screen, with:
        let mut cx = HeadlessAppContext::with_platform(
            // the real letters,
            platform::current_platform(true).text_system(),
            // the real pictures,
            Arc::new(Icons),
            // and a way to draw that isn't shown.
            platform::current_headless_renderer,
        );
        // In the app:
        cx.update(|cx| {
            // Get the toolkit's ready-made pieces ready.
            gpui_kit::init(cx);
            // Turn on the shortcuts.
            bind_keys(cx);
        });
        // Use the folder as the library.
        let library = Library::new(folder, folder.with_file_name("projects.toml"));
        // In the app,
        let window = cx
            // open a window of the usual size,
            .open_window(size(px(1200.), px(820.)), |window, cx| {
                // with Zamysel in it.
                cx.new(|cx| Zamysel::new(library, window, cx))
            })
            // Fail the test if that went wrong.
            .unwrap()
            // Keep a simple handle on it.
            .into();
        // Hand back our writer.
        Self { cx, window }
    }

    // Does one thing, the way a person would.
    fn acts(&mut self, act: impl FnOnce(&mut Window, &mut App)) {
        // In the app,
        self.cx
            // in the window:
            .update_window(self.window, |_, window, cx| {
                // Draw the page first.
                window.render_frame(cx);
                // Do the thing.
                act(window, cx);
                // Draw what came of it.
                window.render_frame(cx);
            })
            // Fail the test if that went wrong.
            .unwrap();
        // Let everything that it started finish.
        self.cx.run_until_parked();
    }

    // Clicks something.
    fn clicks(&mut self, id: impl Into<ElementId>) {
        // Take its name.
        let id = id.into();
        // Click in the middle of it.
        self.acts(|window, cx| window.click(id, cx));
    }

    // Right-clicks something.
    fn right_clicks(&mut self, id: impl Into<ElementId>) {
        // Take its name.
        let id = id.into();
        // Right-click in the middle of it.
        self.acts(|window, cx| window.right_click(id, cx));
    }

    /// Picks up `from` and stops over `to`: 0 is its top edge, 1 its bottom.
    fn drags(&mut self, from: impl Into<ElementId>, to: impl Into<ElementId>, down: f32) {
        // Take both names.
        let (from, to) = (from.into(), to.into());
        // In the window:
        self.acts(|window, cx| {
            // Find where both of them are.
            let (from, to) = (window.find(from).bounds(), window.find(to).bounds());
            // Work out how far down on the second one to let go.
            let to = point(to.center().x, to.top() + to.size.height * down);
            // Drag from the first to there.
            window.drag(from.center(), to, cx);
        });
    }

    // Types something.
    fn types(&mut self, text: &str) {
        // Give the text to whatever has the cursor.
        self.acts(|window, cx| window.input(text, cx));
    }

    // Presses a key.
    fn presses(&mut self, key: &str) {
        // Press it.
        self.acts(|window, cx| window.press(key, cx));
    }

    // Waits some seconds, without really waiting.
    fn waits(&mut self, seconds: u64) {
        // Move the app's clock forward.
        self.cx.advance_clock(Duration::from_secs(seconds));
        // Let everything that was due happen.
        self.cx.run_until_parked();
    }

    // Tells whether something is on the page.
    fn sees(&mut self, id: impl Into<ElementId>) -> bool {
        // Take its name.
        let id = id.into();
        // Until we find it, the answer is no.
        let mut found = false;
        // Look for it.
        self.acts(|window, _| found = window.try_find(id).is_some());
        // Answer.
        found
    }

    /// Puts the mouse over something.
    fn points_at(&mut self, id: impl Into<ElementId>) {
        // Turn the name into the kind that the window knows.
        let id = id.into();
        // Do this in the window:
        self.acts(|window, cx| {
            // find the middle of it,
            let position = window.find(id).bounds().center();
            // and move the mouse there.
            window.dispatch_event(
                // This is a mouse that moves,
                PlatformInput::MouseMove(MouseMoveEvent {
                    // to there,
                    position,
                    // with no buttons down.
                    ..Default::default()
                }),
                // The window needs the app for this.
                cx,
            );
        });
    }

    /// Drags something sideways and lets go, like the edge of a panel.
    fn pulls(&mut self, id: impl Into<ElementId>, by: f32) {
        // Turn the name into the kind that the window knows.
        let id = id.into();
        // This is where the mouse is.
        let mut position = Point::default();
        // Do this in the window:
        self.acts(|window, cx| {
            // find the middle of it,
            position = window.find(id).bounds().center();
            // and press the button there.
            let down = MouseDownEvent {
                // This is the left one,
                button: MouseButton::Left,
                // in that place,
                position,
                // for the first time.
                click_count: 1,
                // Leave everything else as it normally is.
                ..Default::default()
            };
            // Send that to the window.
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
        });
        // Go there in two steps, as a hand would.
        for step in [by / 2., by] {
            // Do this in the window:
            self.acts(|window, cx| {
                // move the mouse,
                let moved = MouseMoveEvent {
                    // to the new place,
                    position: position + point(px(step), px(3.)),
                    // with the button still down.
                    pressed_button: Some(MouseButton::Left),
                    // Leave everything else as it normally is.
                    ..Default::default()
                };
                // and tell the window.
                window.dispatch_event(PlatformInput::MouseMove(moved), cx);
            });
        }
        // Take a picture while it is held.
        self.takes_picture("38-dragging");
        // Do this in the window:
        self.acts(|window, cx| {
            // let go of the button,
            let up = MouseUpEvent {
                // the left one,
                button: MouseButton::Left,
                // in the new place.
                position: position + point(px(by), px(3.)),
                // It was pressed once.
                click_count: 1,
                // Leave everything else as it normally is.
                ..Default::default()
            };
            // and tell the window.
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
        });
    }

    /// Where something begins and ends, from the left of the window.
    fn sides_of(&mut self, id: impl Into<ElementId>) -> (f32, f32) {
        // Turn the name into the kind that the window knows.
        let id = id.into();
        // Start with nothing.
        let mut sides = (0., 0.);
        // Do this in the window:
        self.acts(|window, _| {
            // find it,
            let bounds = window.find(id).bounds();
            // and note both sides.
            sides = (bounds.left().into(), bounds.right().into());
        });
        // Hand them back.
        sides
    }

    /// How far something is from the top of the window.
    fn place_of(&mut self, id: impl Into<ElementId>) -> Pixels {
        // Turn the name into the kind that the window knows.
        let id = id.into();
        // Start with nothing.
        let mut top = px(0.);
        // Find it in the window, and note its top edge.
        self.acts(|window, _| top = window.find(id).bounds().top());
        // Hand that back.
        top
    }

    /// What something says to screen readers.
    fn reads(&mut self, id: impl Into<ElementId>) -> String {
        // Turn the name into the kind that the window knows.
        let id = id.into();
        // Nothing is read yet.
        let mut text = String::new();
        // Look at what is on the page.
        self.acts(|window, _| {
            // Take its label.
            text = window.find(id).label().unwrap_or_default().to_string()
        });
        // Hand it back.
        text
    }

    /// The middle of the strongest found words, in points from the top.
    fn found_row(&mut self) -> Option<f32> {
        // Draw the page.
        self.acts(|_, _| {});
        // Take a picture of it.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // See how many dots there are to a point.
        let scale = picture.height() as f32 / 820.;
        // Find every row with that strong yellow in it:
        let rows = picture.enumerate_pixels().filter(|(_, _, dot)| {
            // take the colours of the dot,
            let [red, green, blue, _] = dot.0;
            // which has much red, less green and little blue.
            red > 215 && (150..200).contains(&green) && blue < 90
        });
        // Take how far down each is.
        let rows: Vec<_> = rows.map(|(_, y, _)| y as f32 / scale).collect();
        // The middle is between the first and the last.
        Some((rows.first()? + rows.last()?) / 2.)
    }

    /// The found words are in the middle of the window.
    fn found_is_in_the_middle(&mut self) {
        // Find them.
        let middle = self.found_row().expect("found words in sight");
        // Check that.
        assert!(
            // It may be off by a few points.
            (middle - 410.).abs() < 4.,
            // If it is further off, say where it is.
            "the found words are at {middle}"
        );
    }

    /// How long the scrollbar at the right edge is, in points.
    fn scrollbar(&mut self) -> f32 {
        // Draw the window first.
        self.acts(|_, _| {});
        // Take a picture of it.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // See how many dots there are in a point.
        let scale = picture.height() as f32 / 820.;
        // The scrollbar is this far from the left.
        let x = (1181. * scale) as u32;
        // This is the colour of the page beside it.
        let page = picture.get_pixel(x - 40, 0).0;
        // Go down along it, below the title bar.
        let rows = (44 * scale as u32)..picture.height();
        // Count the dots that aren't the colour of the page.
        let rows = rows.filter(|&y| picture.get_pixel(x, y).0 != page);
        // Turn that into points.
        rows.count() as f32 / scale
    }

    /// Whether the page is dark, going by its top left corner.
    fn page_is_dark(&mut self) -> bool {
        // Draw the page.
        self.acts(|_, _| {});
        // Take a picture of it.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // Look at one dot, away from everything else.
        picture.get_pixel(4, 4).0[0] < 100
    }

    /// The first and last rows of bright text, in points from the top.
    fn bright_rows(&mut self) -> (f32, f32) {
        // Draw the page.
        self.acts(|_, _| {});
        // Take a picture of it.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // See how many dots there are to a point.
        let scale = picture.height() as f32 / 820.;
        // Go through the picture
        let mut rows = picture
            // row by row,
            .enumerate_rows()
            // and keep the rows
            .filter(|(_, row)| {
                // where, looking at each dot,
                row.clone()
                    // at least one is almost white.
                    .any(|(_, _, p)| p.0[..3].iter().all(|&c| c > 235))
            })
            // Turn the row's number into points.
            .map(|(y, _)| y as f32 / scale);
        // Take the first one.
        let first = rows.next().expect("some bright text");
        // Hand back the first and the last.
        (first, rows.last().unwrap_or(first))
    }

    /// The bright paragraph is one line, in the middle of the window.
    fn line_is_in_the_middle(&mut self, when: &str) {
        // Find the bright rows.
        let (top, bottom) = self.bright_rows();
        // Check that this is true:
        assert!(
            // They should be no taller than one line,
            bottom - top < 29.,
            // or we say where they were.
            "{when}: one bright line, not {top} to {bottom}"
        );
        // Work out their middle.
        let middle = (top + bottom) / 2.;
        // Check that this is true:
        assert!(
            // It should be in the middle of the window,
            (middle - 410.).abs() < 6.,
            // or we say where it was.
            "{when}: the line is at {middle}"
        );
    }

    // Scrolls by this much, with the mouse over the text.
    fn scrolls(&mut self, by: f32) {
        // That is in the middle of the window.
        self.scrolls_at(600., by);
    }

    // Scrolls by this much, with the mouse this far from the left.
    fn scrolls_at(&mut self, x: f32, by: f32) {
        // In the window:
        self.acts(|window, cx| {
            // Choose a place at that distance.
            let position = point(px(x), px(500.));
            // Send it
            window.dispatch_event(
                // the mouse,
                PlatformInput::MouseMove(MouseMoveEvent {
                    // moved to that place.
                    position,
                    // Leave everything else as it normally is.
                    ..Default::default()
                }),
                // It needs the app too.
                cx,
            );
            // Send it
            window.dispatch_event(
                // the scrolling,
                PlatformInput::Scroll(ScrollEvent {
                    // at that place,
                    position,
                    // by this much, up or down.
                    delta: ScrollDelta::Pixels(point(px(0.), px(by))),
                    // Leave everything else as it normally is.
                    ..Default::default()
                }),
                // It needs the app too.
                cx,
            );
        });
    }

    // Makes the window this wide and this tall.
    fn resizes(&mut self, wide: f32, tall: f32) {
        // In the window:
        self.acts(|window, cx| {
            // change its size,
            window.resize(size(px(wide), px(tall)));
            // and say so, as the Mac would.
            window.bounds_changed(cx);
        });
    }

    /// The first and last rows of the story in sight, and how tall its box is.
    /// All are in points, counted from the top of the box.
    fn story_rows(&mut self) -> (f32, f32, f32) {
        // Start with an empty box.
        let mut bounds = Bounds::default();
        // The window can have any size here.
        let mut tall = px(0.);
        // Look at the page:
        self.acts(|window, _| {
            // find where the story is,
            bounds = window.find("story").bounds();
            // and how tall the window is.
            tall = window.viewport_size().height;
        });
        // Take a picture of the page.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // See how many dots there are to a point.
        let scale = picture.height() as f32 / f32::from(tall);
        // Turn a place on the page into dots.
        let dots = |place: Pixels| (f32::from(place) * scale) as u32;
        // These are the dots across the box,
        let across = dots(bounds.left())..dots(bounds.right());
        // and these are the ones down it.
        let down = dots(bounds.top())..dots(bounds.bottom()).min(picture.height());
        // Keep the rows of dots where at least one is almost white, like letters are.
        let mut rows = down.clone().filter(|&y| {
            // Look at each dot in the row.
            across
                // Use the same dots for every row.
                .clone()
                // The scrollbar is greyer than this.
                .any(|x| picture.get_pixel(x, y).0[..3].iter().all(|&c| c > 235))
        });
        // Take the first one.
        let first = rows.next().expect("some text in sight");
        // Take the last one, or the same one if there are no more.
        let last = rows.next_back().unwrap_or(first);
        // Turn a row of dots into points from the top of the box.
        let points = |y: u32| (y - down.start) as f32 / scale;
        // Hand back both, and how tall the box is.
        (points(first), points(last), bounds.size.height.into())
    }

    /// The middle of the story's scrollbar, and how far the page's right edge is from it.
    /// It has to be beside the text, and not on top of it.
    fn story_scrollbar(&mut self) -> (Point<Pixels>, f32) {
        // Start with nothing.
        let (mut text, mut row, mut wide) = (Bounds::default(), Bounds::default(), px(0.));
        // Look at the page:
        self.acts(|window, _| {
            // find the text,
            text = window.find("story").bounds();
            // the whole row that it is in,
            row = window.find("story-row").bounds();
            // and how wide the window is.
            wide = window.viewport_size().width;
        });
        // Take a picture of the page.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // See how many dots there are to a point.
        let scale = picture.width() as f32 / f32::from(wide);
        // Turn a place on the page into dots.
        let dots = |place: Pixels| (f32::from(place) * scale) as u32;
        // This is the colour of the page.
        let page = picture.get_pixel(4, 4).0;
        // Nothing is found yet.
        let mut bar: Option<(u32, u32, u32, u32)> = None;
        // Go across the space beside the text,
        for x in dots(text.right())..dots(row.right()) {
            // and down it.
            for y in dots(row.top())..dots(row.bottom()) {
                // If this dot isn't the colour of the page:
                if picture.get_pixel(x, y).0 != page {
                    // it is part of the bar, so stretch what we have to there.
                    let (left, top, right, bottom) = bar.unwrap_or((x, y, x, y));
                    // Keep the furthest places.
                    bar = Some((left.min(x), top.min(y), right.max(x), bottom.max(y)));
                }
            }
        }
        // There should be a bar.
        let (left, top, right, bottom) = bar.expect("a scrollbar beside the text");
        // Turn two places into the point between them.
        let middle = |a: u32, b: u32| px((a + b) as f32 / 2. / scale);
        // This is the middle of the bar.
        let middle = point(middle(left, right), middle(top, bottom));
        // Hand it back, with how far it is from the edge.
        (middle, (row.right() - middle.x).into())
    }

    /// The last row in sight has four free rows below it.
    fn has_room_below(&mut self, when: &str) {
        // Find that row.
        let (_, last, height) = self.story_rows();
        // See how much is free below it.
        let free = height - last;
        // Four rows are 116 points, and letters end a little above the end of their row.
        assert!(
            (112. ..128.).contains(&free),
            "{when}: {free} points are free"
        );
    }

    /// The last row in sight is in the middle of the story's box.
    fn ends_halfway(&mut self, when: &str) {
        // Find that row.
        let (_, last, height) = self.story_rows();
        // See how far the end of it is from the middle.
        let off = last - height / 2.;
        // That is half a row, or a little less.
        assert!(
            (4. ..18.).contains(&off),
            "{when}: {off} points below the middle"
        );
    }

    // Presses Cmd-O and picks this folder. Nothing means changing their mind.
    fn picks(&mut self, folder: &Path) {
        // SAFETY: nothing else is running that reads the environment.
        unsafe { std::env::set_var("ZAMYSEL_PICK", folder) };
        // Press Cmd-O.
        self.presses("cmd-o");
    }

    // Saves a picture of the page.
    fn takes_picture(&mut self, name: &str) {
        // Draw the page.
        self.acts(|_, _| {});
        // Make sure that there is a folder for it.
        fs::create_dir_all("target/screenshots").unwrap();
        // In the app,
        self.cx
            // take the picture,
            .capture_screenshot(self.window)
            // Fail the test if that went wrong.
            .unwrap()
            // and save it under this name.
            .save(format!("target/screenshots/{name}.png"))
            // Fail the test if that went wrong.
            .unwrap();
    }
}

// The test starts here.
/// The parts of this test. They share nothing, so they can run side by side.
const PARTS: [(&str, fn()); 13] = [
    // Making a project and writing in it.
    ("writes", writes_a_scene),
    // Moving, renaming and deleting scenes.
    ("manages", manages_scenes),
    // Typewriter mode.
    ("typewriter", writes_in_typewriter_mode),
    // The space after the end of a scene.
    ("space", scrolls_past_the_end),
    // Bold, italics and headings.
    ("markdown", writes_markdown),
    // The Edit menu.
    ("edit", uses_the_edit_menu),
    // Light mode.
    ("light", writes_on_paper),
    // Finding and replacing words.
    ("finds", finds_words),
    // Tags.
    ("tags", tags_scenes),
    // The page with every scene's notes.
    ("notes", gathers_notes),
    // Hiding the panels and making them wider.
    ("panels", moves_panels),
    // The page about the characters.
    ("characters", keeps_characters),
    // Projects from other folders.
    ("folders", opens_folders),
];

// Runs every part, or only the ones that were asked for.
fn main() {
    // Look at the words after the command, to see if one is a part's name.
    let asked = std::env::args().skip(1);
    // Find that part.
    let asked = asked.filter_map(|word| PARTS.into_iter().find(|(name, _)| *name == word));
    // Gather what was asked for.
    let asked: Vec<_> = asked.collect();
    // If there is something, do only that.
    if !asked.is_empty() {
        // Run each one,
        asked.iter().for_each(|(_, part)| part());
        // and stop here.
        return;
    }
    // Windows need the main thread, so each part gets a program of its own.
    let this = std::env::current_exe().unwrap();
    // Start a few at a time, so that the computer can keep up.
    for parts in PARTS.chunks(5) {
        // Start each one:
        let started = parts.iter().map(|(name, _)| {
            // run this same test, with the name of the part.
            let part = std::process::Command::new(&this).arg(name).spawn();
            // Keep its name with it.
            (name, part.unwrap())
        });
        // Gather them first, so that they have all started.
        let started: Vec<_> = started.collect();
        // Wait for all of them.
        let ended = started.into_iter().map(|(name, mut part)| {
            // See if it worked.
            (name, part.wait().unwrap().success())
        });
        // Gather the ones that failed.
        let failed: Vec<_> = ended.filter(|(_, ok)| !ok).collect();
        // There should be none.
        assert!(failed.is_empty(), "these parts failed: {failed:?}");
    }
    // Say that it all worked.
    println!("write_a_scene: ok");
}

/// Makes a project and writes in it.
fn writes_a_scene() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The first project will be here.
    let book = library.join("The Clockmaker");
    // A quick way to read its files.
    let read = |file: &str| fs::read_to_string(book.join(file)).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Save a picture called “1-first-time”.
    writer.takes_picture("1-first-time");

    // Cancelling makes nothing.
    writer.clicks("new-project");
    // Type “Oops”.
    writer.types("Oops");
    // Press Escape.
    writer.presses("escape");
    // The window for the name should be gone.
    assert!(!writer.sees("create"), "Escape closes the window");
    // Nothing should be on the disk yet.
    assert!(!library.exists());

    // Make a project and begin writing, without touching the mouse.
    writer.clicks("new-project");
    // Type “The Clockmaker”.
    writer.types("The Clockmaker");
    // Save a picture called “2-new-project”.
    writer.takes_picture("2-new-project");
    // Press Enter.
    writer.presses("enter");
    // Save a picture called “3-begin”.
    writer.takes_picture("3-begin");
    // Type ““You told her,” Anna said. She had not taken off her coat.”.
    writer.types("“You told her,” Anna said. She had not taken off her coat.");
    // Press Enter.
    writer.presses("enter");
    // Press Enter.
    writer.presses("enter");
    // Type this text.
    writer.types("Pyotr kept his eyes on the clock he was mending. There were eleven others on the wall behind him, and no two of them agreed.");
    // Wait 2 seconds.
    writer.waits(2);
    // Read the scene's file.
    let scene = read("Chapter 1/Scene 1.md");
    // It starts as it should.
    assert!(scene.starts_with("“You told her,” Anna said."));
    // It ends as it should, with every line.
    assert!(scene.ends_with("coat.\n\nPyotr kept his eyes on the clock he was mending. There were eleven others on the wall behind him, and no two of them agreed."));

    // Typing during a save is saved too.
    writer.types(" One");
    // Wait 1 second.
    writer.waits(1);
    // Type “ more.”.
    writer.types(" more.");
    // Wait 2 seconds.
    writer.waits(2);
    // The words typed last are there.
    assert!(read("Chapter 1/Scene 1.md").ends_with("agreed. One more."));

    // A second scene. Leaving straight after typing loses nothing.
    writer.types(" Last words.");
    // Press Cmd-N, for a new one.
    writer.presses("cmd-n");
    // They are there now.
    assert!(read("Chapter 1/Scene 1.md").ends_with("Last words."));
    // Type “The kitchen was cold.”.
    writer.types("The kitchen was cold.");
    // Click the first “scene”.
    writer.clicks(("scene", 0usize));
    // The new scene has its own words.
    assert_eq!(read("Chapter 1/Scene 2.md"), "The kitchen was cold.");
    // Type “ Back again.”.
    writer.types(" Back again.");
    // Click “add-chapter”.
    writer.clicks("add-chapter");
    // The first scene goes on where it was.
    assert!(read("Chapter 1/Scene 1.md").ends_with("Last words. Back again."));
    // Type “Chapter two begins.”.
    writer.types("Chapter two begins.");

    // Rename the open scene by typing over its name.
    writer.clicks("scene-name");
    // Press Cmd-A, to select everything.
    writer.presses("cmd-a");
    // Type “Arrival”.
    writer.types("Arrival");
    // Press Enter.
    writer.presses("enter");
    // The new chapter's scene has its new name.
    assert_eq!(read("Chapter 2/Arrival.md"), "Chapter two begins.");
    // Nothing is left under the old one.
    assert!(!book.join("Chapter 2/Scene 1.md").exists());
    // Type “ It rained.”.
    writer.types(" It rained.");

    // The idea and notes, in the panel on the right.
    writer.clicks("idea");
    // Type this text.
    writer.types("Anna confronts Pyotr for telling. She comes in angry, and leaves knowing it was her own fault.");
    // Click “add-note”.
    writer.clicks("add-note");
    // Type “Whose is the twelfth clock?”.
    writer.types("Whose is the twelfth clock?");
    // Click “add-note”.
    writer.clicks("add-note");
    // Type “Check: would the trams still be running this late?”.
    writer.types("Check: would the trams still be running this late?");
    // Wait 2 seconds.
    writer.waits(2);
    // Read the notes for this scene.
    let notes = read("Scene notes/Chapter 2/Arrival.md");
    // The idea comes first.
    assert!(notes.starts_with("## The idea\n\nAnna confronts Pyotr"));
    // There are two notes.
    assert_eq!(notes.matches("## Note\n").count(), 2);
    // Save a picture called “4-writing”.
    writer.takes_picture("4-writing");

    // Stats and Goals are folded until they're wanted.
    let settings = || read("zamysel.toml");
    // A quick way to read them again.
    let scene_notes = || read("Scene notes/Chapter 2/Arrival.md");
    // The goals are folded away.
    assert!(!writer.sees("scene-goal"));
    // Click “stats”.
    writer.clicks("stats");
    // Click “goals”.
    writer.clicks("goals");
    // Click “scene-goal”.
    writer.clicks("scene-goal");
    // Type “800”.
    writer.types("800");
    // Click “project-goal”.
    writer.clicks("project-goal");
    // Type “10000”.
    writer.types("10000");
    // Click “deadline”.
    writer.clicks("deadline");
    // Type “07/08/2027”.
    writer.types("07/08/2027");
    // Press Enter.
    writer.presses("enter");
    // Wait 2 seconds.
    writer.waits(2);
    // The scene's goal is with its notes.
    assert!(scene_notes().starts_with("## Goal\n\n800\n\n## The idea"));
    // The project's goal is in its settings.
    assert!(settings().contains("goal = 10000"));
    // So is the deadline.
    assert!(settings().contains("deadline = \"2027-08-07\""));
    // Save a picture called “4b-goals”.
    writer.takes_picture("4b-goals");
    // Letters aren't a goal, so the old one stays. Clearing the field removes it.
    writer.clicks("scene-goal");
    // Press Cmd-A, to select everything.
    writer.presses("cmd-a");
    // Type “lots”.
    writer.types("lots");
    // Wait 2 seconds.
    writer.waits(2);
    // The old goal is still there.
    assert!(scene_notes().starts_with("## Goal\n\n800\n\n## The idea"));
    // Press Cmd-A, to select everything.
    writer.presses("cmd-a");
    // Press Backspace.
    writer.presses("backspace");
    // Press Enter.
    writer.presses("enter");
    // Wait 2 seconds.
    writer.waits(2);
    // The goal is gone.
    assert!(!scene_notes().contains("## Goal"));
    // Click “scene-goal”.
    writer.clicks("scene-goal");
    // Type “800”.
    writer.types("800");
    // Press Enter.
    writer.presses("enter");
    // The next scene has no goal of its own, and this one keeps its goal.
    writer.clicks(("scene", 0usize));
    // Save a picture called “4c-no-goal”.
    writer.takes_picture("4c-no-goal");
    // Type “ ”.
    writer.types(" ");
    // Wait 2 seconds.
    writer.waits(2);
    // The other scene still has no notes.
    assert!(!book.join("Scene notes/Chapter 1").exists());
    // Click the third “scene”.
    writer.clicks(("scene", 2usize));
    // The first one still has its goal.
    assert!(scene_notes().starts_with("## Goal\n\n800"));
    // Click “scene-goal”.
    writer.clicks("scene-goal");
    // Press Enter.
    writer.presses("enter");
    // Wait 2 seconds.
    writer.waits(2);
    // It is still there.
    assert!(scene_notes().starts_with("## Goal\n\n800"));
    // Click “goals”.
    writer.clicks("goals");
    // Click “stats”.
    writer.clicks("stats");

    // Notes follow a rename, and stay with their own scene.
    writer.clicks("scene-name");
    // Press Cmd-A, to select everything.
    writer.presses("cmd-a");
    // Type “The Argument”.
    writer.types("The Argument");
    // Press Enter.
    writer.presses("enter");
    // Click the first “note”.
    writer.clicks(("note", 0usize));
    // Press Cmd-Right, to go to the end of the line.
    writer.presses("cmd-right");
    // Type “!”.
    writer.types("!");
    // Click the first “scene”.
    writer.clicks(("scene", 0usize));
    // The notes have moved with the scene.
    assert!(read("Scene notes/Chapter 2/The Argument.md").contains("clock?!"));
    // Nothing is left at the old place.
    assert!(!book.join("Scene notes/Chapter 2/Arrival.md").exists());
    // Check that this is true:
    assert!(
        // The other scene should show none of them:
        !writer.sees(("note", 0usize)),
        // each one has its own.
        "another scene has its own notes"
    );
    // Looking at it didn't make any.
    assert!(!book.join("Scene notes/Chapter 1").exists());
    // Click the third “scene”.
    writer.clicks(("scene", 2usize));
    // Back at the first scene, both are there.
    assert!(writer.sees(("note", 1usize)));
    // Click “scene-name”.
    writer.clicks("scene-name");
    // Press Cmd-A, to select everything.
    writer.presses("cmd-a");
    // Type “Arrival”.
    writer.types("Arrival");
    // Press Enter.
    writer.presses("enter");

    // Another app changes the notes while they're open. Both are kept.
    let notes = book.join("Scene notes/Chapter 2/Arrival.md");
    // Another app writes new notes.
    fs::write(&notes, "## Note\n\nFrom Obsidian.\n").unwrap();
    // Click the first “note”.
    writer.clicks(("note", 0usize));
    // Press Cmd-Right, to go to the end of the line.
    writer.presses("cmd-right");
    // Type “?”.
    writer.types("?");
    // Wait 2 seconds.
    writer.waits(2);
    // Check that this is true:
    assert!(
        // Read the notes file:
        fs::read_to_string(&notes)
            // Fail the test if that went wrong.
            .unwrap()
            // the other app's words should still be there.
            .contains("From Obsidian.")
    );
    // Work out where our own notes went.
    let ours = notes.with_file_name("Arrival (Zamysel copy).md");
    // Read them.
    let ours_text = fs::read_to_string(&ours).unwrap();
    // They have what we typed.
    assert!(ours_text.contains("twelfth clock?!?"), "{ours_text}");
    // Put things back for the rest of the story.
    writer.clicks(("scene", 0usize));
    // Put ours back, for the rest of the test.
    fs::rename(&ours, &notes).unwrap();
    // Click the third “scene”.
    writer.clicks(("scene", 2usize));

    // The panel closes, and stays closed next time.
    writer.clicks("toggle-panel");
    // The panel should be gone.
    assert!(!writer.sees("scene-panel"));

    // Home shows it, and Carry on writing goes back to the same place.
    writer.clicks("home");
    // Check that these two are the same:
    assert_eq!(
        // The scene should have
        read("Chapter 2/Arrival.md"),
        // the words typed without the panel.
        "Chapter two begins. It rained."
    );
    // Save a picture called “5-home”.
    writer.takes_picture("5-home");
    // Click “carry-on”.
    writer.clicks("carry-on");
    // It is still closed.
    assert!(!writer.sees("scene-panel"));
    // Click “toggle-panel”.
    writer.clicks("toggle-panel");
    // Now it is open, with both notes.
    assert!(writer.sees(("note", 1usize)));
    // Type “ It stopped.”.
    writer.types(" It stopped.");
    // Wait 2 seconds.
    writer.waits(2);
    // The words are safe.
    assert!(read("Chapter 2/Arrival.md").ends_with("It rained. It stopped."));

    // Another app edits the file while it's open here. Both versions are kept.
    fs::write(book.join("Chapter 2/Arrival.md"), "From Obsidian.").unwrap();
    // Type “ Mine.”.
    writer.types(" Mine.");
    // Wait 2 seconds.
    writer.waits(2);
    // The other app's words are still there.
    assert_eq!(read("Chapter 2/Arrival.md"), "From Obsidian.");
    // Ours are in a copy.
    assert!(read("Chapter 2/Arrival (Zamysel copy).md").ends_with("It stopped. Mine."));
    // Save a picture called “6-copy”.
    writer.takes_picture("6-copy");
    // The copy has the goal too.
    assert!(read("Scene notes/Chapter 2/Arrival (Zamysel copy).md").contains("## Goal\n\n800"));
    // Read the copy's notes.
    let copied = read("Scene notes/Chapter 2/Arrival (Zamysel copy).md");
    // They are the same as the first ones.
    assert_eq!(copied, read("Scene notes/Chapter 2/Arrival.md"));
    // Click “home”.
    writer.clicks("home");
    // We should be on the home page.
    assert!(writer.sees("carry-on"), "a copy doesn't stop you leaving");

    // The same, but leaving before the save has had time to notice.
    writer.clicks("carry-on");
    // Another app changes the copy as well.
    fs::write(book.join("Chapter 2/Arrival (Zamysel copy).md"), "Again.").unwrap();
    // Type “ Quick.”.
    writer.types(" Quick.");
    // Click “home”.
    writer.clicks("home");
    // We should be on the home page.
    assert!(writer.sees("carry-on"));
    // The other app's words are still there.
    assert_eq!(read("Chapter 2/Arrival (Zamysel copy).md"), "Again.");
    // Ours are in a second copy.
    assert!(read("Chapter 2/Arrival (Zamysel copy 2).md").ends_with("Mine. Quick."));
}

/// Renames, reorders, deletes and brings back scenes and chapters.
fn manages_scenes() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Choose a folder to be the Trash.
    let trash = dir.path().join("Trash");
    // Make it.
    fs::create_dir(&trash).unwrap();
    // SAFETY: nothing else is running that reads the environment.
    unsafe { std::env::set_var("ZAMYSEL_TRASH", &trash) };
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The project will be here.
    let book = library.join("Book");
    // A quick way to read its files.
    let read = |file: &str| fs::read_to_string(book.join(file)).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Type “First.”.
    writer.types("First.");
    // Click “idea”.
    writer.clicks("idea");
    // Type “An idea.”.
    writer.types("An idea.");
    // Press Cmd-N, for a new one.
    writer.presses("cmd-n");
    // Type “Second.”.
    writer.types("Second.");
    // Click “add-chapter”.
    writer.clicks("add-chapter");
    // Type “Third.”.
    writer.types("Third.");
    // A quick way to see the order that was saved:
    let order = || -> Vec<String> {
        // read the settings,
        let settings: toml::Table = read("zamysel.toml").parse().unwrap();
        // find the order in them,
        let order = settings["order"].as_array().unwrap();
        // and take each path
        order
            // Go through them one at a time.
            .iter()
            // as text.
            .map(|path| path.as_str().unwrap().into())
            // Gather the results into a list.
            .collect()
    };
    // Check that these two are the same:
    assert_eq!(
        // The order should be
        order(),
        [
            // the first scene,
            "Chapter 1/Scene 1.md",
            // the second scene,
            "Chapter 1/Scene 2.md",
            // and the other chapter's scene.
            "Chapter 2/Scene 1.md"
        ]
    );

    // Rename a scene that isn't open. Escape leaves it alone.
    writer.right_clicks(("scene", 0usize));
    // Save a picture called “7-menu”.
    writer.takes_picture("7-menu");
    // Press Escape.
    writer.presses("escape");
    // The menu should be gone.
    assert!(!writer.sees("rename"));
    // Right-click the first “scene”.
    writer.right_clicks(("scene", 0usize));
    // Click “rename”.
    writer.clicks("rename");
    // Type “No”.
    writer.types("No");
    // Press Escape.
    writer.presses("escape");
    // Right-click the first “scene”.
    writer.right_clicks(("scene", 0usize));
    // Click “rename”.
    writer.clicks("rename");
    // Save a picture called “8-rename”.
    writer.takes_picture("8-rename");
    // Type “Arrival”.
    writer.types("Arrival");
    // Press Enter.
    writer.presses("enter");
    // The scene has its new name.
    assert_eq!(read("Chapter 1/Arrival.md"), "First.");
    // Its notes have moved with it.
    assert!(read("Scene notes/Chapter 1/Arrival.md").contains("An idea."));

    // Rename the open scene, then its chapter. Typing goes on being saved.
    writer.types(" More.");
    // Right-click the third “scene”.
    writer.right_clicks(("scene", 2usize));
    // Click “rename”.
    writer.clicks("rename");
    // Type “The Letter”.
    writer.types("The Letter");
    // Press Enter.
    writer.presses("enter");
    // Type “ And more.”.
    writer.types(" And more.");
    // Right-click “chapter Chapter 2”.
    writer.right_clicks("chapter Chapter 2");
    // Click “rename”.
    writer.clicks("rename");
    // Type “Winter”.
    writer.types("Winter");
    // Press Enter.
    writer.presses("enter");
    // Type “ Still.”.
    writer.types(" Still.");
    // Wait 2 seconds.
    writer.waits(2);
    // Check that these two are the same:
    assert_eq!(
        // The scene in the renamed chapter should have
        read("Winter/The Letter.md"),
        // everything that was typed.
        "Third. More. And more. Still."
    );
    // The old chapter's folder is gone.
    assert!(!book.join("Chapter 2").exists());

    // Drag the open scene to the top half of the first scene.
    writer.drags(("scene", 2usize), ("scene", 0usize), 0.2);
    // Check that these two are the same:
    assert_eq!(
        // The order should be
        order(),
        [
            // the moved scene,
            "Chapter 1/The Letter.md",
            // the one it was put above,
            "Chapter 1/Arrival.md",
            // and the last one.
            "Chapter 1/Scene 2.md"
        ]
    );
    // Type “ Moved.”.
    writer.types(" Moved.");
    // Wait 2 seconds.
    writer.waits(2);
    // The new words are in the moved scene.
    assert!(read("Chapter 1/The Letter.md").ends_with("Still. Moved."));
    // Check that these two are the same:
    assert_eq!(
        // The other scene should still have
        read("Chapter 1/Arrival.md"),
        // only its own words,
        "First.",
        // or we saved in the wrong file.
        "only the open scene changed"
    );
    // And below the last one.
    writer.drags(("scene", 1usize), ("scene", 2usize), 0.8);
    // Check that these two are the same:
    assert_eq!(
        // The order should be
        order(),
        [
            // the first scene as before,
            "Chapter 1/The Letter.md",
            // and the other two,
            "Chapter 1/Scene 2.md",
            // the other way round.
            "Chapter 1/Arrival.md"
        ]
    );

    // Delete the open scene straight after typing, then undo.
    writer.types(" Last.");
    // Right-click the first “scene”.
    writer.right_clicks(("scene", 0usize));
    // Click “delete”.
    writer.clicks("delete");
    // Save a picture called “9-deleted”.
    writer.takes_picture("9-deleted");
    // It is gone from the order.
    assert_eq!(order(), ["Chapter 1/Scene 2.md", "Chapter 1/Arrival.md"]);
    // Work out where it is in the Trash.
    let in_trash = trash.join("The Letter/Chapter 1/The Letter.md");
    // Check that this is true:
    assert!(
        // Read it there:
        fs::read_to_string(in_trash)
            // Fail the test if that went wrong.
            .unwrap()
            // the last words should be in it.
            .ends_with("Moved. Last.")
    );
    // Type “ Here.”.
    writer.types(" Here.");
    // Click “undo”.
    writer.clicks("undo");
    // The words went into the scene that opened instead.
    assert_eq!(read("Chapter 1/Scene 2.md"), "Second. Here.");
    // The deleted scene is first again.
    assert_eq!(order()[0], "Chapter 1/The Letter.md");
    // Type “ Back.”.
    writer.types(" Back.");
    // Wait 2 seconds.
    writer.waits(2);
    // The new words are in it.
    assert!(read("Chapter 1/The Letter.md").ends_with("Moved. Last. Back."));

    // The message goes by itself, and the last chapter can't be deleted.
    writer.right_clicks(("scene", 2usize));
    // Click “delete”.
    writer.clicks("delete");
    // The message is there.
    assert!(writer.sees("undo"));
    // Wait 11 seconds.
    writer.waits(11);
    // The message is gone.
    assert!(!writer.sees("undo"));
    // Right-click “chapter Chapter 1”.
    writer.right_clicks("chapter Chapter 1");
    // Click “delete”.
    writer.clicks("delete");
    // Two scenes are left.
    assert_eq!(order().len(), 2);

    // Delete a whole chapter while writing in it.
    writer.clicks("add-chapter");
    // Type “Other.”.
    writer.types("Other.");
    // Right-click “chapter Chapter 2”.
    writer.right_clicks("chapter Chapter 2");
    // Click “delete”.
    writer.clicks("delete");
    // The chapter's folder is gone.
    assert!(!book.join("Chapter 2").exists());
    // Type “ Safe.”.
    writer.types(" Safe.");
    // Wait 2 seconds.
    writer.waits(2);
    // The words typed after that are safe.
    assert!(read("Chapter 1/Scene 2.md").ends_with("Here. Safe."));
    // Check that this is true:
    assert!(
        // The folder should still be gone:
        !book.join("Chapter 2").exists(),
        // saving mustn't bring it back.
        "a deleted scene stays deleted"
    );
}

/// The current line stays in the middle, and only its paragraph is bright.
fn writes_in_typewriter_mode() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The scene will be here.
    let scene = library.join("Book/Chapter 1/Scene 1.md");
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Press Cmd-Shift-T, for typewriter mode.
    writer.presses("cmd-shift-t");
    // Typewriter mode is on.
    assert!(writer.sees("typewriter"));
    // Check that this is true:
    assert!(
        // Neither panel should be there,
        !writer.sees("add-scene") && !writer.sees("idea"),
        // as only the text is shown.
        "both panels hide"
    );
    // Type “The first line.”.
    writer.types("The first line.");
    // The first line is in the middle.
    writer.line_is_in_the_middle("at the start");

    // A scene much taller than the window.
    let long = "She counted the clocks again, and got twelve. ".repeat(6);
    // Do this 12 times:
    for _ in 0..12 {
        // Press Enter.
        writer.presses("enter");
        // Type this text.
        writer.types(&long);
    }
    // Press Enter.
    writer.presses("enter");
    // Type “The last line.”.
    writer.types("The last line.");
    // The last line is in the middle.
    writer.line_is_in_the_middle("at the end");
    // Press Cmd-Up, to go to the start.
    writer.presses("cmd-up");
    // The first line is in the middle again.
    writer.line_is_in_the_middle("back at the start");
    // Press the down arrow.
    writer.presses("down");
    // Find the bright rows.
    let (top, bottom) = writer.bright_rows();
    // Check that this is true:
    assert!(
        // They should start at the middle and be more than one line,
        top > 395. && bottom - top > 60.,
        // as the whole paragraph is bright.
        "a whole paragraph is bright: {top} to {bottom}"
    );
    // Press Cmd-Down, to go to the end.
    writer.presses("cmd-down");
    // The last line is in the middle again.
    writer.line_is_in_the_middle("back at the end");

    // Scrolling by hand works, and stops at the ends. Writing comes back.
    writer.scrolls(200.);
    // Find where the bright rows start.
    let (top, _) = writer.bright_rows();
    // They moved down with the scrolling.
    assert!((top - 602.).abs() < 12., "scrolled down to {top}");
    // Scroll much too far the other way.
    writer.scrolls(-9000.);
    // The text stops at its last line.
    writer.line_is_in_the_middle("scrolled to the end");
    // Scroll back a little.
    writer.scrolls(150.);
    // Type “!”.
    writer.types("!");
    // Typing brings the line back to the middle.
    writer.line_is_in_the_middle("writing after scrolling");

    // Clicking doesn't move the text.
    writer.acts(|window, cx| {
        // Find the middle of the page.
        let middle = window.find("typewriter").bounds().size.center();
        // Click a little above it.
        window.click_at("typewriter", middle - point(px(0.), px(120.)), cx);
    });
    // Find the bright rows.
    let (top, bottom) = writer.bright_rows();
    // Check that this is true:
    assert!(
        // They should be higher up,
        top < 330. && bottom < 400.,
        // where the click was.
        "the paragraph clicked is bright: {top} to {bottom}"
    );
    // Press Cmd-Down, to go to the end.
    writer.presses("cmd-down");
    // Save a picture called “11-typewriter”.
    writer.takes_picture("11-typewriter");
    // Wait 2 seconds.
    writer.waits(2);
    // Check that this is true:
    assert!(
        // Read the scene:
        fs::read_to_string(&scene)
            // Fail the test if that went wrong.
            .unwrap()
            // it should end with what was typed.
            .ends_with("The last line.!")
    );

    // It's remembered, and the same keys turn it off.
    writer.presses("cmd-shift-h");
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “carry-on”.
    writer.clicks("carry-on");
    // The line is in the middle straight away.
    writer.line_is_in_the_middle("opened again");
    // Press Cmd-Shift-T, for typewriter mode.
    writer.presses("cmd-shift-t");
    // Both panels are back.
    assert!(writer.sees("add-scene") && writer.sees("idea"));
    // Type “ More.”.
    writer.types(" More.");
    // Save a picture called “12-typewriter-off”.
    writer.takes_picture("12-typewriter-off");
    // Wait 2 seconds.
    writer.waits(2);
    // Check that this is true:
    assert!(
        // Read the scene:
        fs::read_to_string(&scene)
            // Fail the test if that went wrong.
            .unwrap()
            // it should end with what was typed.
            .ends_with("The last line.! More.")
    );
}

/// Scrolls past the end of an empty, a short and a long scene.
fn scrolls_past_the_end() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The scene will be here.
    let scene = library.join("Book/Chapter 1/Scene 1.md");
    // Read what is saved.
    let read = || fs::read_to_string(&scene).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Make a project.
    writer.clicks("new-project");
    // Give it a name.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");

    // An empty scene stays where it is, or the cursor would go out of sight.
    let before = writer.story_rows();
    // Scroll much too far.
    writer.scrolls(-9000.);
    // Nothing moved.
    assert_eq!(writer.story_rows(), before, "an empty scene stays still");

    // A short scene stays where it is too.
    writer.types("One line.\nAnother line.\nA third line.");
    // See where it is.
    let before = writer.story_rows();
    // Scroll much too far.
    writer.scrolls(-9000.);
    // Nothing moved.
    assert_eq!(writer.story_rows(), before, "a short scene stays still");

    // Paste many more lines,
    let long = "\nA line about nothing at all.".repeat(60);
    // like this.
    writer.acts(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(long.clone())));
    // They are put at the end.
    writer.presses("cmd-v");
    // The last line isn't against the bottom edge.
    writer.has_room_below("after pasting");
    // Write one more line.
    writer.presses("enter");
    // Give it some words.
    writer.types("The last line.");
    // That has as much room.
    writer.has_room_below("on a new line");
    // Save a picture called “47-room-below”.
    writer.takes_picture("47-room-below");

    // Scroll much too far.
    writer.scrolls(-9000.);
    // The last line stops in the middle.
    writer.ends_halfway("scrolled to the end");
    // Save a picture called “48-past-the-end”.
    writer.takes_picture("48-past-the-end");
    // Make the window lower.
    writer.resizes(1200., 600.);
    // Scroll much too far again.
    writer.scrolls(-9000.);
    // The story's box is lower now,
    assert!(writer.story_rows().2 < 500., "the window is lower");
    // and the last line stops in the middle of that.
    writer.ends_halfway("in a lower window");
    // Make the window as it was.
    writer.resizes(1200., 820.);
    // Scroll much too far again.
    writer.scrolls(-9000.);
    // The last line is in the middle again.
    writer.ends_halfway("in a taller window");
    // Write there.
    writer.types(" It");
    // The page stays where it is.
    writer.ends_halfway("writing there");
    // Click in the empty space below.
    writer.acts(|window, cx| {
        // Find out how big the box is.
        let size = window.find("story").bounds().size;
        // Click near the bottom of it.
        window.click_at("story", point(size.width / 2., size.height - px(30.)), cx);
    });
    // The page still stays where it is.
    writer.ends_halfway("clicking below the end");
    // Write again.
    writer.types(" ends.");
    // Wait until it is saved.
    writer.waits(2);
    // This is all that was written.
    let whole = format!("One line.\nAnother line.\nA third line.{long}\nThe last line. It ends.");
    // The words went to the end, and the space isn't in the file.
    assert_eq!(read().trim_end_matches('\n'), whole);
    // At most one line break follows them.
    assert!(read().len() <= whole.len() + 1, "no empty lines are added");

    // Go to the start, and a little down from there.
    writer.presses("cmd-up");
    // This is less than two rows.
    writer.scrolls(-50.);
    // See where the rows are.
    let (before, ..) = writer.story_rows();
    // Click on the lowest row.
    writer.acts(|window, cx| {
        // Find out how tall the box is.
        let height = window.find("story").bounds().size.height;
        // Click far to the left, just above the bottom edge.
        window.click_at("story", point(px(3.), height - px(40.)), cx);
    });
    // The page doesn't move away from under the mouse.
    assert_eq!(
        writer.story_rows().0,
        before,
        "a click doesn't move the page"
    );

    // Go to the end.
    writer.presses("cmd-down");
    // That makes room again.
    writer.has_room_below("going to the end");
    // Turn typewriter mode on,
    writer.presses("cmd-shift-t");
    // and off again.
    writer.presses("cmd-shift-t");
    // That left the last line higher up, where it can stay.
    let (_, last, height) = writer.story_rows();
    // So there is at least as much room.
    assert!(height - last > 112., "after typewriter mode");
    // Open Zamysel again.
    writer.presses("cmd-shift-h");
    // Go back to the scene.
    writer.clicks("carry-on");
    // Go to its end.
    writer.presses("cmd-down");
    // It looks the same.
    writer.has_room_below("opened again");

    // With both panels open, the scrollbar is at the edge of the page.
    let (open, away) = writer.story_scrollbar();
    // That is right beside the panel.
    assert!(away < 20., "the scrollbar is {away} points from the panel");
    // Close the panel,
    writer.clicks("toggle-panel");
    // and the list of scenes.
    writer.clicks("toggle-sidebar");
    // See how long a line is now.
    let (left, right) = writer.sides_of("story");
    // This is the usual length, with 12 points on both sides.
    assert_eq!(right - left, 714.);
    // See where the scrollbar is.
    let (closed, away) = writer.story_scrollbar();
    // It went along with the edge,
    assert!(closed.x > open.x + px(200.), "{open:?} to {closed:?}");
    // and is as close to it.
    assert!(away < 20., "the scrollbar is {away} points from the edge");
    // Save a picture called “49-scrollbar-at-the-edge”.
    writer.takes_picture("49-scrollbar-at-the-edge");
    // Make the window much wider.
    writer.resizes(1700., 820.);
    // See how long a line is there.
    let (left, right) = writer.sides_of("story");
    // It is still the same.
    assert_eq!(right - left, 714., "a wider window has the same lines");
    // The scrollbar went to the edge again.
    assert!(writer.story_scrollbar().1 < 20., "in a wider window");
    // Turn typewriter mode on.
    writer.presses("cmd-shift-t");
    // See how long a line is there.
    let (left, right) = writer.sides_of("story");
    // It is the same too.
    assert_eq!(right - left, 714., "typewriter mode has the same lines");
    // Turn it off again.
    writer.presses("cmd-shift-t");

    // Scroll to the end with the mouse beside the text, far to the left.
    writer.scrolls_at(100., -9000.);
    // That works as well as over the text.
    writer.ends_halfway("scrolling beside the text");
    // Find the scrollbar.
    let (bar, _) = writer.story_scrollbar();
    // Drag it all the way up.
    writer.acts(|window, cx| window.drag(bar, point(bar.x, px(0.)), cx));
    // See where the scrollbar is now.
    let (top, _) = writer.story_scrollbar();
    // It went up,
    assert!(top.y < bar.y - px(200.), "{bar:?} to {top:?}");
    // and the page went with it, so the whole box is full of text.
    let (_, last, height) = writer.story_rows();
    // The lowest row in sight is near the bottom edge.
    assert!(height - last < 29., "dragging the scrollbar moves the page");
}

/// Makes words bold and italic, and makes headings, in every way there is.
fn writes_markdown() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The scene will be here.
    let scene = library.join("Book/Chapter 1/Scene 1.md");
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");

    // Open the format menu.
    writer.presses("cmd-/");
    // It is there.
    assert!(writer.sees("format-menu"));
    // Go down to Heading 1.
    writer.presses("down");
    // That is one row more.
    writer.presses("down");
    // Save a picture called “13-format-menu”.
    writer.takes_picture("13-format-menu");
    // Choose it.
    writer.presses("enter");
    // The menu closes.
    assert!(!writer.sees("format-menu"));
    // Write the heading.
    writer.types("The Clockmaker’s Shop");
    // Press Enter.
    writer.presses("enter");
    // Write some words,
    writer.types("“I told her what she ");
    // open the menu again,
    writer.presses("cmd-/");
    // choose italic with the mouse,
    writer.clicks("format-italic");
    // write one word,
    writer.types("asked");
    // go back to plain letters with the shortcut,
    writer.presses("cmd-i");
    // and write the rest.
    writer.types(" me.”");
    // Press Enter.
    writer.presses("enter");
    // Make the second heading with its shortcut.
    writer.presses("cmd-2");
    // Write it.
    writer.types("After the tram");
    // Press Enter.
    writer.presses("enter");
    // Write a line.
    writer.types("He set down the screwdriver.");
    // Press Enter.
    writer.presses("enter");
    // Make the third heading.
    writer.presses("cmd-3");
    // Write it.
    writer.types("The twelfth clock");
    // Press Enter.
    writer.presses("enter");
    // Write the last line, with one word in bold.
    writer.types("She was **sure** of it");

    // Escape closes the menu and changes nothing.
    writer.presses("cmd-/");
    // Press Escape.
    writer.presses("escape");
    // It is gone.
    assert!(!writer.sees("format-menu"));
    // Open it once more.
    writer.presses("cmd-/");
    // Typing closes it too.
    writer.types(".");
    // It is gone again.
    assert!(!writer.sees("format-menu"));
    // Save a picture called “14-markdown-hidden”.
    writer.takes_picture("14-markdown-hidden");
    // Wait 2 seconds.
    writer.waits(2);
    // This is what should be in the file: plain Markdown.
    let all = "# The Clockmaker’s Shop\n“I told her what she *asked* me.”\n## After the tram\nHe set down the screwdriver.\n### The twelfth clock\nShe was **sure** of it.";
    // See that it is.
    assert_eq!(fs::read_to_string(&scene).unwrap(), all);

    // Show the symbols.
    writer.presses("cmd-shift-m");
    // Save a picture called “15-markdown-showing”.
    writer.takes_picture("15-markdown-showing");
    // Write some Markdown there.
    writer.types(" *Quite* sure.");
    // Hide the symbols again.
    writer.presses("cmd-shift-m");
    // Turn on typewriter mode.
    writer.presses("cmd-shift-t");
    // The line is in the middle.
    writer.line_is_in_the_middle("with headings above it");
    // Save a picture called “16-markdown-typewriter”.
    writer.takes_picture("16-markdown-typewriter");
    // The menu works here as well.
    writer.presses("cmd-/");
    // It is there.
    assert!(writer.sees("format-menu"));
    // Press Escape.
    writer.presses("escape");
    // Turn typewriter mode off.
    writer.presses("cmd-shift-t");

    // The shortcuts for the story leave the name alone, and the other way round.
    writer.clicks("scene-name");
    // Press Cmd-B, which does nothing here.
    writer.presses("cmd-b");
    // Press Enter, to go back to the story.
    writer.presses("enter");
    // Go home, which saves.
    writer.presses("cmd-shift-h");
    // The file has the new words.
    assert_eq!(
        // Read it.
        fs::read_to_string(&scene).unwrap(),
        // Nothing else has changed.
        format!("{all} *Quite* sure.")
    );
    // Save a picture called “17-home-without-symbols”.
    writer.takes_picture("17-home-without-symbols");
}

/// Uses the Edit menu in the story and in another text box.
fn uses_the_edit_menu() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The scene will be here,
    let scene = library.join("Book/Chapter 1/Scene 1.md");
    // and its idea here.
    let idea = library.join("Book/Scene notes/Chapter 1/Scene 1.md");
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // There is nothing to paste into on the home page, so the menu says so.
    writer.acts(|window, cx| assert!(!window.is_action_available(&Paste, cx)));
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");

    // Write something in the story.
    writer.types("One two");
    // Everything in the menu can be used here.
    writer.acts(|window, cx| {
        // These are all of them:
        let menu: [&dyn Action; 6] = [&Undo, &Redo, &Cut, &Copy, &Paste, &SelectAll];
        // each one should work.
        assert!(
            menu.iter()
                .all(|item| window.is_action_available(*item, cx))
        );
    });
    // Choose Select All.
    writer.acts(|window, cx| window.dispatch_action(Box::new(SelectAll), cx));
    // Choose Cut.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Cut), cx));
    // Wait 2 seconds.
    writer.waits(2);
    // The scene is empty.
    assert_eq!(fs::read_to_string(&scene).unwrap(), "");
    // Choose Undo.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Undo), cx));
    // Wait 2 seconds.
    writer.waits(2);
    // The words are back.
    assert_eq!(fs::read_to_string(&scene).unwrap(), "One two");
    // Choose Redo.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Redo), cx));
    // Choose Paste,
    writer.acts(|window, cx| window.dispatch_action(Box::new(Paste), cx));
    // twice.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Paste), cx));
    // Wait 2 seconds.
    writer.waits(2);
    // What was cut is there two times.
    assert_eq!(fs::read_to_string(&scene).unwrap(), "One twoOne two");

    // Go to the box for the idea.
    writer.clicks("idea");
    // Write something there.
    writer.types("Three");
    // Choose Select All.
    writer.acts(|window, cx| window.dispatch_action(Box::new(SelectAll), cx));
    // Choose Copy.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Copy), cx));
    // Go to the end of it.
    writer.presses("cmd-down");
    // Choose Paste.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Paste), cx));
    // Wait 2 seconds.
    writer.waits(2);
    // The idea has it two times,
    assert!(fs::read_to_string(&idea).unwrap().contains("ThreeThree"));
    // Choose Undo.
    writer.acts(|window, cx| window.dispatch_action(Box::new(Undo), cx));
    // Wait 2 seconds.
    writer.waits(2);
    // and now only once.
    let text = fs::read_to_string(&idea).unwrap();
    // See that it is.
    assert!(text.contains("Three") && !text.contains("ThreeThree"));
    // None of that touched the story.
    assert_eq!(fs::read_to_string(&scene).unwrap(), "One twoOne two");
}

/// Switches to light mode and back, on both pages, and sees that it is remembered.
fn writes_on_paper() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // It starts dark, with a bright cursor and words.
    assert!(writer.page_is_dark());
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Novel Title”.
    writer.types("Novel Title");
    // Choose Light from the View menu while the window for the name is open.
    writer.acts(|window, cx| window.dispatch_action(Box::new(LightMode), cx));
    // The page is light now.
    assert!(!writer.page_is_dark());
    // Save a picture called “20-light-new-project”.
    writer.takes_picture("20-light-new-project");
    // Press Enter.
    writer.presses("enter");
    // Make a heading.
    writer.presses("cmd-1");
    // Write it.
    writer.types("The Clockmaker’s Shop");
    // Press Enter.
    writer.presses("enter");
    // Write some words.
    writer.types("“I told her what she *asked* me.” She was **sure** of it.");
    // Press Enter.
    writer.presses("enter");
    // Write another line.
    writer.types("He set down the screwdriver. ");
    // Open the format menu.
    writer.presses("cmd-/");
    // Save a picture called “21-light-format-menu”.
    writer.takes_picture("21-light-format-menu");
    // Close it.
    writer.presses("escape");
    // Click “add-tag”.
    writer.clicks("add-tag");
    // Type “Anna”.
    writer.types("Anna");
    // Press Enter.
    writer.presses("enter");
    // Press Escape, to go back to the story.
    writer.presses("escape");
    // Select the last line.
    writer.presses("cmd-shift-left");
    // Right-click the scene.
    writer.right_clicks(("scene", 0usize));
    // Save a picture called “22-light-writing”.
    writer.takes_picture("22-light-writing");
    // Close the menu.
    writer.presses("escape");
    // Press Cmd-Down, so that nothing is selected.
    writer.presses("cmd-down");
    // Press Cmd-Shift-T, for typewriter mode.
    writer.presses("cmd-shift-t");
    // Save a picture called “23-light-typewriter”.
    writer.takes_picture("23-light-typewriter");
    // Choose Dark, with the story already drawn in light colours.
    writer.acts(|window, cx| window.dispatch_action(Box::new(DarkMode), cx));
    // The line being written is bright again.
    writer.line_is_in_the_middle("back in dark mode");
    // Choose Light once more.
    writer.acts(|window, cx| window.dispatch_action(Box::new(LightMode), cx));
    // Go home.
    writer.presses("cmd-shift-h");
    // Save a picture called “24-light-home”.
    writer.takes_picture("24-light-home");
    // Open Zamysel again.
    let mut writer = Writer::opens_zamysel(&library);
    // It is still light.
    assert!(!writer.page_is_dark());
}

/// Finds and replaces words in a scene, in every way there is.
fn finds_words() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The first scene will be here.
    let scene = library.join("Book/Chapter 1/Scene 1.md");
    // A way to read it.
    let read = || fs::read_to_string(&scene).unwrap();
    // This is what is written in it.
    let text = "“You told her,” Anna said.\n\n“I *told* her.”\n\nToldher.\n\n“You **told her** everything.”";
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Write the scene, with its symbols.
    writer.types(text);
    // Go to its start.
    writer.presses("cmd-up");
    // Wait until it is saved.
    writer.waits(2);
    // It is all there.
    assert_eq!(read(), text);

    // Open the bar.
    writer.presses("cmd-f");
    // It is there.
    assert!(writer.sees("find-bar"));
    // It says nothing yet.
    assert_eq!(writer.reads("find-count"), "");
    // Look for some words, with other capitals.
    writer.types("TOLD her");
    // There are three, also where they are partly italic.
    assert_eq!(writer.reads("find-count"), "1 of 3");
    // Press Enter.
    writer.presses("enter");
    // That is the next one.
    assert_eq!(writer.reads("find-count"), "2 of 3");
    // Save a picture called “25-find”.
    writer.takes_picture("25-find");
    // Go on twice.
    writer.presses("cmd-g");
    // This is the second time.
    writer.presses("cmd-g");
    // After the last comes the first.
    assert_eq!(writer.reads("find-count"), "1 of 3");
    // Go back from there.
    writer.presses("shift-enter");
    // Before the first comes the last.
    assert_eq!(writer.reads("find-count"), "3 of 3");
    // Click the arrow up.
    writer.clicks("find-previous");
    // That goes back too.
    assert_eq!(writer.reads("find-count"), "2 of 3");
    // Let capitals matter.
    writer.clicks("match-case");
    // Nothing is written like that.
    assert_eq!(writer.reads("find-count"), "No matches");
    // Save a picture called “26-find-nothing”.
    writer.takes_picture("26-find-nothing");
    // Go on, which does nothing.
    writer.presses("enter");
    // Let capitals not matter again.
    writer.clicks("match-case");
    // All three are back.
    assert_eq!(writer.reads("find-count"), "2 of 3");
    // Wait, in case something would be saved.
    writer.waits(2);
    // Finding never changes the text.
    assert_eq!(read(), text);

    // Close the bar.
    writer.presses("escape");
    // It is gone.
    assert!(!writer.sees("find-bar"));
    // Type over what was found, which is selected.
    writer.types("saw");
    // Wait until it is saved.
    writer.waits(2);
    // It was the second place.
    assert!(read().contains("“I saw.”"), "{}", read());
    // Take that back.
    writer.presses("cmd-z");
    // Wait until it is saved.
    writer.waits(2);
    // Only one step was needed, so finding isn't something to undo.
    assert_eq!(read(), text);

    // Double-click-like: select the first word of the scene.
    writer.presses("cmd-up");
    // Go past the quote mark.
    writer.presses("right");
    // Select “You”.
    writer.presses("alt-shift-right");
    // Open the bar.
    writer.presses("cmd-f");
    // It looks for that word.
    assert_eq!(writer.reads("find-count"), "1 of 2");
    // Look for the first words again.
    writer.types("told her");
    // Open the box for new words.
    writer.clicks("find-more");
    // It has the keyboard, so type them.
    writer.types("warned her");
    // Save a picture called “27-replace”.
    writer.takes_picture("27-replace");
    // Replace the first one.
    writer.presses("enter");
    // Two are left, and we are at the next.
    assert_eq!(writer.reads("find-count"), "1 of 2");
    // Replace the others.
    writer.clicks("replace-all");
    // There are none left.
    assert_eq!(writer.reads("find-count"), "No matches");
    // Wait until it is saved.
    writer.waits(2);
    // The words still look the way they did.
    let new = "“You warned her,” Anna said.\n\n“I *warned her*.”\n\nToldher.\n\n“You **warned her** everything.”";
    // They are in the file.
    assert_eq!(read(), new);
    // Take back the last step, with the cursor still in the bar.
    writer.presses("cmd-z");
    // Both are back.
    assert_eq!(writer.reads("find-count"), "1 of 2");
    // Take back the first one too.
    writer.presses("cmd-z");
    // All three are back.
    assert_eq!(writer.reads("find-count"), "1 of 3");
    // Wait until it is saved.
    writer.waits(2);
    // The text is as it was.
    assert_eq!(read(), text);
    // Do both again.
    writer.presses("cmd-shift-z");
    // This is the second.
    writer.presses("cmd-shift-z");
    // Wait until it is saved.
    writer.waits(2);
    // They are replaced again.
    assert_eq!(read(), new);
    // Take both back.
    writer.presses("cmd-z");
    // This is the first one.
    writer.presses("cmd-z");
    // Once more must not take back what was typed before.
    writer.presses("cmd-z");
    // Wait until it is saved.
    writer.waits(2);
    // The scene is still there.
    assert_eq!(read(), text);
    // Replace all of them again.
    writer.clicks("replace-all");
    // Go to the story.
    writer.clicks("story");
    // Take it back there.
    writer.presses("cmd-z");
    // Go to the bar.
    writer.presses("cmd-f");
    // Take back what was typed there, if anything.
    writer.presses("cmd-z");
    // Wait until it is saved.
    writer.waits(2);
    // That didn't touch the story.
    assert_eq!(read(), text);

    // Go to the other box and back.
    writer.presses("tab");
    // This is the way back.
    writer.presses("tab");
    // Select what is in it.
    writer.presses("cmd-a");
    // Look for a word that is typed next.
    writer.types("tram");
    // It isn't there yet.
    assert_eq!(writer.reads("find-count"), "No matches");
    // Go to the story, below its last line.
    writer.clicks("story");
    // Go to the end.
    writer.presses("cmd-down");
    // Write the word.
    writer.types(" A tram.");
    // It is found straight away.
    assert_eq!(writer.reads("find-count"), "1 of 1");
    // Press Escape in the story.
    writer.presses("escape");
    // That closes the bar too.
    assert!(!writer.sees("find-bar"));
    // Type something.
    writer.types("!");
    // Wait until it is saved.
    writer.waits(2);
    // The cursor had stayed where the writer was.
    assert!(read().ends_with(" A tram.!"), "{}", read());

    // Find the next one, with the bar closed.
    writer.presses("cmd-g");
    // The bar opens with the last words.
    assert_eq!(writer.reads("find-count"), "1 of 1");
    // Make a new scene.
    writer.presses("cmd-n");
    // The bar stays, and looks in this one.
    assert_eq!(writer.reads("find-count"), "No matches");
    // Go back to the first scene.
    writer.clicks(("scene", 0usize));
    // It is found again there.
    assert_eq!(writer.reads("find-count"), "1 of 1");
    // Look for the symbols, which are hidden.
    writer.presses("cmd-f");
    // They are typed like this.
    writer.types("*told*");
    // So they aren't found.
    assert_eq!(writer.reads("find-count"), "No matches");
    // Show the symbols.
    writer.presses("cmd-shift-m");
    // Now they are.
    assert_eq!(writer.reads("find-count"), "1 of 1");
    // Hide them again.
    writer.presses("cmd-shift-m");

    // Turn typewriter mode on.
    writer.presses("cmd-shift-t");
    // Look for the words that are there three times.
    writer.presses("cmd-f");
    // Type them.
    writer.types("told her");
    // They are found.
    assert!(writer.reads("find-count").ends_with("of 3"));
    // Save a picture called “28-find-typewriter”.
    writer.takes_picture("28-find-typewriter");
    // Go through all of them:
    for _ in 0..3 {
        // on to the next.
        writer.presses("enter");
        // It is in the middle of the window.
        writer.found_is_in_the_middle();
    }
    // Close the bar.
    writer.presses("escape");
    // Go to the end of the line.
    writer.presses("cmd-right");
    // The other paragraphs are faded again.
    writer.line_is_in_the_middle("after finding");
    // Turn typewriter mode off.
    writer.presses("cmd-shift-t");

    // Write a long scene.
    writer.presses("cmd-down");
    // Paste many paragraphs,
    let long = "\n\nA line about nothing at all.".repeat(60) + "\n\nThe needle.";
    // like this.
    writer.acts(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(long)));
    // They are put at the end.
    writer.presses("cmd-v");
    // Go back to the start.
    writer.presses("cmd-up");
    // Look for the last word.
    writer.presses("cmd-f");
    // Type it.
    writer.types("needle");
    // Use light mode.
    writer.acts(|window, cx| window.dispatch_action(Box::new(LightMode), cx));
    // It is found,
    assert_eq!(writer.reads("find-count"), "1 of 1");
    // and it can be seen, which this checks by its colour.
    assert!(writer.found_row().is_some());
    // Save a picture called “29-light-find-far”.
    writer.takes_picture("29-light-find-far");
}

/// Adds and removes tags, and finds the scenes that have one.
fn tags_scenes() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The project will be here.
    let book = library.join("Book");
    // A quick way to read a scene's notes,
    let notes =
        // or nothing if there aren't any.
        |file: &str| fs::read_to_string(book.join("Scene notes").join(file)).unwrap_or_default();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Type “One.”.
    writer.types("One.");
    // There should be no tag button yet.
    assert!(!writer.sees("all-tags"), "no button until there are tags");

    // Several in a row, then Escape goes back to the story.
    writer.clicks("add-tag");
    // Type “needs work”.
    writer.types("needs work");
    // Press Enter.
    writer.presses("enter");
    // Type “Anna, clocks”.
    writer.types("Anna, clocks");
    // Press Enter.
    writer.presses("enter");
    // Press Escape.
    writer.presses("escape");
    // Type “ More.”.
    writer.types(" More.");
    // Wait 2 seconds.
    writer.waits(2);
    // Check that these two are the same:
    assert_eq!(
        // The first scene's notes should have
        notes("Chapter 1/Scene 1.md"),
        // the three tags, on one line.
        "## Tags\n\nneeds work, Anna, clocks\n"
    );
    // Check that these two are the same:
    assert_eq!(
        // The scene itself should have
        fs::read_to_string(book.join("Chapter 1/Scene 1.md")).unwrap(),
        // only the story, and no tags.
        "One. More."
    );

    // In another scene, Enter picks the tag that's already used, however it's
    // typed. The arrow keys reach the new one.
    writer.presses("cmd-n");
    // Type “Two.”.
    writer.types("Two.");
    // Click “add-tag”.
    writer.clicks("add-tag");
    // Type “ANN”.
    writer.types("ANN");
    // Save a picture called “13-adding-a-tag”.
    writer.takes_picture("13-adding-a-tag");
    // Press Enter.
    writer.presses("enter");
    // Type “clock”.
    writer.types("clock");
    // Press the down arrow.
    writer.presses("down");
    // Press Enter.
    writer.presses("enter");
    // Type “cl”.
    writer.types("cl");
    // Click the first “suggestion”.
    writer.clicks(("suggestion", 0usize));
    // Type “half typed”.
    writer.types("half typed");
    // Click “add-note”.
    writer.clicks("add-note");
    // Wait 2 seconds.
    writer.waits(2);
    // Check that these two are the same:
    assert_eq!(
        // The second scene's notes should have
        notes("Chapter 1/Scene 2.md"),
        // its three tags, and not the half-typed one.
        "## Tags\n\nAnna, clock, clocks\n"
    );

    // Only the scenes with a tag. Chapters without any go.
    writer.clicks("add-chapter");
    // Type “Three.”.
    writer.types("Three.");
    // Click “add-tag”.
    writer.clicks("add-tag");
    // Type “needs”.
    writer.types("needs");
    // Press Enter.
    writer.presses("enter");
    // Press Enter.
    writer.presses("enter");
    // Click the first “tag”.
    writer.clicks(("tag", 0usize));
    // Both scenes with the tag are there.
    assert!(writer.sees(("scene", 0usize)) && writer.sees(("scene", 2usize)));
    // The one without it isn't.
    assert!(!writer.sees(("scene", 1usize)));
    // Save a picture called “14-one-tag”.
    writer.takes_picture("14-one-tag");
    // Right-click “chapter Chapter 1”.
    writer.right_clicks("chapter Chapter 1");
    // There should be no menu for a chapter now.
    assert!(!writer.sees("delete"), "it would delete a hidden scene");
    // Try to drag a scene.
    writer.drags(("scene", 0usize), ("scene", 2usize), 0.8);
    // Check that this is true:
    assert!(
        // It should still be where it was,
        book.join("Chapter 1/Scene 1.md").exists(),
        // as dragging is off.
        "dragging is off"
    );
    // Click “shown-tag”.
    writer.clicks("shown-tag");
    // Type “ Found.”.
    writer.types(" Found.");
    // The hidden scene is back.
    assert!(writer.sees(("scene", 1usize)));

    // Any tag can be found from the list of them all.
    writer.clicks("all-tags");
    // The list of tags is open.
    assert!(writer.sees(("all-tags", 0usize)));
    // Save a picture called “15-all-tags”.
    writer.takes_picture("15-all-tags");
    // Press Escape.
    writer.presses("escape");
    // The list is closed.
    assert!(!writer.sees(("all-tags", 0usize)));
    // Click “all-tags”.
    writer.clicks("all-tags");
    // Click the first “all-tags”.
    writer.clicks(("all-tags", 0usize));
    // The list is closed, and the scene without the tag is hidden.
    assert!(!writer.sees(("all-tags", 0usize)) && !writer.sees(("scene", 2usize)));
    // The two with it are there.
    assert!(writer.sees(("scene", 0usize)) && writer.sees(("scene", 1usize)));

    // A new scene has no tags, so all the scenes come back.
    writer.presses("cmd-n");
    // Every scene is back.
    assert!(!writer.sees("shown-tag") && writer.sees(("scene", 2usize)));

    // Taking a tag off its last scene ends the search. The rest stay.
    writer.clicks(("scene", 1usize));
    // Click the second “tag”.
    writer.clicks(("tag", 1usize));
    // Only some scenes are shown.
    assert!(writer.sees("shown-tag"));
    // Click the second “remove-tag”.
    writer.clicks(("remove-tag", 1usize));
    // All of them are shown again.
    assert!(!writer.sees("shown-tag"));
    // Wait 2 seconds.
    writer.waits(2);
    // The tag is gone from the file, and the others are still there.
    assert_eq!(notes("Chapter 1/Scene 2.md"), "## Tags\n\nAnna, clocks\n");

    // They're there next time, and follow a scene to its new name.
    writer.right_clicks(("scene", 1usize));
    // Click “rename”.
    writer.clicks("rename");
    // Type “The Shop”.
    writer.types("The Shop");
    // Press Enter.
    writer.presses("enter");
    // Press Cmd-Shift-H, to go home.
    writer.presses("cmd-shift-h");
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “carry-on”.
    writer.clicks("carry-on");
    // The scene has two tags, and no more.
    assert!(writer.sees(("tag", 1usize)) && !writer.sees(("tag", 2usize)));
    // They are in the file with the new name.
    assert_eq!(notes("Chapter 1/The Shop.md"), "## Tags\n\nAnna, clocks\n");
}

/// Every scene's notes on one page.
fn gathers_notes() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The project will be here.
    let book = library.join("Book");
    // A way to read its files.
    let read = |file: &str| fs::read_to_string(book.join(file)).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Write something.
    writer.types("The first scene.");

    // Open the page. There is nothing on it yet.
    writer.clicks("book-notes");
    // It is there.
    assert!(writer.sees("book-notes-page"));
    // The scene and its panel are not.
    assert!(!writer.sees("scene-name") && !writer.sees("scene-panel"));
    // Neither is the button for the panel.
    assert!(!writer.sees("toggle-panel"));
    // There is nothing to search.
    assert!(!writer.sees("notes-search"));
    // Save a picture called “30-no-notes”.
    writer.takes_picture("30-no-notes");
    // Type something by accident.
    writer.types("oops");
    // Go back to the scene that was open.
    writer.clicks(("scene", 0usize));
    // Its panel is back.
    assert!(writer.sees("scene-panel"));
    // Go on writing.
    writer.types(" More.");
    // Wait until it is saved.
    writer.waits(2);
    // Nothing typed on the other page ended up in the story.
    assert_eq!(read("Chapter 1/Scene 1.md"), "The first scene. More.");

    // Write a note, and don't wait for it to be saved.
    writer.clicks("add-note");
    // This is what it says.
    writer.types("Did the clock strike eleven or midnight?");
    // Add a tag as well.
    writer.clicks("add-tag");
    // Type its name.
    writer.types("Anna");
    // Press Enter.
    writer.presses("enter");
    // Open the page straight away.
    writer.clicks("book-notes");
    // The note is there.
    assert_eq!(writer.reads("notes-count"), "1 note");
    // It is safe on the disk too.
    assert!(read("Scene notes/Chapter 1/Scene 1.md").contains("midnight?"));

    // Another app adds scenes with notes, while Zamysel is at home.
    writer.clicks("home");
    // Make a chapter with 40 scenes.
    fs::create_dir_all(book.join("Chapter 2")).unwrap();
    // Their notes go here.
    fs::create_dir_all(book.join("Scene notes/Chapter 2")).unwrap();
    // For each one:
    for n in 10..50 {
        // write the scene,
        fs::write(book.join(format!("Chapter 2/Part {n}.md")), "Words.").unwrap();
        // and choose its tags and its idea.
        let start = "## Tags\n\nneeds work, clocks\n\n## The idea\n\nHidden idea.";
        // Its first note has a number,
        let first = format!("## Note\n\nNote one of part {n}.");
        // and its second one is long, to see how it wraps.
        let second = "## Note\n\nCheck: would the trams still be running this late? The letter says it was after midnight, and the last one is usually at half past eleven.";
        // Work out where they go.
        let file = book.join(format!("Scene notes/Chapter 2/Part {n}.md"));
        // Write them.
        fs::write(file, format!("{start}\n\n{first}\n\n{second}\n")).unwrap();
    }
    // Go back to the project.
    writer.clicks("carry-on");
    // Open the page.
    writer.clicks("book-notes");
    // All the notes are there.
    assert_eq!(writer.reads("notes-count"), "81 notes");
    // The scrollbar is short, because most of them are out of sight.
    let bar = writer.scrollbar();
    // It would be 400 points if only the drawn rows counted.
    assert!((20. ..120.).contains(&bar), "the scrollbar is {bar} points");
    // Point at the second one.
    writer.points_at(("book-note", 5usize));
    // Save a picture called “31-book-notes”.
    writer.takes_picture("31-book-notes");
    // Only the ones in sight are drawn.
    assert!(!writer.sees(("book-note", 100usize)));

    // Look for some words. The page has the keyboard already.
    writer.types("PART 4");
    // Ten scenes have that.
    assert_eq!(writer.reads("notes-count"), "10 of 81 notes");
    // An idea isn't a note.
    writer.presses("cmd-f");
    // That selected the words, so this replaces them.
    writer.types("hidden idea");
    // Nothing is found.
    assert_eq!(writer.reads("notes-count"), "0 of 81 notes");
    // Save a picture called “32-no-notes-match”.
    writer.takes_picture("32-no-notes-match");
    // Escape clears the search.
    writer.presses("escape");
    // Everything is back.
    assert_eq!(writer.reads("notes-count"), "81 notes");

    // Open the list of tags.
    writer.clicks("notes-tag");
    // Save a picture called “33-notes-tags”.
    writer.takes_picture("33-notes-tags");
    // Escape closes it.
    writer.presses("escape");
    // It is gone.
    assert!(!writer.sees("every-tag"));
    // Open it again.
    writer.clicks("notes-tag");
    // Pick the first one, which is Anna.
    writer.clicks(("notes-tags", 0usize));
    // Only her note is left.
    assert_eq!(writer.reads("notes-count"), "1 of 81 notes");
    // The box says so.
    assert_eq!(writer.reads("notes-tag"), "Anna");
    // Clear it with the cross.
    writer.clicks("clear-notes-tag");
    // Everything is back.
    assert_eq!(writer.reads("notes-count"), "81 notes");
    // That didn't open the list.
    assert!(!writer.sees("every-tag"));
    // Click the first tag beside a scene.
    writer.clicks(SharedString::from("notes tag 4 0"));
    // Only its notes are left.
    assert_eq!(writer.reads("notes-count"), "80 of 81 notes");
    // Save a picture called “34-notes-one-tag”.
    writer.takes_picture("34-notes-one-tag");

    // Scroll down a little.
    writer.scrolls(-1500.);
    // Find a note that is in sight now: the second of its scene.
    let row = (20..60).find(|&i| i % 3 == 0 && writer.sees(("book-note", i)));
    // There is one.
    let row: usize = row.expect("a note in sight");
    // Remember where it is.
    let place = writer.place_of(("book-note", row));
    // Close the panel in the scene first, to see that it opens again.
    writer.clicks(("scene", 0usize));
    // This is the button for it.
    writer.clicks("toggle-panel");
    // It is closed.
    assert!(!writer.sees("scene-panel"));
    // Come back.
    writer.clicks("book-notes");
    // The tag is still chosen,
    assert_eq!(writer.reads("notes-count"), "80 of 81 notes");
    // and the page is where it was.
    assert_eq!(writer.place_of(("book-note", row)), place);
    // Go to that note.
    writer.clicks(("book-note", row));
    // Its scene is shown, with the panel.
    assert!(writer.sees("scene-name") && writer.sees("scene-panel"));
    // Save a picture called “35-went-to-note”.
    writer.takes_picture("35-went-to-note");
    // The cursor is in the note, so typing changes it.
    writer.presses("cmd-a");
    // Type over it.
    writer.types("Trams stop at eleven.");
    // Come back before it is saved.
    writer.clicks("book-notes");
    // The page is still where it was.
    assert_eq!(writer.place_of(("book-note", row)), place);
    // The note says the new words.
    assert_eq!(writer.reads(("book-note", row)), "Trams stop at eleven.");
    // Work out which scene it was: each has a name and two notes, after the chapter.
    let file = format!("Scene notes/Chapter 2/Part {}.md", 10 + (row - 3) / 3);
    // Its first note, its idea and its tags are untouched, and the second one is new.
    let part = 10 + (row - 3) / 3;
    // Check that these two are the same:
    assert_eq!(
        // the file,
        read(&file),
        // and what should be in it.
        format!(
            // Only the last line is different.
            "## Tags\n\nneeds work, clocks\n\n## The idea\n\nHidden idea.\n\n## Note\n\nNote one of part {part}.\n\n## Note\n\nTrams stop at eleven.\n"
        )
    );
    // The other scenes' notes weren't written again.
    assert!(read("Scene notes/Chapter 2/Part 49.md").contains("The letter says"));

    // A new scene leaves the page, ready to write in.
    writer.presses("cmd-n");
    // The page is gone.
    assert!(!writer.sees("book-notes-page"));
    // Go back to it.
    writer.clicks("book-notes");
    // Typewriter mode is for writing, so it leaves too.
    writer.presses("cmd-shift-t");
    // The page is gone.
    assert!(!writer.sees("book-notes-page"));
}

/// Hiding the panels, and making them wider and narrower.
fn moves_panels() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // A way to read the project's settings.
    let settings = || fs::read_to_string(library.join("Book/zamysel.toml")).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // A double-click on the title bar is for the Mac, and changes nothing here.
    writer.acts(|window, cx| window.double_click("title-bar", cx));
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Write something.
    writer.types("One");

    // Hide the list of scenes.
    writer.clicks("toggle-sidebar");
    // It is gone, and so is its edge.
    assert!(!writer.sees("add-scene") && !writer.sees("sidebar-edge"));
    // The house and the button are still there.
    assert!(writer.sees("home") && writer.sees("toggle-sidebar"));
    // The cursor is still in the story.
    writer.types(" two");
    // See where the scene's name is.
    let (left, right) = writer.sides_of("scene-name");
    // It is in the middle of what is left: from 12 to 908.
    assert_eq!((left + right) / 2., 460.);
    // Save a picture called “36-no-sidebar”.
    writer.takes_picture("36-no-sidebar");
    // Hide the other panel too.
    writer.clicks("toggle-panel");
    // Save a picture called “37-no-panels”.
    writer.takes_picture("37-no-panels");
    // See where the scene's name is now.
    let (left, right) = writer.sides_of("scene-name");
    // It is in the middle of the window.
    assert_eq!((left + right) / 2., 600.);
    // Go home,
    writer.clicks("home");
    // and come back.
    writer.clicks("carry-on");
    // Both are still hidden.
    assert!(!writer.sees("add-scene") && !writer.sees("scene-panel"));
    // Bring them back.
    writer.clicks("toggle-panel");
    // This is the other one.
    writer.clicks("toggle-sidebar");
    // They are as wide as before: the edges are 10 points, around 252 and 908.
    assert_eq!(writer.sides_of("sidebar-edge"), (247., 257.));
    // This is the other one.
    assert_eq!(writer.sides_of("panel-edge"), (903., 913.));

    // Click an edge without moving it.
    writer.pulls("sidebar-edge", 0.);
    // That saves nothing.
    assert!(!settings().contains("sidebar_width"));
    // Make the panel wider.
    writer.pulls("panel-edge", -60.);
    // Its edge went along,
    assert_eq!(writer.sides_of("panel-edge"), (843., 853.));
    // and the panel fills the space.
    assert_eq!(writer.sides_of("scene-panel"), (848., 1188.));
    // It is saved,
    assert!(settings().contains("panel_width = 340.0"));
    // and the other one is as it was.
    assert_eq!(writer.sides_of("sidebar-edge"), (247., 257.));
    // Make the list of scenes wider.
    writer.pulls("sidebar-edge", 80.);
    // Its edge went along.
    assert_eq!(writer.sides_of("sidebar-edge"), (327., 337.));
    // Pull it much too far.
    writer.pulls("sidebar-edge", 700.);
    // It stops at 400 points.
    assert_eq!(writer.sides_of("sidebar-edge"), (407., 417.));
    // Push it much too far back.
    writer.pulls("sidebar-edge", -700.);
    // It stops at 200 points.
    assert_eq!(writer.sides_of("sidebar-edge"), (207., 217.));
    // Moving the mouse after that does nothing more.
    writer.points_at("scene-name");
    // The edge is still there.
    assert_eq!(writer.sides_of("sidebar-edge"), (207., 217.));
    // Dragging didn't take the keyboard from the story.
    writer.types(" three");

    // Hide the list of scenes and open it again.
    writer.clicks("toggle-sidebar");
    // This is the second time.
    writer.clicks("toggle-sidebar");
    // It is as wide as it was.
    assert_eq!(writer.sides_of("sidebar-edge"), (207., 217.));
    // Go home,
    writer.clicks("home");
    // and come back.
    writer.clicks("carry-on");
    // Both are as wide as they were.
    assert_eq!(writer.sides_of("sidebar-edge"), (207., 217.));
    // This is the other one.
    assert_eq!(writer.sides_of("panel-edge"), (843., 853.));
    // Save a picture called “39-narrow-and-wide”.
    writer.takes_picture("39-narrow-and-wide");
    // Double-click both edges.
    writer.acts(|window, cx| window.double_click("sidebar-edge", cx));
    // This is the other one.
    writer.acts(|window, cx| window.double_click("panel-edge", cx));
    // They have their usual width again,
    assert_eq!(writer.sides_of("sidebar-edge"), (247., 257.));
    // both of them.
    assert_eq!(writer.sides_of("panel-edge"), (903., 913.));
    // Nothing about widths is left in the settings.
    assert!(!settings().contains("_width"));

    // On the page with all the notes there is only the one on the left.
    writer.clicks("book-notes");
    // The other edge is gone with its panel.
    assert!(writer.sees("sidebar-edge") && !writer.sees("panel-edge"));
    // Hide the list of scenes here,
    writer.clicks("toggle-sidebar");
    // which leaves the notes.
    assert!(!writer.sees("add-scene") && writer.sees("book-notes-page"));
    // Make a new scene, which works without the list.
    writer.presses("cmd-n");
    // Give it a tag.
    writer.clicks("add-tag");
    // Type its name.
    writer.types("Anna");
    // Press Enter,
    writer.presses("enter");
    // and stop adding tags.
    writer.presses("escape");
    // Click the tag, to see its scenes.
    writer.clicks(("tag", 0usize));
    // That needs the list, so it is open again.
    assert!(writer.sees("shown-tag"));
    // Turn on typewriter mode.
    writer.presses("cmd-shift-t");
    // It has no panels, so there are no edges to drag.
    assert!(!writer.sees("sidebar-edge") && !writer.sees("panel-edge"));
    // Wait until everything is saved.
    writer.waits(2);
    // All that was typed is in the first scene.
    let text = fs::read_to_string(library.join("Book/Chapter 1/Scene 1.md")).unwrap();
    // Nothing went anywhere else.
    assert_eq!(text, "One two three");
}

/// Opens projects that are kept outside the Zamysel folder.
fn opens_folders() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // Someone else's projects are kept here.
    let novels = dir.path().join("Novels");
    // This is the one we will open.
    let lighthouse = novels.join("The Lighthouse");
    // A quick way to read a file, or nothing if there isn't one.
    let read = |path: &Path| fs::read_to_string(path).unwrap_or_default();

    // Make that project with Zamysel, in a library of its own.
    let mut writer = Writer::opens_zamysel(&novels);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “The Lighthouse”.
    writer.types("The Lighthouse");
    // Press Enter.
    writer.presses("enter");
    // Type “The lamp went out.”.
    writer.types("The lamp went out.");
    // Click “add-chapter”.
    writer.clicks("add-chapter");
    // Type “Morning.”.
    writer.types("Morning.");
    // Click “idea”.
    writer.clicks("idea");
    // Type “A calm day.”.
    writer.types("A calm day.");
    // Press Cmd-Shift-H, to go home.
    writer.presses("cmd-shift-h");
    // Forget that library's own list.
    let _ = fs::remove_file(dir.path().join("projects.toml"));

    // Open Zamysel with an empty library.
    let mut writer = Writer::opens_zamysel(&library);
    // Change our mind in the picker.
    writer.picks(Path::new(""));
    // We should still be at home, with no message.
    assert!(writer.sees("new-project") && !writer.sees("choose-another"));

    // A folder with something else in it isn't a project.
    let photos = dir.path().join("Holiday photos");
    // Make it.
    fs::create_dir(&photos).unwrap();
    // Put a file in it.
    fs::write(photos.join("beach.md"), "Sunny.").unwrap();
    // Pick it with the button this time.
    unsafe { std::env::set_var("ZAMYSEL_PICK", &photos) };
    // Click “open-folder”.
    writer.clicks("open-folder");
    // The window should say what is wrong.
    assert!(writer.sees("choose-another"));
    // Save a picture called “16-not-a-project”.
    writer.takes_picture("16-not-a-project");
    // Press Escape.
    writer.presses("escape");
    // The window is gone.
    assert!(!writer.sees("choose-another"));
    // Nothing was added to the folder.
    assert_eq!(fs::read_dir(&photos).unwrap().count(), 1);

    // The shortcuts should still work after that. Make a project of our own.
    writer.presses("cmd-n");
    // Type “Mine”.
    writer.types("Mine");
    // Press Enter.
    writer.presses("enter");
    // Type “My own words”.
    writer.types("My own words");
    // Pick the wrong folder while writing.
    writer.picks(&photos);
    // Typing now shouldn't reach the story.
    writer.types("lost");
    // Click “cancel”.
    writer.clicks("cancel");
    // The cursor is back in the story.
    writer.types(" stay.");
    // Pick the wrong folder again.
    writer.picks(&photos);
    // Next time we will pick the right one.
    unsafe { std::env::set_var("ZAMYSEL_PICK", &lighthouse) };
    // Enter does what the bright button does.
    writer.presses("enter");
    // The words we were writing were saved first.
    assert_eq!(
        // Our scene should have
        read(&library.join("Mine/Chapter 1/Scene 1.md")),
        // everything but the lost word.
        "My own words stay."
    );
    // The project is open at its last scene, with both of its scenes.
    assert!(writer.sees(("scene", 1usize)) && !writer.sees("choose-another"));
    // Type something in it.
    writer.types(" Gulls.");
    // Press Cmd-Shift-H, to go home.
    writer.presses("cmd-shift-h");
    // It was saved where it was,
    assert!(read(&lighthouse.join("Chapter 2/Scene 1.md")).contains("Morning."));
    // with the new words,
    assert!(read(&lighthouse.join("Chapter 2/Scene 1.md")).contains("Gulls."));
    // and the other scene and the notes are as they were.
    assert_eq!(
        // The first scene should have
        read(&lighthouse.join("Chapter 1/Scene 1.md")),
        // the words it had.
        "The lamp went out."
    );
    // Read the notes too.
    assert!(read(&lighthouse.join("Scene notes/Chapter 2/Scene 1.md")).contains("A calm day."));
    // Nothing was copied into our own folder.
    assert!(!library.join("The Lighthouse").exists());

    // Open our own project, so that the other one is in the list.
    writer.clicks(("project", 0usize));
    // Wait 2 seconds.
    writer.waits(2);
    // Press Cmd-Shift-H, to go home.
    writer.presses("cmd-shift-h");
    // Make sure that ours is the newest, as both were opened in the same second.
    let settings = library.join("Mine/zamysel.toml");
    // Read when it was opened.
    let text: toml::Table = read(&settings).parse().unwrap();
    // Take the number.
    let opened = text["last_opened"].as_integer().unwrap();
    // Write a later one.
    let later = read(&settings).replace(&opened.to_string(), &(opened + 60).to_string());
    // Save it.
    fs::write(&settings, later).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Save a picture called “17-kept-elsewhere”.
    writer.takes_picture("17-kept-elsewhere");
    // It can be opened, so there is no ×.
    assert!(writer.sees(("project", 0usize)) && !writer.sees(("forget", 0usize)));

    // The drive it is on is unplugged.
    fs::rename(&novels, dir.path().join("Away")).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // It is still listed, and can be taken off the list.
    assert!(writer.sees(("forget", 0usize)));
    // Save a picture called “18-not-found”.
    writer.takes_picture("18-not-found");
    // Click it anyway.
    writer.clicks(("project", 0usize));
    // We should still be at home, and nothing was made there.
    assert!(writer.sees("new-project") && !novels.exists());
    // The drive is plugged in again.
    fs::rename(dir.path().join("Away"), &novels).unwrap();
    // Click it again.
    writer.clicks(("project", 0usize));
    // It opens.
    assert!(writer.sees(("scene", 1usize)));
    // Press Cmd-Shift-H, to go home.
    writer.presses("cmd-shift-h");
    // Unplug the drive once more.
    fs::rename(&novels, dir.path().join("Away")).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Take the project off the list.
    writer.clicks(("forget", 0usize));
    // It is gone from the list,
    assert!(!writer.sees(("project", 0usize)));
    // but not from the disk.
    assert!(read(&dir.path().join("Away/The Lighthouse/Chapter 2/Scene 1.md")).contains("Gulls."));

    // A project whose settings are damaged can't be opened, or changed.
    let broken = dir.path().join("Broken");
    // Make its folder.
    fs::create_dir(&broken).unwrap();
    // Write settings that make no sense.
    fs::write(broken.join("zamysel.toml"), "not [ toml").unwrap();
    // Pick it.
    writer.picks(&broken);
    // The window says so.
    assert!(writer.sees("choose-another"));
    // The file is as it was, and it is the only one.
    assert_eq!(read(&broken.join("zamysel.toml")), "not [ toml");
    // Count what is in the folder.
    assert_eq!(fs::read_dir(&broken).unwrap().count(), 1);

    // Words that can't be saved must never be left behind. Open our project.
    writer.picks(&library.join("Mine"));
    // Find the folder that its scene is in.
    let chapter = library.join("Mine/Chapter 1");
    // Remember who may change it.
    let normal = fs::metadata(&chapter).unwrap().permissions();
    // Take a copy of that.
    let mut locked = normal.clone();
    // Let nobody change it.
    locked.set_readonly(true);
    // Lock the folder, so that saving fails.
    fs::set_permissions(&chapter, locked).unwrap();
    // Type “ Precious.”.
    writer.types(" Precious.");
    // Bring the other project back.
    fs::rename(dir.path().join("Away"), &novels).unwrap();
    // Try to open it.
    writer.picks(&lighthouse);
    // We should still be in our own project, which has only one scene.
    assert!(writer.sees(("scene", 0usize)) && !writer.sees(("scene", 1usize)));
    // Unlock the folder.
    fs::set_permissions(&chapter, normal).unwrap();
    // Try again.
    writer.picks(&lighthouse);
    // This time the other project opens,
    assert!(writer.sees(("scene", 1usize)));
    // and the words are safe.
    assert!(read(&chapter.join("Scene 1.md")).contains("Precious."));
}

/// Makes, changes, finds, deletes and brings back characters.
fn keeps_characters() {
    // Make a temporary folder that cleans itself up.
    let dir = tempfile::tempdir().unwrap();
    // Choose a folder to be the Trash.
    let trash = dir.path().join("Trash");
    // Make it.
    fs::create_dir(&trash).unwrap();
    // SAFETY: nothing else is running that reads the environment.
    unsafe { std::env::set_var("ZAMYSEL_TRASH", &trash) };
    // Keep the projects in a folder inside it.
    let library = dir.path().join("Zamysel");
    // The project will be here,
    let book = library.join("Book");
    // and its characters here.
    let people = book.join("Characters");
    // A quick way to read someone's file.
    let read = |name: &str| fs::read_to_string(people.join(format!("{name}.md"))).unwrap();
    // Open Zamysel with that library.
    let mut writer = Writer::opens_zamysel(&library);
    // Click “new-project”.
    writer.clicks("new-project");
    // Type “Book”.
    writer.types("Book");
    // Press Enter.
    writer.presses("enter");
    // Write something in the scene.
    writer.types("Rain.");

    // Open the page about the characters.
    writer.clicks("characters");
    // Save a picture of it, with nobody there.
    writer.takes_picture("40-no-characters");
    // Looking doesn't make a folder.
    assert!(!people.exists());
    // Start someone new.
    writer.clicks("new-character");
    // Save a picture of the empty profile.
    writer.takes_picture("41-new-character");
    // Go back without writing anything.
    writer.clicks("all-characters");
    // Nobody was made.
    assert!(!people.exists());

    // Start again.
    writer.clicks("new-character");
    // The cursor is in the name already, so type it.
    writer.types("Anna");
    // Enter keeps the name, and goes on to the role.
    writer.presses("enter");
    // She has a file now.
    assert_eq!(read("Anna"), "");
    // Type the role.
    writer.types("Main character");
    // Go on to the age.
    writer.presses("enter");
    // Try things that aren't whole numbers:
    for wrong in ["old", "-", ".", " "] {
        // none of them can be typed.
        writer.types(wrong);
    }
    // Type a number, one digit at a time.
    writer.types("3");
    // This is the other digit.
    writer.types("4");
    // A letter after it isn't taken either.
    writer.types("x");
    // Go on to the first part.
    writer.presses("enter");
    // Say how she looks.
    writer.types("Tall, always in the same grey coat.");
    // Click the part about what she wants.
    writer.clicks(("part-text", 2usize));
    // Say what that is.
    writer.types("To hear her father say why he left");
    // Wait until it is saved.
    writer.waits(2);
    // Everything is in the file, in plain words.
    assert_eq!(
        // This is the file,
        read("Anna"),
        // and this is all of it.
        "Role: Main character\nAge: 34\n\n# Appearance\n\nTall, always in the same grey coat.\n\n# Motivation\n\nTo hear her father say why he left\n"
    );

    // Add a part of our own.
    writer.clicks("add-part");
    // Name it.
    writer.types("Secrets");
    // Go on to its text.
    writer.presses("enter");
    // Write a secret.
    writer.types("She still has the letter.");
    // Go back straight away. That saves it.
    writer.clicks("all-characters");
    // It is in the file.
    assert!(read("Anna").ends_with("# Secrets\n\nShe still has the letter.\n"));

    // Make three more people:
    for (name, role) in [
        // the clockmaker,
        ("Pyotr", "The clockmaker"),
        // the one who asks questions,
        ("Vera", "Her sister"),
        // and one with other letters.
        ("Élodie", "A neighbour"),
    ] {
        // Start someone new.
        writer.clicks("new-character");
        // Type the name.
        writer.types(name);
        // Go on to the role.
        writer.presses("enter");
        // Type that.
        writer.types(role);
        // Go back.
        writer.presses("escape");
    }
    // Everyone is there, in order.
    assert_eq!(writer.reads(("character", 0usize)), "Anna");
    // Élodie is next, whatever her accent.
    assert_eq!(writer.reads(("character", 1usize)), "Élodie");

    // Make a photo to choose, wider than it is tall.
    let photo = dir.path().join("photo.png");
    // Give it a colour that is easy to see.
    let pixels = image::RgbImage::from_pixel(900, 600, image::Rgb([150, 90, 60]));
    // Save it.
    pixels.save(&photo).unwrap();
    // SAFETY: nothing else is running that reads the environment.
    unsafe { std::env::set_var("ZAMYSEL_PICK", &photo) };
    // Open Anna.
    writer.clicks(("character", 0usize));
    // Add the picture.
    writer.clicks("picture");
    // Give it a moment.
    writer.waits(2);
    // A smaller copy is in the project,
    assert!(people.join("Pictures/Anna.jpg").exists());
    // and her file says so.
    assert!(read("Anna").starts_with("![](<Pictures/Anna.jpg>)\n"));
    // Our own photo is still there.
    assert!(photo.exists());
    // Save a picture of the profile.
    writer.takes_picture("42-profile");
    // Go back.
    writer.clicks("all-characters");
    // Save a picture of everyone.
    writer.takes_picture("43-gallery");
    // Show them as a list.
    writer.clicks("as-list");
    // Save a picture of that.
    writer.takes_picture("44-list");
    // Put the page in light mode.
    writer.acts(|window, cx| window.dispatch_action(Box::new(LightMode), cx));

    // Look for a word in a role.
    writer.presses("cmd-f");
    // This is the word.
    writer.types("clock");
    // Only Pyotr is left.
    assert_eq!(writer.reads(("character", 0usize)), "Pyotr");
    // There is nobody else.
    assert!(!writer.sees(("character", 1usize)));
    // Escape shows everyone again.
    writer.presses("escape");
    // This is the last one.
    assert!(writer.sees(("character", 3usize)));

    // Rename Anna through her menu.
    writer.right_clicks(("character", 0usize));
    // Click “Rename”.
    writer.clicks("rename");
    // The old name is selected, so type over it. That name is taken.
    writer.types("Vera");
    // Try to use it.
    writer.presses("enter");
    // She is still Anna, and Vera is still herself.
    assert!(read("Anna").contains("Main character") && read("Vera").contains("sister"));
    // Go back.
    writer.clicks("all-characters");
    // Try again.
    writer.right_clicks(("character", 0usize));
    // Click “Rename”.
    writer.clicks("rename");
    // This name is free.
    writer.types("Anya");
    // Leave at once, for the scene.
    writer.clicks(("scene", 0usize));
    // The file has the new name, and all of her words.
    assert!(read("Anya").contains("the letter") && !people.join("Anna.md").exists());
    // Write some more in the scene.
    writer.types(" Wind.");
    // Wait until it is saved.
    writer.waits(2);
    // The words went to the scene, not to a character.
    let scene = fs::read_to_string(book.join("Chapter 1/Scene 1.md")).unwrap();
    // Look for both.
    assert!(
        // Both should be there.
        scene.contains("Rain.") && scene.contains("Wind."),
        // If not, show what is.
        "{scene}"
    );

    // Go back to the characters.
    writer.clicks("characters");
    // Someone wrote an age in words, in another app.
    fs::write(people.join("Vera.md"), "Role: Her sister\nAge: about 30\n").unwrap();
    // Open her profile.
    writer.clicks(("character", 3usize));
    // Change another part of it.
    writer.clicks(("part-text", 4usize));
    // This is the change.
    writer.types("Sings.");
    // Go back, which saves it.
    writer.clicks("all-characters");
    // The words in the age are still there.
    assert_eq!(
        // This is her file,
        read("Vera"),
        // and this is all of it.
        "Role: Her sister\nAge: about 30\n\n# Notes\n\nSings.\n"
    );
    // Move Anya to the Trash.
    writer.right_clicks(("character", 0usize));
    // Click that.
    writer.clicks("delete");
    // She is gone,
    assert!(!people.join("Anya.md").exists() && !people.join("Pictures/Anna.jpg").exists());
    // but the Trash has her.
    assert!(trash.join("Anya/Anya.md").exists());
    // Bring her back.
    writer.clicks("undo");
    // Her words are there,
    assert!(read("Anya").contains("the letter"));
    // and so is her picture.
    assert!(people.join("Pictures/Anna.jpg").exists());

    // Another app changes her file while she is open.
    writer.clicks(("character", 0usize));
    // This is what it writes.
    fs::write(people.join("Anya.md"), "Theirs.").unwrap();
    // We write something too.
    writer.clicks(("part-text", 4usize));
    // This is ours.
    writer.types("Mine.");
    // Wait until it is saved.
    writer.waits(2);
    // Their words are untouched,
    assert_eq!(read("Anya"), "Theirs.");
    // and ours are in a copy.
    assert!(read("Anya (Zamysel copy)").contains("Mine."));

    // Going home saves what was just typed.
    writer.types(" More.");
    // Press Cmd-Shift-H, to go home.
    writer.presses("cmd-shift-h");
    // It is in the file.
    assert!(read("Anya (Zamysel copy)").contains("Mine. More."));
    // Open the project again.
    writer.clicks("carry-on");
    // It still has only one scene.
    assert!(writer.sees(("scene", 0usize)) && !writer.sees(("scene", 1usize)));
    // Go to the characters.
    writer.clicks("characters");
    // The list is remembered. Save a picture of it.
    writer.takes_picture("45-list-light");
    // Open Pyotr.
    writer.clicks(("character", 3usize));
    // Save a picture of him in light mode.
    writer.takes_picture("46-profile-light");
}
