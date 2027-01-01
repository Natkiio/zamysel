//! Colours and small pieces shared by every page.

// Borrow Rust's switch that every part of the app can look at.
use std::sync::atomic::{AtomicBool, Ordering};

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its dark and light looks,
    component::{
        // This is where those are,
        Theme,
        // and which of them is used,
        ThemeMode,
        // and this is its box to type in.
        input::{Input, InputState},
    },
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Pack these pictures into the app:
gpui_kit::assets::icon_assets!(pub Icons, [
    // the ones we use, by name.
    ArrowLeft, ArrowRight, Book, ChartColumn, ChevronDown, ChevronRight, ChevronUp, FileText, Files, FolderOpen, House, Image, LayoutGrid, Library, List, PanelLeft, PanelRight, Plus, Search, Settings, StickyNote, Tag, Target, Users, X,
]);

/// A colour of the app: how it is in dark mode, and how it is on light paper.
// Let it be copied.
#[derive(Clone, Copy)]
// The two numbers, dark first.
pub struct Shade(u32, u32);

// Whether light mode is on. Every page looks here for its colours.
static LIGHT: AtomicBool = AtomicBool::new(false);

/// Tells whether light mode is on.
pub fn is_light() -> bool {
    // Look at the switch.
    LIGHT.load(Ordering::Relaxed)
}

/// Picks the right one of a colour's two sides.
pub fn color(shade: Shade) -> Rgba {
    // It depends on the switch:
    rgb(match is_light() {
        // the second one is for paper,
        true => shade.1,
        // and the first one for the dark.
        false => shade.0,
    })
}

// Behind everything.
pub const BACKGROUND: Shade = Shade(0x2e2f31, 0xfcfbf8);
// The panels at the sides.
pub const CARD: Shade = Shade(0x353638, 0xf3f0e9);
// The box around the current project on the home page.
pub const PROJECT: Shade = Shade(0x353638, 0xfffefa);
// The line around that box, which only paper needs.
pub const PROJECT_LINE: Shade = Shade(0x353638, 0xd5d1c8);
// Menus and small windows on top of the page.
pub const POPUP: Shade = Shade(0x3b3c3f, 0xfffefa);
// Something the mouse is over.
pub const HOVER: Shade = Shade(0x3b3c3f, 0xefebe2);
// Something that is chosen.
pub const SELECTED: Shade = Shade(0x4a4b4f, 0xeae5da);
// Thin lines.
pub const LINE: Shade = Shade(0x5c5d5f, 0xd5d1c8);
// Titles and the story.
pub const TEXT: Shade = Shade(0xffffff, 0x393731);
// Text that is a little softer.
pub const TEXT_SOFT: Shade = Shade(0xebebeb, 0x4a4740);
// Text that should stay quiet.
pub const TEXT_MUTED: Shade = Shade(0xaeafaf, 0x706c64);
/// Everything but the paragraph being written, in typewriter mode.
pub const FADED: Shade = Shade(0x6d6d6f, 0xb2b1ad);
// The cursor in the story.
pub const CARET: Shade = Shade(0xffffff, 0x726143);
// The buttons that stand out.
pub const BUTTON: Shade = Shade(0xe6e6e8, 0x393731);
// One of those with the mouse over it.
pub const BUTTON_HOVER: Shade = Shade(0xffffff, 0x24221e);
/// The filled part of a goal's bar.
pub const BAR: Shade = Shade(0xd5d6d8, 0x726143);
/// Words that were found.
pub const FOUND: Shade = Shade(0x665a2e, 0xf8e9a8);
/// The one of them that the writer is at.
pub const FOUND_HERE: Shade = Shade(0xe0a83a, 0xf0b94a);
/// The letters on top of that, which is bright in both looks.
pub const ON_FOUND: Shade = Shade(0x2e2f31, 0x393731);
/// The line around a small box that is being typed in.
pub const TYPING: Shade = Shade(0xaeafaf, 0x726143);
// For when something is wrong.
pub const WARNING: Shade = Shade(0xf0c674, 0x8a5a00);

/// Switches between light and dark, and gives the toolkit's text fields our colours.
pub fn set_theme(light: bool, cx: &mut App) {
    // Turn the switch.
    LIGHT.store(light, Ordering::Relaxed);
    // Start from the toolkit's look that is closest:
    let mode = match light {
        // the light one,
        true => ThemeMode::Light,
        // or the dark one.
        false => ThemeMode::Dark,
    };
    // Use it.
    Theme::change(mode, None, cx);
    // Then change parts of it:
    let theme = Theme::global_mut(cx);
    // the background,
    theme.background = color(BACKGROUND).into();
    // the text,
    theme.foreground = color(TEXT).into();
    // the blinking cursor,
    theme.caret = color(CARET).into();
    // selected text, which lets a little of the page through,
    theme.selection = rgba(if light { 0x72614333 } else { 0xffffff33 }).into();
    // and the quiet words in empty boxes.
    theme.muted_foreground = color(TEXT_MUTED).into();
    // Draw every window again in the new colours.
    cx.refresh_windows();
}

