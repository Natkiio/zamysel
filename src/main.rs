// Borrow the toolkit that draws the app.
use gpui_kit::*;
// Borrow these from our own files:
use zamysel::{
    // the app, its keys and its menus,
    app::{Zamysel, bind_keys, set_menus},
    // the library, which finds the projects,
    store::Library,
    // the pictures and the colours.
    style::{Icons, set_theme},
};

// The app starts here.
fn main() {
    // Start the toolkit with our pictures, then:
    gpui_kit::application().with_assets(Icons).run(|cx| {
        // Get its ready-made pieces ready.
        gpui_kit::init(cx);
        // Use our colours.
        set_theme(cx);

        // Turn on the shortcuts.
        bind_keys(cx);
        // Put up the menus, with typewriter mode unticked.
        set_menus(false, cx);
        // When a window is closed:
        cx.on_window_closed(|cx, _| {
            // If it was the last one,
            if cx.windows().is_empty() {
                // close the app.
                cx.quit();
            }
        })
        // Keep listening for as long as the app is open.
        .detach();

        // Plan a window in the middle of the screen.
        let bounds = Bounds::centered(None, size(px(1200.), px(820.)), cx);
        // Choose how the window behaves:
        let options = WindowOptions {
            // its size and place,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // the smallest it can be made,
            window_min_size: Some(size(px(920.), px(740.))),
            // Lets the page's own background run up behind the window buttons.
            titlebar: Some(TitlebarOptions {
                // its name, for the system,
                title: Some("Zamysel".into()),
                // and a title bar that lets our page show through.
                appears_transparent: true,
                // Leave everything else as it normally is.
                ..Default::default()
            }),
            // Leave everything else as it normally is.
            ..Default::default()
        };
        // Open the window, and in it:
        gpui_kit::open_window(options, cx, |window, cx| {
            // Make the app, with the usual library.
            let app = cx.new(|cx| Zamysel::new(Library::default_location(), window, cx));
            // Don't close while there are words that couldn't be saved.
            window.on_window_should_close(cx, {
                // Take another handle on the app.
                let app = app.clone();
                // Before closing, check that the words are safe.
                move |window, cx| app.update(cx, |app, cx| app.leave(window, cx))
            });
            // When the app is about to quit:
            cx.on_app_quit({
                // Take another handle on the app.
                let app = app.clone();
                // This runs at that moment:
                move |cx| {
                    // Save the words.
                    app.update(cx, |app, cx| app.save(cx));
                    // There is nothing more to wait for.
                    async {}
                }
            })
            // Keep listening for as long as the app is open.
            .detach();
            // Give the app to the window.
            app
        })
        // Let that finish by itself, and write down any problem.
        .detach_and_log_err(cx);
        // Bring the app to the front.
        cx.activate(true);
    });
}
