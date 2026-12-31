//! Writes in the new box like a person would, with real keys and a real mouse,
//! but without showing a window.

// Borrow these from Rust itself: files, sharing, and time.
use std::{fs, sync::Arc, time::Instant};

// Borrow the toolkit, and its tools for tests.
use gpui_kit::{prelude::*, test::TestWindowExt, *};
// Borrow our own code:
use zamysel::{
    // the box,
    editor::{Editor, bind_keys},
    // and our look.
    style::{BACKGROUND, Icons, TEXT, color, set_theme},
};

// The page around the box.
struct Page(Entity<Editor>);

// How the page looks.
impl Render for Page {
    // Draws this part of the page.
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Start a box.
        div()
            // Fill all the space there is.
            .size_full()
            // Leave some space around the text.
            .p(px(40.))
            // Fill it with the page colour.
            .bg(color(BACKGROUND))
            // Make the text the main text colour.
            .text_color(color(TEXT))
            // Put the story in it.
            .child(self.0.clone())
    }
}

// Someone who writes.
struct Writer {
    // The app.
    cx: HeadlessAppContext,
    // Its window.
    window: AnyWindowHandle,
    // The box they write in.
    editor: Entity<Editor>,
}

// What they can do.
impl Writer {
    // Opens a window with this story in it.
    fn opens(text: &str) -> Self {
        // Start an app that shows no windows, but draws like the real one.
        let mut cx = HeadlessAppContext::with_platform(
            // with the Mac's own fonts,
            platform::current_platform(true).text_system(),
            // our icons,
            Arc::new(Icons),
            // and the real way of drawing.
            platform::current_headless_renderer,
        );
        // Get it ready:
        cx.update(|cx| {
            // start the toolkit,
            gpui_kit::init(cx);
            // use our colours,
            set_theme(false, cx);
            // and our keys.
            bind_keys(cx);
        });
        // Make the box.
        let editor = cx.update(|cx| cx.new(|cx| Editor::new(text.to_string(), cx)));
        // Keep it for the page.
        let inside = editor.clone();
        // Open a window with the page in it.
        let window = cx.open_window(size(px(804.), px(620.)), |_, cx| cx.new(|_| Page(inside)));
        // Fail the test if that went wrong.
        let window = window.unwrap().into();
        // Put them together.
        let mut writer = Self { cx, window, editor };
        // Give the box the keyboard.
        writer.acts(|editor, window, cx| {
            // Find what holds it.
            let focus = editor.read(cx).focus_handle(cx);
            // Give it the keyboard.
            focus.focus(window, cx)
        });
        // Hand back the writer.
        writer
    }

    // Does something in the window.
    fn acts(&mut self, act: impl FnOnce(&Entity<Editor>, &mut Window, &mut App)) {
        // Share the box.
        let editor = self.editor.clone();
        // Go to the window:
        let done = self.cx.update_window(self.window, |_, window, cx| {
            // draw it,
            window.render_frame(cx);
            // do it,
            act(&editor, window, cx);
            // and draw it again.
            window.render_frame(cx);
        });
        // Fail the test if that went wrong.
        done.unwrap();
        // Let everything finish.
        self.cx.run_until_parked();
    }

    // Types some text, letter by letter.
    fn types(&mut self, text: &str) {
        // The toolkit does that.
        self.acts(|_, window, cx| window.input(text, cx));
    }

    // Presses some keys, one after another.
    fn presses(&mut self, keys: &str) {
        // Go through them:
        for key in keys.split(' ') {
            // and press each.
            self.acts(|_, window, cx| window.press(key, cx));
        }
    }

    // Shows or hides the symbols.
    fn shows_symbols(&mut self, on: bool) {
        // Tell the box.
        self.acts(|editor, window, cx| {
            // It does the rest.
            editor.update(cx, |editor, cx| editor.show_symbols(on, window, cx))
        });
    }

    // Clicks somewhere on the page.
    fn clicks(&mut self, x: f32, y: f32, count: usize) {
        // Where that is.
        let position = point(px(x), px(y));
        // Press the button and let it go:
        self.acts(|_, window, cx| {
            // press it,
            let down = MouseDownEvent {
                // with the left button,
                button: MouseButton::Left,
                // at that place,
                position,
                // this many times,
                click_count: count,
                // and nothing else.
                ..Default::default()
            };
            // tell the window,
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            // let it go,
            let up = MouseUpEvent {
                // with the left button,
                button: MouseButton::Left,
                // at that place,
                position,
                // this many times,
                click_count: count,
                // and nothing else.
                ..Default::default()
            };
            // and tell the window again.
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
        });
    }

    // Reads what would be saved.
    fn text(&mut self) -> String {
        // Share the box.
        let editor = self.editor.clone();
        // Ask it.
        self.cx
            // It hands over its text.
            .update(|cx| editor.read(cx).story().text().to_string())
    }

    // Saves a picture of the page.
    fn takes_picture(&mut self, name: &str) {
        // Draw it first.
        self.acts(|_, _, _| {});
        // Make sure there is a folder for it.
        fs::create_dir_all("target/screenshots").unwrap();
        // Take the picture.
        let picture = self.cx.capture_screenshot(self.window).unwrap();
        // Save it.
        picture
            // Save it under this name.
            .save(format!("target/screenshots/{name}.png"))
            // Fail the test if that went wrong.
            .unwrap();
    }
}