// Makes a picture.
pub fn icon(path: &'static str) -> Svg {
    // Start with an empty drawing.
    svg()
        // Say which picture to use.
        .path(path)
        // Make it 22 points wide and tall.
        .size(px(22.))
        // Never squash or stretch it.
        .flex_none()
        // Make the text or picture the main text colour.
        .text_color(color(TEXT))
}

/// Something that can be clicked, styled and given content.
pub trait Clickable:
    // It can be clicked, have things in it, be styled and be drawn.
    StatefulInteractiveElement + ParentElement + Styled + FluentBuilder + IntoElement
{
}

// Everything that can do all of that counts as clickable:
impl<T> Clickable for T where
    // clicked, have things in it, be styled and be drawn.
    T: StatefulInteractiveElement + ParentElement + Styled + FluentBuilder + IntoElement
{
}

/// The bright button for the main thing to do.
pub fn main_button(id: &'static str, label: &'static str) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Leave 24 points inside it, on the left and right.
        .px(px(24.))
        // Leave 8 points inside it, above and below.
        .py(px(8.))
        // Round its corners by 8 points.
        .rounded(px(8.))
        // Fill it with the bright button colour.
        .bg(color(BUTTON))
        // Fill it with the stronger button colour while the mouse is over it.
        .hover(|style| style.bg(color(BUTTON_HOVER)))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Make the text or picture the page colour.
        .text_color(color(BACKGROUND))
        // Make the text fairly bold.
        .font_weight(FontWeight::SEMIBOLD)
        // Write its words.
        .child(label)
}

/// A message when something went wrong.
pub fn notice(message: String) -> Div {
    // Start a box.
    div()
        // Leave 14 points inside it, on the left and right.
        .px(px(14.))
        // Leave 8 points inside it, above and below.
        .py(px(8.))
        // Round its corners by 8 points.
        .rounded(px(8.))
        // Fill it with the panel colour.
        .bg(color(CARD))
        // Draw a thin line around it.
        .border_1()
        // Make that line the line colour.
        .border_color(color(LINE))
        // Make the text 14 points in size.
        .text_size(px(14.))
        // Make the text or picture the warning colour.
        .text_color(color(WARNING))
        // Write the message.
        .child(message)
}

/// The back and front of a tag. It stands out when its scenes are being shown.
pub fn pill_colours(on: bool) -> (Shade, Shade) {
    // It depends on whether it is on:
    match on {
        // on looks like the main button,
        true => (BUTTON, BACKGROUND),
        // and off looks like something chosen.
        false => (SELECTED, TEXT_SOFT),
    }
}

/// The rounded shape of a tag.
pub fn pill(id: impl Into<ElementId>, on: bool) -> impl Clickable {
    // Pick its two colours.
    let (back, front) = pill_colours(on);
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Make it 26 points tall.
        .h(px(26.))
        // Leave 10 points inside it, on the left and right.
        .px(px(10.))
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Round its ends completely.
        .rounded_full()
        // Fill it with the first one.
        .bg(color(back))
        // Write with the second one.
        .text_color(color(front))
        // Make the text 14 points in size.
        .text_size(px(14.))
        // Show the hand pointer over it.
        .cursor_pointer()
}

/// The box behind a menu or a list to pick from.
pub fn popup() -> Div {
    // Start a box.
    div()
        // Stop clicks reaching what is behind it.
        .occlude()
        // Leave 4 points inside it, on every side.
        .p(px(4.))
        // Round its corners by 8 points.
        .rounded(px(8.))
        // Fill it with the menu colour.
        .bg(color(POPUP))
        // Draw a thin line around it.
        .border_1()
        // Make that line the line colour.
        .border_color(color(LINE))
        // Give it a soft shadow.
        .shadow_lg()
}

