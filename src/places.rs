//! Remembers the projects that are kept outside the Zamysel folder, in one
//! small file. It only says where they are: the projects themselves stay put.

// Borrow these from Rust itself:
use std::{
    // files and folders,
    fs,
    // what can go wrong with them,
    io,
    // and places on the disk.
    path::{Component, Path, PathBuf},
};

// Borrow the tools that turn a list into text and back.
use serde::{Deserialize, Serialize};

// Borrow the storage code's safe ways of writing files.
use crate::store::{Result, free_copy_path, problem, write_safely};

/// One project that is kept somewhere else.
// Let it be copied, printed, compared, started empty, written and read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
// If something is missing from the file, leave it empty.
#[serde(default)]
// What we remember about it:
pub struct Place {
    // Where it is.
    pub folder: PathBuf,
    /// What to call it while its folder can't be found.
    pub title: String,
    /// When it was opened, in seconds since 1970.
    pub last_opened: u64,
}

/// Everything in the file.
// Let it be started empty, written and read.
#[derive(Default, Serialize, Deserialize)]
// If the list is missing, start with an empty one.
#[serde(default)]
// What the file has in it:
struct Places {
    // The projects, in no special order.
    project: Vec<Place>,
}

/// Reads the list. If that can't be done there is nothing to show from it.
pub fn read(file: &Path) -> Vec<Place> {
    // Read the text, turn it into a list, and use an empty one if either fails.
    let text = fs::read_to_string(file).unwrap_or_default();
    // Hand back the projects in it.
    toml::from_str::<Places>(&text).unwrap_or_default().project
}

/// Changes the list and saves it.
pub fn change(file: &Path, change: impl FnOnce(&mut Vec<Place>)) -> Result<()> {
    // Read what is there now:
    let text = match fs::read_to_string(file) {
        // if it worked, use it,
        Ok(text) => text,
        // if there is no file yet, start with nothing,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        // and if it can't be read, leave it alone and say so.
        Err(e) => return Err(problem("read its list of projects", e)),
    };
    // Turn the text into a list:
    let mut places = match toml::from_str::<Places>(&text) {
        // if it worked, use it,
        Ok(places) => places,
        // and if the file is damaged:
        Err(_) => {
            // Keep it under another name, in case someone wants to mend it.
            fs::rename(file, free_copy_path(file))
                // If that fails, say so.
                .map_err(|e| problem("keep its old list of projects", e))?;
            // Start a new list.
            Places::default()
        }
    };
    // Make the change.
    change(&mut places.project);
    // Turn the list back into text.
    let text = toml::to_string(&places).map_err(|e| problem("save its list of projects", e))?;
    // Find the folder that the file goes in.
    if let Some(folder) = file.parent() {
        // Make sure that it is there.
        fs::create_dir_all(folder).map_err(|e| problem("save its list of projects", e))?;
    }
    // Write the file safely.
    write_safely(file, &text).map_err(|e| problem("save its list of projects", e))
}

/// Whether two paths lead to the same folder, however they are written.
pub fn same(a: &Path, b: &Path) -> bool {
    // A way to find where a path really leads, if there is something there.
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.into());
    // See if both lead to the same place.
    real(a) == real(b)
}

/// Says where a project is kept, like `Documents / Novels`.
pub fn label(folder: &Path, home: &Path) -> String {
    // Take the folder that the project is in.
    let parent = folder.parent().unwrap_or(folder);
    // Where the Mac really keeps iCloud Drive.
    let icloud = home.join("Library/Mobile Documents/com~apple~CloudDocs");
    // Choose how the label starts, and what comes after that:
    let (start, rest) = if let Ok(rest) = parent.strip_prefix(&icloud) {
        // iCloud Drive goes by the name people know,
        ("iCloud Drive", rest)
    } else if let Ok(rest) = parent.strip_prefix(home) {
        // the writer's own folders don't need a start,
        ("", rest)
    } else if let Ok(rest) = parent.strip_prefix("/Volumes") {
        // and nor does another drive, as its name comes first.
        ("", rest)
    } else {
        // Anywhere else, show the whole way there.
        ("", parent)
    };
    // Take the folders' names one by one:
    let names = rest.components().filter_map(|part| match part {
        // a real name is used,
        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        // and signs like / are left out.
        _ => None,
    });
    // Put the start before them, if there is one.
    let start = Some(start.to_string()).filter(|start| !start.is_empty());
    // Gather them all.
    let names: Vec<String> = start.into_iter().chain(names).collect();
    // A long way there is cut down to its end, which says the most:
    let label = match names.len() {
        // a short one is shown whole,
        0..=3 => names.join(" / "),
        // and a long one shows only the last two folders.
        count => format!("… / {}", names[count - 2..].join(" / ")),
    };
    // See if there is anything to show:
    match label.is_empty() {
        // it is straight in the writer's home folder,
        true => "Home folder".into(),
        // or somewhere with a name.
        false => label,
    }
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // The next function is a test.
    #[test]
    // Checks how places are written.
    fn places_read_naturally() {
        // Try each of these:
        for (folder, expected) in [
            // a folder in Documents,
            ("/Users/anna/Documents/Novels/Book", "Documents / Novels"),
            // straight in the home folder,
            ("/Users/anna/Book", "Home folder"),
            // in iCloud Drive,
            (
                // which has a long real name,
                "/Users/anna/Library/Mobile Documents/com~apple~CloudDocs/Novels/Book",
                // but a short one for people,
                "iCloud Drive / Novels",
            ),
            // on another drive,
            ("/Volumes/USB drive/Novels/Book", "USB drive / Novels"),
            // and somewhere else.
            ("/opt/writing/Book", "opt / writing"),
            // A long way there keeps its end.
            ("/Users/anna/Documents/a/b/c/Book", "… / b / c"),
        ] {
            // See that the words are right.
            assert_eq!(label(Path::new(folder), Path::new("/Users/anna")), expected);
        }
    }

    // The next function is a test.
    #[test]
    // Checks that a list we can't read is never thrown away.
    fn a_damaged_list_is_kept() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose where the list goes.
        let file = dir.path().join("projects.toml");
        // Write something that isn't a list.
        fs::write(&file, "not [ toml").unwrap();
        // It counts as empty.
        assert_eq!(read(&file), []);
        // Make a project to add.
        let place = Place {
            // Where it is.
            folder: "/Books/One".into(),
            // Leave everything else empty.
            ..Default::default()
        };
        // Add it.
        change(&file, |places| places.push(place.clone())).unwrap();
        // It is in the list now.
        assert_eq!(read(&file), [place]);
        // Find where the damaged one should be.
        let old = free_name(dir.path());
        // It still has what was in it.
        assert_eq!(fs::read_to_string(old).unwrap(), "not [ toml");
    }

    // Finds the copy that was made of the damaged list.
    fn free_name(folder: &Path) -> PathBuf {
        // Look in the folder,
        fs::read_dir(folder)
            // Fail the test if that went wrong.
            .unwrap()
            // take each file's place,
            .map(|entry| entry.unwrap().path())
            // and find the one that says it is a copy.
            .find(|path| path.to_string_lossy().contains("Zamysel copy"))
            // Fail the test if that went wrong.
            .unwrap()
    }
}
