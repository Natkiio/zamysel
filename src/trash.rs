//! Puts files in the computer's Trash, where the writer can get them back.

// Borrow Rust's way of naming a place on the disk.
use std::path::Path;

// Borrow our way of saying whether something worked.
use crate::store::Result;

/// Moves a file or folder to the Trash, or into the folder in `ZAMYSEL_TRASH`
/// when trying things out.
pub fn move_to_trash(path: &Path) -> Result<()> {
    // See if the tests gave us a pretend Trash:
    match std::env::var_os("ZAMYSEL_TRASH") {
        // If they did:
        Some(folder) => {
            // Work out where the file goes in it.
            let to = Path::new(&folder).join(path.file_name().unwrap_or_default());
            // Move the file there, or say what went wrong.
            std::fs::rename(path, to).map_err(|e| e.to_string())
        }
        // If not, use the real one.
        None => system_trash(path),
    }
}

// This version is only for the Mac.
#[cfg(target_os = "macos")]
// Puts something in the Mac's Trash.
fn system_trash(path: &Path) -> Result<()> {
    // Borrow the Mac's own tools for files, text and addresses.
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    // Write the path as text, or say that we can't.
    let path = path.to_str().ok_or("its name can't be read")?;
    // Turn it into the kind of address the Mac uses.
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    // Ask the Mac's file manager
    NSFileManager::defaultManager()
        // to put it in the Trash.
        .trashItemAtURL_resultingItemURL_error(&url, None)
        // If that fails, say why in the Mac's own words.
        .map_err(|e| e.localizedDescription().to_string())
}

// This version is for every other computer.
#[cfg(not(target_os = "macos"))]
// Stands in for the Trash there.
fn system_trash(_: &Path) -> Result<()> {
    // Say that it can't be done yet, and delete nothing.
    Err("this isn't ready on this computer yet".into())
}