/// A tag in a list, with how many scenes have it.
pub fn tag_row(id: impl Into<ElementId>, label: String, scenes: Option<usize>) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Make it 34 points tall.
        .h(px(34.))
        // Leave 12 points inside it, on the left and right.
        .px(px(12.))
        // Lay its contents out in a line.
        .flex()
        // Never squash or stretch it.
        .flex_none()
        // Line them up along the middle.
        .items_center()
        // Leave 8 points between them.
        .gap(px(8.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the chosen colour while the mouse is over it.
        .hover(|style| style.bg(color(SELECTED)))
        // Write the tag, cut short if it is long.
        .child(div().flex_1().min_w_0().truncate().child(label))
        // If there is a number of scenes:
        .children(scenes.map(|count| {
            // Start a box.
            div()
                // Make the text 14 points in size.
                .text_size(px(14.))
                // Make the text or picture the quiet colour.
                .text_color(color(TEXT_MUTED))
                // Write it on the right.
                .child(count.to_string())
        }))
}

/// A small window in the middle of the page, with the rest darkened behind it.
pub fn dialog(window: impl IntoElement) -> impl IntoElement {
    // Start a box.
    div()
        // Name it “dim”.
        .id("dim")
        // Place it freely, on top of the rest.
        .absolute()
        // Stretch it over the whole area.
        .inset_0()
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Keep them in the centre.
        .justify_center()
        // Darken the page behind it, but less on paper.
        .bg(rgba(if is_light() { 0x35302040 } else { 0x1c1d1e99 }))
        // Stop clicks reaching what is behind it.
        .occlude()
        // Put the window in it.
        .child(window)
}

/// The box of a small window, with its heading.
pub fn dialog_box(heading: &'static str) -> Div {
    // Start a box.
    div()
        // Make it 460 points wide.
        .w(px(460.))
        // Leave 28 points inside it, on every side.
        .p(px(28.))
        // Lay its contents out in a line.
        .flex()
        // Stack them from top to bottom.
        .flex_col()
        // Round its corners by 12 points.
        .rounded(px(12.))
        // Fill it with the panel colour.
        .bg(color(CARD))
        // Draw a thin line around it.
        .border_1()
        // Make that line the line colour.
        .border_color(color(LINE))
        // Put this inside it:
        .child(
            // Start a box.
            div()
                // Leave 14 points of space below it.
                .mb(px(14.))
                // Make the text 22 points in size.
                .text_size(px(22.))
                // Make the text fairly bold.
                .font_weight(FontWeight::SEMIBOLD)
                // Write the heading in it.
                .child(heading),
        )
}

/// The row of buttons at the bottom of a small window.
pub fn dialog_buttons() -> Div {
    // Start a box.
    div()
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Push them to the far end.
        .justify_end()
        // Leave 8 points between them.
        .gap(px(8.))
}

/// A button that says “Cancel”.
pub fn cancel_button() -> impl Clickable {
    // Start a box.
    div()
        // Name it “cancel”.
        .id("cancel")
        // Let our tests find it.
        .test_support()
        // Leave 20 points inside it, on the left and right.
        .px(px(20.))
        // Leave 8 points inside it, above and below.
        .py(px(8.))
        // Round its corners by 8 points.
        .rounded(px(8.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the pointed-at colour while the mouse is over it.
        .hover(|style| style.bg(color(HOVER)))
        // Write “Cancel” in it.
        .child("Cancel")
}

/// A box for looking something up, with a magnifying glass in it.
pub fn search_box(
    // Its name, for our tests.
    id: &'static str,
    // What it is for, for screen readers.
    label: &'static str,
    // The words in it.
    search: &Entity<InputState>,
    // The window we are in.
    window: &Window,
    // The app, to see if it is being typed in.
    cx: &App,
    // It gives back the box.
) -> impl Clickable + use<> {
    // See if the box is being typed in.
    let typing = search.focus_handle(cx).is_focused(window);
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Let it take up the free space.
        .flex_1()
        // Let it shrink if it has to.
        .min_w_0()
        // Make it 36 points tall.
        .h(px(36.))
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Leave 10 points inside it, on the left.
        .pl(px(10.))
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Draw a thin line around it,
        .border_1()
        // which is stronger while it is being typed in.
        .border_color(color(if typing { TYPING } else { LINE }))
        // Start with a magnifying glass,
        .child(
            // from the toolkit's pictures,
            icon("icons/search.svg")
                // a little smaller than usual,
                .size(px(18.))
                // and in grey.
                .text_color(color(TEXT_MUTED)),
        )
        // Then the box to type in.
        .child(
            // This is the toolkit's box.
            Input::new(search)
                // Leave out its own line.
                .appearance(false)
                // Tell screen readers what it is for.
                .aria_label(label)
                // Make the text 16 points in size.
                .text_size(px(16.))
                // Let it take up the free space.
                .flex_1(),
        )
}

/// A message in the middle of a page.
pub fn message(title: &'static str, hint: Option<&'static str>) -> Div {
    // Start a box.
    div()
        // Fill the space there is.
        .size_full()
        // Lay its contents out from top to bottom,
        .flex()
        // under each other,
        .flex_col()
        // in the middle from left to right,
        .items_center()
        // and a third of the way down.
        .pt(relative(0.33))
        // Leave 8 points between them.
        .gap(px(8.))
        // Start with the main words,
        .child(
            // in a box
            div()
                // with text 18 points in size,
                .text_size(px(18.))
                // a little bold.
                .font_weight(FontWeight::SEMIBOLD)
                // These are the words.
                .child(title),
        )
        // and end with a hint in grey, if there is one.
        .children(hint.map(|hint| div().text_color(color(TEXT_MUTED)).child(hint)))
}

// Makes one choice in the menu.
pub fn menu_row(id: &'static str, label: &'static str) -> impl Clickable {
    // Start a box.
    div()
        // Give it the name we were given.
        .id(id)
        // Let our tests find it.
        .test_support()
        // Make it 34 points tall.
        .h(px(34.))
        // Leave 12 points inside it, on the left and right.
        .px(px(12.))
        // Lay its contents out in a line.
        .flex()
        // Line them up along the middle.
        .items_center()
        // Round its corners by 6 points.
        .rounded(px(6.))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Fill it with the chosen colour while the mouse is over it.
        .hover(|style| style.bg(color(SELECTED)))
        // Write what it does.
        .child(label)
}
