//! Asks the writer to choose a folder, with the Mac's own folder picker.

// Borrow Rust's way of keeping a place on the disk.
use std::path::PathBuf;

// Borrow the toolkit that draws the app.
use gpui_kit::*;

// Borrow our way of saying whether something worked.
use crate::store::Result;

/// Shows the folder picker, and answers when the writer is done with it.
/// `None` means they changed their mind. Tests answer through `ZAMYSEL_PICK`.
pub fn choose_folder(cx: &App) -> impl Future<Output = Result<Option<PathBuf>>> + use<> {
    // See if a test has an answer ready.
    let pretend = std::env::var_os("ZAMYSEL_PICK").map(PathBuf::from);
    // If it hasn't, ask for the real picker:
    let picker = pretend.is_none().then(|| {
        // It should let the writer choose:
        cx.prompt_for_paths(PathPromptOptions {
            // no files,
            files: false,
            // only folders,
            directories: true,
            // one at a time,
            multiple: false,
            // with “Open” on its button.
            prompt: Some("Open".into()),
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
            Ok(Err(e)) => Err(format!("Zamysel couldn't show the folder picker: {e}")),
        }
    }
}
