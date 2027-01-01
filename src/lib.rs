//! Zamysel: a calm writing app for fiction.

// Finds words in a scene.
pub mod find;
// The core: plain Rust, with no drawing code.
pub mod goals;
// Finding bold, italics and headings, and hiding their symbols.
pub mod markdown;
// Which notes the Book notes page shows.
pub mod note_list;
// The idea, tags, goal and notes of a scene.
pub mod notes;
// The list of projects kept outside the Zamysel folder.
pub mod places;
// What the home page knows about a project.
pub mod project;
// Numbers about the writing, like sentences and reading time.
pub mod stats;
// The text of a scene, and every way of changing it.
pub mod story;
// Finding, opening and saving files.
pub mod store;
// The rules for tags.
pub mod tags;
// Counting words and finding the last sentence.
pub mod text;
// Putting things in the Mac's Trash.
pub mod trash;
// Typewriter mode.
pub mod typewriter;
// How wide the panels are.
pub mod widths;

// What you see, drawn with GPUI.
pub mod app;
// The page with every scene's notes.
pub mod book_notes;
// The box that the story is written in.
pub mod editor;
// The bar for finding and replacing words.
pub mod find_bar;
// The home page.
pub mod home;
// Renaming, moving and deleting scenes.
pub mod manage;
// The panel on the right.
pub mod panel;
// The Mac's own window for choosing a folder.
pub mod picker;
// The goals and stats at the bottom of it.
pub mod progress;
// Colours and shared pieces.
pub mod style;
// The writing page.
pub mod writing;
// The people in the story,
pub mod cast;
// the page about them,
pub mod characters;
// and what is known about them.
pub mod profile;
