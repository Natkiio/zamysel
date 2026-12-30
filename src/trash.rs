//! Puts files in the computer's Trash, where the writer can get them back.

use std::path::Path;

use crate::store::Result;

/// Moves a file or folder to the Trash, or into the folder in `ZAMYSEL_TRASH`
/// when trying things out.
pub fn move_to_trash(path: &Path) -> Result<()> {
    match std::env::var_os("ZAMYSEL_TRASH") {
        Some(folder) => {
            let to = Path::new(&folder).join(path.file_name().unwrap_or_default());
            std::fs::rename(path, to).map_err(|e| e.to_string())
        }
        None => system_trash(path),
    }
}

#[cfg(target_os = "macos")]
fn system_trash(path: &Path) -> Result<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    let path = path.to_str().ok_or("its name can't be read")?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| e.localizedDescription().to_string())
}

#[cfg(not(target_os = "macos"))]
fn system_trash(_: &Path) -> Result<()> {
    Err("this isn't ready on this computer yet".into())
}
