use gpui_kit::*;
use zamysel::{
    app::{GoHome, New, Quit, Zamysel, bind_keys},
    store::Library,
    style::{Icons, set_theme},
};

fn main() {
    gpui_kit::application().with_assets(Icons).run(|cx| {
        gpui_kit::init(cx);
        set_theme(cx);

        bind_keys(cx);
        cx.set_menus([
            Menu::new("Zamysel").items([MenuItem::action("Quit Zamysel", Quit)]),
            Menu::new("File").items([
                MenuItem::action("New", New),
                MenuItem::action("Go to Home", GoHome),
            ]),
        ]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1200.), px(820.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(920.), px(740.))),
            // Lets the page's own background run up behind the window buttons.
            titlebar: Some(TitlebarOptions {
                title: Some("Zamysel".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            let app = cx.new(|cx| Zamysel::new(Library::default_location(), window, cx));
            // Don't close while there are words that couldn't be saved.
            window.on_window_should_close(cx, {
                let app = app.clone();
                move |window, cx| app.update(cx, |app, cx| app.leave(window, cx))
            });
            cx.on_app_quit({
                let app = app.clone();
                move |cx| {
                    app.update(cx, |app, cx| app.save(cx));
                    async {}
                }
            })
            .detach();
            app
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
