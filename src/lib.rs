//! Zamysel: a calm writing app for fiction.

// The core: plain Rust, with no drawing code.
pub mod goals;
pub mod notes;
pub mod project;
pub mod stats;
pub mod store;
pub mod tags;
pub mod text;
pub mod trash;
pub mod typewriter;

// What you see, drawn with GPUI.
pub mod app;
pub mod home;
pub mod manage;
pub mod panel;
pub mod progress;
pub mod style;
pub mod writing;
