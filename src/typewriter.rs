//! Typewriter mode: the line being written stays in the middle of the window,
//! and only its paragraph is bright.
//!
//! The text field can't scroll past its first or last line. So near the ends,
//! the whole field moves up or down in the window to make up the difference.

use gpui_kit::{
    component::{
        RopeExt as _,
        input::{Input, TextDecoration, Textarea, TextareaState},
    },
    prelude::*,
    *,
};

use crate::{style::*, writing::WritingPage};

/// The strip above the page, with the project's title.
const TOP: f32 = 44.;
/// The space the text field keeps above and below its text.
const PADDING: f32 = 8.;
const LINE: f32 = 20. * 1.45;
/// Room for the scene's name above its first line.
const NAME: f32 = 70.;

#[derive(Default)]
pub struct Typewriter {
    /// Where the text was scrolled to by hand. Writing lets go of it.
    held: Option<f32>,
    /// The cursor, the text's length and the field's scrolling, when last drawn.
    drawn: Option<(usize, usize, f32)>,
}

/// Where the text goes in the page.
#[derive(Clone, Copy, PartialEq)]
struct Place {
    /// The line the cursor is on, and how many there are, as they wrap.
    row: usize,
    rows: usize,
    /// From the top of the page to the top of the text.
    text: f32,
    /// The part of that done by scrolling the field. Moving it does the rest.
    scroll: f32,
    height: f32,
}

impl Place {
    fn new(editor: &TextareaState, held: Option<f32>, window: &Window) -> Self {
        let lines = editor.display_map();
        let row = lines.offset_to_display_row(editor.cursor(), false);
        let rows = lines.display_row_count().max(row + 1);
        let window_height = f32::from(window.viewport_size().height);
        let height = window_height - TOP;
        let with_middle_line = |row: usize| window_height / 2. - TOP - (row as f32 + 0.5) * LINE;
        let text = match held {
            Some(text) => text.clamp(with_middle_line(rows - 1), with_middle_line(0)),
            None => with_middle_line(row),
        }
        .round();
        let furthest = (height - 2. * PADDING - rows as f32 * LINE).min(0.);
        Self {
            row,
            rows,
            text,
            scroll: (text - PADDING).clamp(furthest, 0.),
            height,
        }
    }

    /// Where the top of the text field goes.
    fn field(&self) -> f32 {
        self.text - PADDING - self.scroll
    }
}

impl WritingPage {
    pub fn toggle_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.project.typewriter();
        if let Err(problem) = self.project.set_typewriter(on) {
            self.notice = Some(problem);
        }
        self.cancel(window, cx);
        self.typewriter = Typewriter::default();
        if !on {
            let place = Place::new(self.editor().read(cx), None, window);
            self.editor().clone().update(cx, |editor, cx| {
                editor.set_decorations(Vec::new(), cx);
                editor.set_cursor_surrounding_lines(None, window, cx);
                editor.set_scrollbar_renderer(None);
                editor.set_scroll_y_f64(place.scroll.into(), cx);
            });
        }
        self.focus_editor(window, cx);
        cx.notify();
    }

    pub fn typewriter_on(&self) -> bool {
        self.project.typewriter()
    }

    /// Another scene was opened, or the text changed: go back to the cursor.
    pub(crate) fn follow_cursor(&mut self) {
        self.typewriter.held = None;
    }

    /// Gets the text field ready, so it's drawn in the right place first time.
    fn place_text(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Place {
        let editor = self.editor().clone();
        let typewriter = &mut self.typewriter;
        let (state, scrolled) = {
            let editor = editor.read(cx);
            let state = (editor.cursor(), editor.text().len());
            (state, editor.scroll_y_f64() as f32)
        };
        let moved = typewriter
            .drawn
            .is_none_or(|(cursor, len, _)| (cursor, len) != state);
        // Selecting past the edge with the mouse scrolls the field by itself.
        if let (Some(held), Some((_, _, before))) = (&mut typewriter.held, typewriter.drawn)
            && moved
        {
            *held += scrolled - before;
        }
        let place = Place::new(editor.read(cx), typewriter.held, window);
        // Don't remember scrolling past the ends.
        typewriter.held = typewriter.held.map(|_| place.text);
        typewriter.drawn = Some((state.0, state.1, place.scroll));

        editor.update(cx, |editor, cx| {
            let text = editor.text();
            let selected = editor.selected_range();
            let start = text.line_start_offset(text.offset_to_point(selected.start).row);
            let end = text.line_end_offset(text.offset_to_point(selected.end).row);
            let bright = HighlightStyle::color(rgb(TEXT).into());
            editor.set_decorations(vec![TextDecoration::new(start..end, bright)], cx);
            editor.set_cursor_surrounding_lines(Some(0), window, cx);
            // The field moves, so its scrollbar would be in the wrong place.
            editor
                .set_scrollbar_renderer(Some(std::rc::Rc::new(|_, _, _| Empty.into_any_element())));
            // Moving the cursor would otherwise make the field scroll to it.
            if moved || (scrolled - place.scroll).abs() > 0.5 {
                editor.set_scroll_y_f64(place.scroll.into(), cx);
            }
        });
        place
    }

    pub(crate) fn typewriter_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let place = self.place_text(window, cx);
        let editor = self.editor().clone();
        let page = cx.entity().downgrade();
        let held = self.typewriter.held;
        div()
            .id("typewriter")
            .test_support()
            .relative()
            .w_full()
            .h(px(place.height))
            .overflow_hidden()
            .flex()
            .justify_center()
            .px(px(24.))
            // Clicking shouldn't move the text away from under the mouse.
            .capture_any_mouse_down(cx.listener(move |page, _, _, _| {
                page.typewriter.held = Some(place.text);
            }))
            .capture_key_down(cx.listener(|page, _, window, cx| {
                if page.editor().focus_handle(cx).is_focused(window) {
                    page.follow_cursor();
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|page, _, window, cx| {
                    if !window.default_prevented() {
                        page.focus_editor(window, cx);
                        window.prevent_default();
                    }
                }),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w(px(714.))
                    .h_full()
                    .child(
                        div()
                            .absolute()
                            .top(px(place.text - NAME))
                            .w_full()
                            .text_color(rgb(FADED))
                            .child(
                                Input::new(self.name())
                                    .appearance(false)
                                    .aria_label("Scene name")
                                    .h(px(52.))
                                    .text_center()
                                    .text_color(rgb(FADED))
                                    .text_size(px(40.))
                                    .line_height(px(52.)),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(place.field()))
                            .w_full()
                            .h(px(place.height))
                            .child(
                                Textarea::new(&editor)
                                    .appearance(false)
                                    .aria_label("Scene")
                                    .h(relative(1.))
                                    .text_color(rgb(FADED))
                                    .text_size(px(20.))
                                    .line_height(relative(1.45)),
                            ),
                    ),
            )
            // Lines can wrap differently once drawn, as when the window changes
            // size. If the text belongs somewhere else now, draw it again.
            .child(
                canvas(
                    move |_, window, cx| {
                        if Place::new(editor.read(cx), held, window) != place {
                            window.defer(cx, move |_, cx| {
                                let _ = page.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_0(),
            )
            // On top, so scrolling moves the page rather than the text field.
            .child(
                div()
                    .id("typewriter-scroll")
                    .absolute()
                    .inset_0()
                    .on_scroll(cx.listener(move |page, event: &ScrollEvent, _, cx| {
                        let by = f32::from(event.delta.pixel_delta(px(LINE)).y);
                        let from = page.typewriter.held.unwrap_or(place.text);
                        page.typewriter.held = Some(from + by);
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
    }
}
