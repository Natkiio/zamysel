//! Colours and small pieces shared by every page.

// Borrow these from the toolkit that draws the app:
use gpui_kit::{
    // its dark and light looks,
    component::{Theme, ThemeMode},
    // its everyday building tools,
    prelude::*,
    // and everything else at its top level.
    *,
};

// Pack these pictures into the app:
gpui_kit::assets::icon_assets!(pub Icons, [
    // the ones we use, by name.
    Book, ChartColumn, ChevronDown, ChevronRight, ChevronUp, FileText, Files, FolderOpen, House, Library, PanelRight, Plus, Settings, Tag, Target, X,
]);

// Behind everything.
pub const BACKGROUND: u32 = 0x2e2f31;
// The panels at the sides.
pub const CARD: u32 = 0x353638;
// Something the mouse is over.
pub const HOVER: u32 = 0x3b3c3f;
// Something that is chosen.
pub const SELECTED: u32 = 0x4a4b4f;
// Thin lines.
pub const LINE: u32 = 0x5c5d5f;
// Titles and the story: white.
pub const TEXT: u32 = 0xffffff;
// Text that is a little softer.
pub const TEXT_SOFT: u32 = 0xebebeb;
// Text that should stay quiet.
pub const TEXT_MUTED: u32 = 0xaeafaf;
/// Text at 30%, for everything but the paragraph being written.
pub const FADED: u32 = 0x6d6d6f;
// The bright buttons.
pub const BUTTON: u32 = 0xe6e6e8;
// A bright button with the mouse over it.
pub const BUTTON_HOVER: u32 = 0xffffff;
/// The filled part of a goal's bar.
pub const BAR: u32 = 0xd5d6d8;
// Yellow, for when something is wrong.
pub const WARNING: u32 = 0xf0c674;

/// Gives the toolkit's text fields our colours.
pub fn set_theme(cx: &mut App) {
    // Start from the toolkit's dark look.
    Theme::change(ThemeMode::Dark, None, cx);
    // Then change parts of it:
    let theme = Theme::global_mut(cx);
    // the background,
    theme.background = rgb(BACKGROUND).into();
    // the text,
    theme.foreground = rgb(TEXT).into();
    // the blinking cursor,
    theme.caret = rgb(TEXT).into();
    // selected text, in see-through white,
    theme.selection = rgba(0xffffff33).into();
    // and the grey words in empty boxes.
    theme.muted_foreground = rgb(TEXT_MUTED).into();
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
        // Make the text or picture white.
        .text_color(rgb(TEXT))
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
        .bg(rgb(BUTTON))
        // Fill it with full white while the mouse is over it.
        .hover(|style| style.bg(rgb(BUTTON_HOVER)))
        // Show the hand pointer over it.
        .cursor_pointer()
        // Make the text or picture the page colour.
        .text_color(rgb(BACKGROUND))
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
        .bg(rgb(CARD))
        // Draw a thin line around it.
        .border_1()
        // Make that line the line grey.
        .border_color(rgb(LINE))
        // Make the text 14 points in size.
        .text_size(px(14.))
        // Make the text or picture the warning yellow.
        .text_color(rgb(WARNING))
        // Write the message.
        .child(message)
}

/// The back and front of a tag. It's bright when its scenes are being shown.
pub fn pill_colours(on: bool) -> (u32, u32) {
    // It depends on whether it is on:
    match on {
        // on is bright with dark text,
        true => (BUTTON, BACKGROUND),
        // and off is grey with light text.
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
        .bg(rgb(back))
        // Write with the second one.
        .text_color(rgb(front))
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
        // Fill it with the pointed-at grey.
        .bg(rgb(HOVER))
        // Draw a thin line around it.
        .border_1()
        // Make that line the line grey.
        .border_color(rgb(LINE))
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
        // Fill it with the chosen grey while the mouse is over it.
        .hover(|style| style.bg(rgb(SELECTED)))
        // Write the tag, cut short if it is long.
        .child(div().flex_1().min_w_0().truncate().child(label))
        // If there is a number of scenes:
        .children(scenes.map(|count| {
            // Start a box.
            div()
                // Make the text 14 points in size.
                .text_size(px(14.))
                // Make the text or picture quiet grey.
                .text_color(rgb(TEXT_MUTED))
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
        // Darken the page behind it.
        .bg(rgba(0x1c1d1e99))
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
        .bg(rgb(CARD))
        // Draw a thin line around it.
        .border_1()
        // Make that line the line grey.
        .border_color(rgb(LINE))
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
        // Fill it with the pointed-at grey while the mouse is over it.
        .hover(|style| style.bg(rgb(HOVER)))
        // Write “Cancel” in it.
        .child("Cancel")
}
