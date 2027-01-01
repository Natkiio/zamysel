//! Asks the writer to choose a folder or a picture, with the Mac's own window for that.

// Borrow Rust's way of keeping a place on the disk.
use std::path::PathBuf;

// Borrow the toolkit that draws the app.
use gpui_kit::*;

// Borrow our way of saying whether something worked.
use crate::store::Result;

/// Shows the folder picker, and answers when the writer is done with it.
/// `None` means they changed their mind. Tests answer through `ZAMYSEL_PICK`.
pub fn choose_folder(cx: &App) -> impl Future<Output = Result<Option<PathBuf>>> + use<> {
    // Ask for a folder, with “Open” on the button.
    choose(true, "Open", cx)
}

/// The same for a picture.
pub fn choose_picture(cx: &App) -> impl Future<Output = Result<Option<PathBuf>>> + use<> {
    // Ask for a file, with “Choose” on the button.
    choose(false, "Choose", cx)
}

// Shows the picker, for a folder or for a file.
fn choose(
    // Whether it is for a folder.
    folder: bool,
    // What the button says.
    button: &'static str,
    // The app.
    cx: &App,
    // It gives back the answer, once there is one.
) -> impl Future<Output = Result<Option<PathBuf>>> + use<> {
    // See if a test has an answer ready.
    let pretend = std::env::var_os("ZAMYSEL_PICK").map(PathBuf::from);
    // If it hasn't, ask for the real picker:
    let picker = pretend.is_none().then(|| {
        // It should let the writer choose:
        cx.prompt_for_paths(PathPromptOptions {
            // files, unless it is for a folder,
            files: !folder,
            // and the other way around,
            directories: folder,
            // one at a time,
            multiple: false,
            // with these words on its button.
            prompt: Some(button.into()),
        })
    });
    // The rest happens once there is an answer:
    async move {
        // If there is no real picker, use the test's answer:
        let Some(picker) = picker else {
            // An empty one means that the writer changed their mind.
            return Ok(pretend.filter(|folder| !folder.as_os_str().is_empty()));
        };
        // Wait for the writer, and see what happened:
        match picker.await {
            // They chose something, so take the folder.
            Ok(Ok(Some(folders))) => Ok(folders.into_iter().next()),
            // They changed their mind, or the app is closing.
            Ok(Ok(None)) | Err(_) => Ok(None),
            // The picker couldn't be shown.
            Ok(Err(e)) => Err(format!(
                // This is what to say.
                "Zamysel couldn't show the window for choosing: {e}"
            )),
        }
    }
}