// Runs the test.
fn main() {
    // Start with an empty scene.
    let mut writer = Writer::opens("");
    // Make a heading with the shortcut.
    writer.presses("cmd-1");
    // Write it.
    writer.types("The Clockmaker’s Shop");
    // Start a new paragraph.
    writer.presses("enter enter");
    // Write some words,
    writer.types("“I told her what she ");
    // one in italics with the shortcut,
    writer.presses("cmd-i");
    // which is this one,
    writer.types("asked");
    // and go on in plain letters.
    writer.presses("cmd-i");
    // Write more, with bold made by typing the symbols.
    writer.types(
        // This is the rest of the line.
        " me. That isn’t the same as telling her.” It is when you **know** what she’ll do with it.",
    );
    // Start a new paragraph.
    writer.presses("enter enter");
    // Make a subheading by typing its signs.
    writer.types("## After the *tram*");
    // Start a new paragraph.
    writer.presses("enter enter");
    // Write another alphabet, accents and emoji.
    writer.types("Пётр said: naïve café 👩‍👩‍👧, 日本. And *unfinished");
    // This is what should be saved.
    let all = "# The Clockmaker’s Shop\n\n“I told her what she *asked* me. That isn’t the same as telling her.” It is when you **know** what she’ll do with it.\n\n## After the *tram*\n\nПётр said: naïve café 👩‍👩‍👧, 日本. And *unfinished";
    // See that it is.
    assert_eq!(writer.text(), all);
    // Save a picture with the symbols hidden.
    writer.takes_picture("m1-symbols-hidden");

    // Show the symbols.
    writer.shows_symbols(true);
    // Save a picture of that.
    writer.takes_picture("m2-symbols-showing");
    // Nothing has changed.
    assert_eq!(writer.text(), all);
    // Hide them again.
    writer.shows_symbols(false);

    // Go to the start, down past the heading, and to the end of that row.
    writer.presses("cmd-up down down cmd-right");
    // A letter typed there lands in the first row of the long paragraph.
    writer.types("X");
    // That row ends before the bold word.
    assert!(writer.text().contains("when youX **know**"));
    // Take it back.
    writer.presses("cmd-z");
    // Everything is as it was.
    assert_eq!(writer.text(), all);

    // Double-click a word in the heading, in the middle of the page.
    writer.clicks(390., 59., 2);
    // Save a picture of what is selected.
    writer.takes_picture("m3-selected");
    // Copy it, go to the end and paste it.
    writer.presses("cmd-c cmd-down cmd-v");
    // The word is there now.
    assert!(
        // It should end with the word we copied.
        writer.text().ends_with("unfinishedClockmaker’s"),
        // If not, show
        "{}",
        // the whole text.
        writer.text()
    );
    // Undo and do it again.
    writer.presses("cmd-z cmd-shift-z cmd-z");
    // Everything is as it was.
    assert_eq!(writer.text(), all);

    // Select everything and make it plain, then take that back.
    writer.presses("cmd-a cmd-b cmd-z");
    // Everything is as it was.
    assert_eq!(writer.text(), all);

    // Now a scene as long as a whole novel. This is one paragraph:
    let paragraph = "He set down the *screwdriver*. Outside, the last tram of the evening went by, and **all** the small glass doors in the shop shivered in their frames.\n\n";
    // Repeat it until there are 100,000 words.
    let long = paragraph.repeat(4000);
    // Look at the clock.
    let start = Instant::now();
    // Open it.
    let mut writer = Writer::opens(&long);
    // Say how long that took.
    println!(
        // This is what to write:
        "opening {} words: {:?}",
        // how many words there are,
        long.split_whitespace().count(),
        // and how long it took.
        start.elapsed()
    );
    // Go to the start.
    writer.presses("cmd-up");
    // Look at the clock again.
    let start = Instant::now();
    // Type this many letters:
    let letters = 100;
    // one at a time.
    (0..letters).for_each(|_| writer.types("a"));
    // Each one draws the page twice, so this is more than it takes in the app.
    println!("typing one letter: {:?}", start.elapsed() / letters);
    // They are all there.
    assert!(writer.text().starts_with(&"a".repeat(100)));
    // Time finding words that are there thousands of times.
    let start = Instant::now();
    // Look for them.
    writer.acts(|editor, _, cx| editor.update(cx, |editor, cx| editor.search("the", false, cx)));
    // Say how long that took.
    println!("finding: {:?}", start.elapsed());
    // Time typing while the bar is open.
    let start = Instant::now();
    // Type a letter.
    writer.types("b");
    // Say how long that took.
    println!("typing while finding: {:?}", start.elapsed());
    // Time replacing them all.
    let start = Instant::now();
    // Do it.
    writer.acts(|editor, window, cx| {
        // Tell the box,
        editor.update(cx, |editor, cx| {
            // which says that something was replaced.
            assert!(editor.replace_found("a", true, window, cx))
        })
    });
    // Say how long that took.
    println!("replacing all: {:?}", start.elapsed());
    // They are all gone.
    assert!(!writer.text().contains("the "));
    // One step takes it all back.
    writer.presses("cmd-z");
    // The scene is as it was.
    assert!(writer.text().ends_with(&long));
    // Say that everything worked.
    println!("write_markdown: ok");
}
