//! Colours and small pieces shared by every page.

use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::*,
    *,
};

gpui_kit::assets::icon_assets!(pub Icons, [
    Book, ChartColumn, ChevronDown, ChevronRight, ChevronUp, FileText, Files, FolderOpen, House, Library, PanelRight, Plus, Settings, Tag, Target, X,
]);

pub const BACKGROUND: u32 = 0x2e2f31;
pub const CARD: u32 = 0x353638;
pub const HOVER: u32 = 0x3b3c3f;
pub const SELECTED: u32 = 0x4a4b4f;
pub const LINE: u32 = 0x5c5d5f;
pub const TEXT: u32 = 0xffffff;
pub const TEXT_SOFT: u32 = 0xebebeb;
pub const TEXT_MUTED: u32 = 0xaeafaf;
/// Text at 30%, for everything but the paragraph being written.
pub const FADED: u32 = 0x6d6d6f;
pub const BUTTON: u32 = 0xe6e6e8;
pub const BUTTON_HOVER: u32 = 0xffffff;
/// The filled part of a goal's bar.
pub const BAR: u32 = 0xd5d6d8;
pub const WARNING: u32 = 0xf0c674;

/// Gives the toolkit's text fields our colours.
pub fn set_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = Theme::global_mut(cx);
    theme.background = rgb(BACKGROUND).into();
    theme.foreground = rgb(TEXT).into();
    theme.caret = rgb(TEXT).into();
    theme.selection = rgba(0xffffff33).into();
    theme.muted_foreground = rgb(TEXT_MUTED).into();
}

pub fn icon(path: &'static str) -> Svg {
    svg()
        .path(path)
        .size(px(22.))
        .flex_none()
        .text_color(rgb(TEXT))
}

/// Something that can be clicked, styled and given content.
pub trait Clickable:
    StatefulInteractiveElement + ParentElement + Styled + FluentBuilder + IntoElement
{
}

impl<T> Clickable for T where
    T: StatefulInteractiveElement + ParentElement + Styled + FluentBuilder + IntoElement
{
}

/// The bright button for the main thing to do.
pub fn main_button(id: &'static str, label: &'static str) -> impl Clickable {
    div()
        .id(id)
        .test_support()
        .px(px(24.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(rgb(BUTTON))
        .hover(|style| style.bg(rgb(BUTTON_HOVER)))
        .cursor_pointer()
        .text_color(rgb(BACKGROUND))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

/// A message when something went wrong.
pub fn notice(message: String) -> Div {
    div()
        .px(px(14.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(rgb(CARD))
        .border_1()
        .border_color(rgb(LINE))
        .text_size(px(14.))
        .text_color(rgb(WARNING))
        .child(message)
}

/// The back and front of a tag. It's bright when its scenes are being shown.
pub fn pill_colours(on: bool) -> (u32, u32) {
    match on {
        true => (BUTTON, BACKGROUND),
        false => (SELECTED, TEXT_SOFT),
    }
}

/// The rounded shape of a tag.
pub fn pill(id: impl Into<ElementId>, on: bool) -> impl Clickable {
    let (back, front) = pill_colours(on);
    div()
        .id(id)
        .test_support()
        .h(px(26.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(rgb(back))
        .text_color(rgb(front))
        .text_size(px(14.))
        .cursor_pointer()
}

/// The box behind a menu or a list to pick from.
pub fn popup() -> Div {
    div()
        .occlude()
        .p(px(4.))
        .rounded(px(8.))
        .bg(rgb(HOVER))
        .border_1()
        .border_color(rgb(LINE))
        .shadow_lg()
}

/// A tag in a list, with how many scenes have it.
pub fn tag_row(id: impl Into<ElementId>, label: String, scenes: Option<usize>) -> impl Clickable {
    div()
        .id(id)
        .test_support()
        .h(px(34.))
        .px(px(12.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(SELECTED)))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .children(scenes.map(|count| {
            div()
                .text_size(px(14.))
                .text_color(rgb(TEXT_MUTED))
                .child(count.to_string())
        }))
}
