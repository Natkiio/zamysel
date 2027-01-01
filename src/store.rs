//! Projects on disk. A project is a plain folder of Markdown files, and a small
//! `zamysel.toml` beside them remembers the order of the scenes.
//!
//! The rule for everything here: never lose the writer's words.

// Borrow these from Rust itself:
use std::{
    // a list that finds things by name,
    collections::HashMap,
    // files and folders,
    fs,
    // writing to files, and what can go wrong with it,
    io::{self, Write},
    // places on the disk,
    path::{Path, PathBuf},
    // and the clock.
    time::{SystemTime, UNIX_EPOCH},
};

// Borrow the tools that turn settings into text and back.
use serde::{Deserialize, Serialize};

// Borrow these from our own files:
use crate::{
    // the goals,
    goals::Goals,
    // and two ways of looking at a text.
    markdown::plain,
    // the scene's notes,
    notes::SceneNotes,
    // the list of projects kept somewhere else,
    places::{self, Place},
    // what the home page shows, and how many projects it has room for,
    project::{Project, RECENT_LIMIT},
    // our small questions about words,
    text::{count_words, last_sentence},
    // and the panels beside the writing.
    widths::Side,
};

// The file that holds a project's settings.
const SETTINGS_FILE: &str = "zamysel.toml";
/// Holds one file of notes for each scene, in the same chapter folders.
const NOTES_FOLDER: &str = "Scene notes";
/// Holds one file for each character, unless a chapter is called that already.
const CHARACTERS_FOLDER: &str = "Characters";
/// The folder for characters in a project with such a chapter.
const OTHER_CHARACTERS_FOLDER: &str = "Character profiles";

/// Errors are plain sentences, ready to show to the writer.
pub type Result<T> = std::result::Result<T, String>;

/// The folder that holds every project, normally `~/Zamysel`, and the list of
/// the projects that are kept somewhere else.
#[derive(Clone)]
// What the library knows.
pub struct Library {
    // Where the folder is.
    root: PathBuf,
    // Where the list is.
    places: PathBuf,
}

// What the library can do.
impl Library {
    // Makes a library with this folder and this list.
    pub fn new(root: impl Into<PathBuf>, places: impl Into<PathBuf>) -> Self {
        // Make a new one with:
        Self {
            // the folder,
            root: root.into(),
            // and the list.
            places: places.into(),
        }
    }

    /// `~/Zamysel`, or the folder in `ZAMYSEL_LIBRARY` when trying things out.
    pub fn default_location() -> Self {
        // Find the writer's home folder.
        let home = std::env::home_dir().unwrap_or_default();
        // See if someone chose another folder to try things out in:
        match std::env::var_os("ZAMYSEL_LIBRARY").map(PathBuf::from) {
            // if they did, keep the list in it too, away from the real one,
            Some(folder) => Self::new(&folder, folder.join(".projects.toml")),
            // and if not, use the usual places:
            None => Self::new(
                // the Zamysel folder,
                home.join("Zamysel"),
                // and where Mac apps keep their settings.
                home.join("Library/Application Support/Zamysel/projects.toml"),
            ),
        }
    }

    // Where the settings of the whole app are kept: beside the list of projects.
    fn settings(&self) -> PathBuf {
        // Take the list's name,
        let name = self.places.file_name().unwrap_or_default();
        // and put “settings” in place of “projects”.
        let name = name.to_string_lossy().replace("projects", "settings");
        // It is in the same folder.
        self.places.with_file_name(name)
    }

    /// Tells whether the writer chose light mode. If not, it is dark.
    pub fn light(&self) -> bool {
        // Read the settings, or use nothing if there are none.
        let text = fs::read_to_string(self.settings()).unwrap_or_default();
        // Turn them into a table, or use an empty one.
        let settings: toml::Table = toml::from_str(&text).unwrap_or_default();
        // See if it says so.
        settings.get("theme").and_then(|theme| theme.as_str()) == Some("light")
    }

    /// Remembers whether the writer wants light mode.
    pub fn set_light(&self, light: bool) -> Result<()> {
        // Find the file.
        let file = self.settings();
        // Read what is there, or start with nothing.
        let text = fs::read_to_string(&file).unwrap_or_default();
        // Keep any other settings in it.
        let mut settings: toml::Table = toml::from_str(&text).unwrap_or_default();
        // Choose the word for it.
        let theme = if light { "light" } else { "dark" };
        // Put it in.
        settings.insert("theme".into(), theme.into());
        // Turn it back into text.
        let text = settings.to_string();
        // Find the folder that the file goes in.
        if let Some(folder) = file.parent() {
            // Make sure that it is there.
            fs::create_dir_all(folder).map_err(|e| problem("save its settings", e))?;
        }
        // Write the file safely.
        write_safely(&file, &text).map_err(|e| problem("save its settings", e))
    }

    // Tells whether a project is straight in the Zamysel folder.
    fn is_ours(&self, folder: &Path) -> bool {
        // See if the folder it is in is that one.
        folder
            // take the folder it is in,
            .parent()
            // and compare the two.
            .is_some_and(|parent| places::same(parent, &self.root))
    }

    /// Makes sure a folder is a project before anything in it is touched.
    pub fn check(&self, folder: &Path) -> Result<()> {
        // Take its name, to use in the messages.
        let name = last_part(folder);
        // If there is no such folder:
        if !folder.is_dir() {
            // Say so, and what might help.
            return Err(format!(
                // what happened, and what might help.
                "“{name}” can’t be found. If it’s on a drive, plug the drive in and try again."
            ));
        }
        // Look for our settings file in it:
        match fs::metadata(folder.join(SETTINGS_FILE)) {
            // if it is there, this is a project,
            Ok(file) if file.is_file() => return Ok(()),
            // if we aren't allowed to look, say so,
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                // with the reason.
                return Err(problem(&format!("open “{name}”"), e));
            }
            // A folder in the Zamysel folder is a project without one too.
            _ if self.is_ours(folder) => return Ok(()),
            // and anything else isn't a project.
            _ => {}
        }
        // A way to tell whether a folder is a project.
        let is_project = |folder: &Path| folder.join(SETTINGS_FILE).is_file();
        // See if it is a chapter, or something else inside a project:
        if let Some(project) = folder.ancestors().skip(1).find(|above| is_project(above)) {
            // Take the project's name.
            let project = last_part(project);
            // Say which folder to choose.
            return Err(format!(
                // what it is part of, and what to choose.
                "“{name}” is part of “{project}”. Choose “{project}” instead."
            ));
        }
        // Look at what is in the folder.
        let mut inside = fs::read_dir(folder).into_iter().flatten().flatten();
        // See if there are projects in it:
        if inside.any(|entry| is_project(&entry.path())) {
            // Say that one of them should be chosen.
            return Err(format!(
                // what is in it, and what to choose.
                "“{name}” has projects inside it. Choose one of them instead."
            ));
        }
        // There is nothing here that we know:
        Err(format!(
            // say so, and what to look for.
            "“{name}” has no project in it. Choose the project’s main folder, the one with its \
             chapters inside. Nothing in this folder was changed."
        ))
    }

    /// Remembers a project that was opened, if it is kept somewhere else.
    pub fn remember(&self, folder: &Path) -> Result<()> {
        // The ones in the Zamysel folder are always found:
        if self.is_ours(folder) {
            // Stop here: there is nothing to do.
            return Ok(());
        }
        // Describe the project:
        let place = Place {
            // where it is,
            folder: folder.into(),
            // what it is called,
            title: Settings::read(folder)?.title,
            // and that it was opened just now.
            last_opened: now(),
        };
        // In the list:
        places::change(&self.places, |places| {
            // Take out what we knew about it.
            places.retain(|old| !places::same(&old.folder, folder));
            // Put in the new description.
            places.push(place);
        })
    }

    /// Takes a project off the list. The project itself is left alone.
    pub fn forget(&self, folder: &Path) -> Result<()> {
        // Keep every project but this one.
        places::change(&self.places, |places| {
            // Drop it, and keep the rest.
            places.retain(|old| old.folder != folder)
        })
    }

    /// Makes a new project with one empty scene, and returns its folder.
    pub fn create(&self, name: &str) -> Result<PathBuf> {
        // Drop spaces from both ends of the name.
        let name = name.trim();
        // Work out the new folder, or stop if the name can't be used.
        let folder = self.root.join(file_name(name)?);
        // Make sure that the Zamysel folder is there.
        fs::create_dir_all(&self.root).map_err(|e| problem("make the Zamysel folder", e))?;
        // `create_dir` refuses a folder that already exists, so a new project
        // can never land on top of an old one.
        fs::create_dir(&folder).map_err(|e| match e.kind() {
            // the name is taken,
            io::ErrorKind::AlreadyExists => format!("You already have a project called “{name}”."),
            // or something else went wrong.
            _ => problem("create the project", e),
        })?;
        // Set up the project, with:
        let mut project = OpenProject {
            // its settings:
            settings: Settings {
                // its title,
                title: name.into(),
                // and that it was opened just now,
                last_opened: now(),
                // Leave everything else as it normally is.
                ..Default::default()
            },
            // its folder,
            folder,
            // no scenes yet,
            scenes: Vec::new(),
            // and no goals to save.
            unsaved_goals: false,
        };
        // Add the first chapter, with an empty scene.
        project.add_scene("Chapter 1")?;
        // Hand back where the project is.
        Ok(project.folder)
    }

    /// The projects opened most recently, newest first. If one of them can be
    /// opened, that one comes first of all.
    pub fn recent(&self) -> Vec<Project> {
        // Look in the Zamysel folder. If it isn't there, there is nothing in it.
        let entries = fs::read_dir(&self.root).into_iter().flatten().flatten();
        // Describe each project in it:
        let mut found: Vec<Found> = entries
            // take its place,
            .map(|entry| entry.path())
            // keep only folders that aren't hidden,
            .filter(|folder| folder.is_dir() && !is_hidden(folder))
            // and read what we need.
            .map(|folder| Found::read(folder, None))
            // Gather the results into a list.
            .collect();
        // Go through the projects that are kept somewhere else:
        for place in places::read(&self.places) {
            // If we don't have this one already:
            if !found
                // Go through them one at a time.
                .iter()
                // and see if any is in the same place.
                .any(|other| places::same(&other.folder, &place.folder))
            {
                // Add it.
                found.push(Found::read(place.folder.clone(), Some(place)));
            }
        }
        // Put the newest first. If two are the same, go by name.
        found.sort_by(|a, b| (b.opened.cmp(&a.opened)).then_with(|| a.folder.cmp(&b.folder)));
        // Find the first one that can be opened:
        if let Some(i) = found.iter().position(|project| !project.missing) {
            // Take it out of its place,
            let first = found.remove(i);
            // and put it at the front, as the big card is for carrying on.
            found.insert(0, first);
        }
        // Keep only as many as there is room for.
        found.truncate(RECENT_LIMIT);
        // Now take what we found,
        found
            // Take them one at a time.
            .into_iter()
            // Number them, starting from 0.
            .enumerate()
            // and turn each one into what the home page shows:
            .map(|(i, found)| {
                // Start a project with:
                let mut project = Project {
                    // its title,
                    title: found.settings.title.clone(),
                    // its goal,
                    goal: found.settings.goal,
                    // how many days ago it was opened,
                    days_since_opened: (now().saturating_sub(found.opened) / 86_400) as u32,
                    // where it is kept,
                    place: found.place,
                    // and whether it can't be found.
                    missing: found.missing,
                    // Leave everything else as it normally is.
                    ..Default::default()
                };
                // The first one is the big card, which shows more.
                if i == 0 && !project.missing {
                    // Read what only the card needs.
                    fill_card(&mut project, &found.folder, found.settings);
                }
                // Remember where it is.
                project.folder = found.folder;
                // Hand it back.
                project
            })
            // Gather the results into a list.
            .collect()
    }
}

// A project that belongs on the home page.
struct Found {
    // When it was opened last.
    opened: u64,
    // Where it is.
    folder: PathBuf,
    // Its settings.
    settings: Settings,
    // Where to say that it is kept. Empty for the Zamysel folder.
    place: String,
    // Whether its folder is gone.
    missing: bool,
}

// How these are found.
impl Found {
    // Reads a project. The ones kept somewhere else come with what we remember.
    fn read(folder: PathBuf, listed: Option<Place>) -> Self {
        // It is missing if we expected a project here and there isn't one.
        let missing = listed.is_some() && !folder.join(SETTINGS_FILE).is_file();
        // Read its settings, or go by the folder's name if that fails.
        let mut settings = Settings::read(&folder).unwrap_or_else(|_| Settings::named(&folder));
        // Work out where to say that it is kept:
        let place = match &listed {
            // somewhere else needs a label,
            Some(_) => places::label(&folder, &std::env::home_dir().unwrap_or_default()),
            // and the Zamysel folder doesn't.
            None => String::new(),
        };
        // If it is missing, use what we remember:
        if let Some(listed) = listed.filter(|_| missing) {
            // when it was opened,
            settings.last_opened = listed.last_opened;
            // and what it is called.
            settings.title = listed.title;
        }
        // See when it was opened last:
        let opened = match settings.last_opened {
            // if we don't know, use when the folder last changed,
            0 => modified(&folder),
            // and otherwise use what was written down.
            time => time,
        };
        // Make a new one with:
        Self {
            // when it was opened,
            opened,
            // where it is,
            folder,
            // its settings,
            settings,
            // where to say that it is,
            place,
            // and whether it is missing.
            missing,
        }
    }
}

// Adds what only the big card shows.
fn fill_card(project: &mut Project, folder: &Path, settings: Settings) {
    // Look through the project's files.
    let open = OpenProject::with_settings(folder.into(), settings);
    // Add up the words of all the scenes.
    project.words = open.scenes.iter().map(|scene| scene.words as u32).sum();
    // Find the scene that was open last:
    if let Some(scene) = open.scenes.get(open.last_scene()) {
        // take its chapter,
        project.chapter = scene.chapter().into();
        // and its name.
        project.scene = scene.name().into();
        // Read its text, or use nothing if that fails.
        let text = fs::read_to_string(folder.join(&scene.path)).unwrap_or_default();
        // Find the last line with something in it.
        let last = text.lines().rfind(|line| !line.trim().is_empty());
        // Take its last sentence, without the Markdown symbols.
        project.last_line = last_sentence(&plain(last.unwrap_or_default())).into();
    }
}

// Let settings be copied, printed, started empty, written and read.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
// If a setting is missing from the file, use the usual one.
#[serde(default)]
// What is kept in a project's settings file.
struct Settings {
    // The title.
    title: String,
    // The goal for the whole project, in words.
    goal: Option<u32>,
    /// Kept as text, such as `2027-08-07`, so a mistake in a file edited by
    /// hand can't stop the project opening.
    deadline: Option<String>,
    /// Seconds since 1970.
    last_opened: u64,
    // The scene that was open last.
    last_scene: Option<String>,
    /// Every scene, in reading order.
    order: Vec<String>,
    /// The writer closed the panel on the right.
    panel_closed: bool,
    /// The writer closed the list of scenes on the left.
    sidebar_closed: bool,
    /// How wide the writer made the list of scenes, if they changed it.
    sidebar_width: Option<f32>,
    /// The same for the panel on the right.
    panel_width: Option<f32>,
    // Whether typewriter mode is on.
    typewriter: bool,
    /// The folder with the characters. Its files aren't scenes.
    characters: Option<String>,
    /// The writer likes the characters in a list, not as pictures.
    characters_as_list: bool,
    /// Anything a newer Zamysel wrote is kept as it was.
    #[serde(flatten)]
    // Anything we don't know, kept so that it isn't lost.
    other: toml::Table,
}

// What the settings can do.
impl Settings {
    // Makes settings for a folder that has none.
    fn named(folder: &Path) -> Self {
        // Make a new one with:
        Self {
            // Use the folder's name as the title.
            title: last_part(folder),
            // Leave everything else as it normally is.
            ..Default::default()
        }
    }

    // Reads the settings of a project.
    fn read(folder: &Path) -> Result<Self> {
        // Try to read the file:
        let text = match fs::read_to_string(folder.join(SETTINGS_FILE)) {
            // if it worked, use its text,
            Ok(text) => text,
            // if there is no file, start with new settings,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::named(folder)),
            // and if something else went wrong, say so.
            Err(e) => return Err(problem("read the project's settings", e)),
        };
        // Turn the text into settings. If that fails:
        let mut settings: Self = toml::from_str(&text).map_err(|_| {
            // say so,
            format!(
                // and tell the writer that the scenes are safe.
                "Zamysel can't understand {SETTINGS_FILE} in this project. Your scenes are safe."
            )
        })?;
        // If there is no title,
        if settings.title.is_empty() {
            // use the folder's name.
            settings.title = last_part(folder);
        }
        // Hand back the settings.
        Ok(settings)
    }
}

/// One scene in the list. `path` is inside the project, always with `/`.
#[derive(Clone, Debug, PartialEq)]
// One scene in a project.
pub struct Scene {
    // Where it is inside the project, like “Chapter 1/Scene 1.md”.
    pub path: String,
    // How many words it has.
    pub words: usize,
    /// Kept in the scene's notes file.
    pub tags: Vec<String>,
    /// From the same file. The scene's idea isn't one of them.
    pub notes: Vec<String>,
}

// What a scene can tell about itself.
impl Scene {
    // Tells which chapter it is in.
    pub fn chapter(&self) -> &str {
        // Everything before the last slash, or nothing if there is none.
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    // Tells what it is called.
    pub fn name(&self) -> &str {
        // Take everything after the last slash,
        let file = self.path.rsplit('/').next().unwrap_or_default();
        // without the “.md”.
        file.strip_suffix(".md").unwrap_or(file)
    }
}

// A project that is being worked on.
pub struct OpenProject {
    // Where it is.
    folder: PathBuf,
    // Its settings.
    settings: Settings,
    // Its scenes, in order.
    pub scenes: Vec<Scene>,
    /// The goals have changed since the settings were saved.
    unsaved_goals: bool,
}

// What an open project can do.
impl OpenProject {
    /// Opens a project folder. It always has at least one scene afterwards.
    pub fn open(folder: &Path) -> Result<Self> {
        // If the folder is gone:
        if !folder.is_dir() {
            // say so.
            return Err("That project's folder isn't there any more.".into());
        }
        // Read its settings and find its scenes.
        let mut project = Self::with_settings(folder.into(), Settings::read(folder)?);
        // Note that it was opened now.
        project.settings.last_opened = now();
        // If there are no scenes:
        if project.scenes.is_empty() {
            // make the first one.
            project.add_scene("Chapter 1")?;
        }
        // Write down which scene is open.
        project.remember_scene(project.last_scene())?;
        // Hand back the project.
        Ok(project)
    }

    // Finds the scenes of a project whose settings we have.
    fn with_settings(folder: PathBuf, settings: Settings) -> Self {
        // Start with:
        let mut project = Self {
            // the folder,
            folder,
            // the settings,
            settings,
            // no scenes yet,
            scenes: Vec::new(),
            // and no goals to save.
            unsaved_goals: false,
        };
        // Look for the scenes.
        project.rescan();
        // Hand back the project.
        project
    }

    // Tells the project's title.
    pub fn title(&self) -> &str {
        // It is in the settings.
        &self.settings.title
    }

    // Tells where a scene is on the disk.
    pub fn full_path(&self, scene: &Scene) -> PathBuf {
        // Put the project's folder in front of it.
        self.folder.join(&scene.path)
    }

    /// Where a scene's idea and notes are kept. The file may not exist yet.
    pub fn notes_path(&self, scene: &Scene) -> PathBuf {
        // The same place, but inside the folder for notes.
        self.folder.join(NOTES_FOLDER).join(&scene.path)
    }

    // The name of the folder with the characters, if there is one.
    fn characters_name(&self) -> Option<&str> {
        // Take it from the settings.
        let name = self.settings.characters.as_deref()?;
        // Someone may have changed that by hand, so it has to be a plain name
        let plain = file_name(name).is_ok_and(|tidy| tidy == name);
        // that isn't used for something else.
        (plain && !name.eq_ignore_ascii_case(NOTES_FOLDER)).then_some(name)
    }

    /// Where the characters are. A project that never had any has no such place.
    pub fn characters_folder(&self) -> Option<PathBuf> {
        // Put its name after the project's folder.
        self.characters_name().map(|name| self.folder.join(name))
    }

    /// Finds a place for the characters, and remembers it before anything is put
    /// there. That way their files can never be taken for scenes.
    pub fn make_characters_folder(&mut self) -> Result<PathBuf> {
        // If there is one already:
        if let Some(folder) = self.characters_folder() {
            // use that.
            return Ok(folder);
        }
        // These are the names to try:
        let names = [CHARACTERS_FOLDER, OTHER_CHARACTERS_FOLDER].map(String::from);
        // after those, the second one with a number.
        let more = (2..).map(|n| format!("{OTHER_CHARACTERS_FOLDER} {n}"));
        // Take the first that is free, so a chapter with that name stays a chapter.
        let free = names
            // go through them,
            .into_iter()
            // then through the ones with numbers,
            .chain(more)
            // until there is one that isn't used.
            .find(|name| !self.folder.join(name).exists());
        // Keep it.
        self.settings.characters = free;
        // Save that. If it fails:
        if let Err(problem) = self.write_settings() {
            // there is no such place after all,
            self.settings.characters = None;
            // and the writer should know.
            return Err(problem);
        }
        // Hand it back.
        self.characters_folder()
            // and say so if there is none.
            .ok_or("The characters have no folder yet.".into())
    }

    /// Whether the writer likes the characters in a list.
    pub fn characters_as_list(&self) -> bool {
        // It is in the settings.
        self.settings.characters_as_list
    }

    // Changes that, and remembers it.
    pub fn set_characters_as_list(&mut self, list: bool) -> Result<()> {
        // Keep the choice.
        self.settings.characters_as_list = list;
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    // Tells whether the panel on the right is open.
    pub fn panel_open(&self) -> bool {
        // It is, unless it was closed.
        !self.settings.panel_closed
    }

    // Opens or closes the panel, and remembers it.
    pub fn set_panel_open(&mut self, open: bool) -> Result<()> {
        // Keep the choice.
        self.settings.panel_closed = !open;
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    // Tells whether the list of scenes on the left is open.
    pub fn sidebar_open(&self) -> bool {
        // It is, unless it was closed.
        !self.settings.sidebar_closed
    }

    // Opens or closes the list of scenes, and remembers it.
    pub fn set_sidebar_open(&mut self, open: bool) -> Result<()> {
        // Keep the choice.
        self.settings.sidebar_closed = !open;
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    /// How wide the writer wants a panel to be.
    pub fn width(&self, side: Side) -> f32 {
        // Look in the settings:
        let width = match side {
            // for the list of scenes,
            Side::Left => self.settings.sidebar_width,
            // or for the panel on the right.
            Side::Right => self.settings.panel_width,
        };
        // If nothing is there use the usual width, and keep to the limits.
        side.allowed(width.unwrap_or(side.usual()))
    }

    /// Changes how wide a panel is, or puts it back to the usual width with
    /// `None`. It isn't saved until `write_settings`, as it changes quickly.
    pub fn set_width(&mut self, side: Side, width: Option<f32>) {
        // Keep it in the settings:
        match side {
            // for the list of scenes,
            Side::Left => self.settings.sidebar_width = width,
            // or for the panel on the right.
            Side::Right => self.settings.panel_width = width,
        }
    }

    // Tells whether typewriter mode is on.
    pub fn typewriter(&self) -> bool {
        // It is in the settings.
        self.settings.typewriter
    }

    // Turns typewriter mode on or off, and remembers it.
    pub fn set_typewriter(&mut self, on: bool) -> Result<()> {
        // Keep the choice.
        self.settings.typewriter = on;
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    /// Words in the whole project.
    pub fn words(&self) -> u32 {
        // Add up the words of every scene.
        self.scenes.iter().map(|scene| scene.words as u32).sum()
    }

    /// The project's goals. A scene's own goal is kept with its notes.
    pub fn goals(&self) -> Goals {
        // Hand back the goals:
        Goals {
            // a scene's goal is kept with the scene,
            scene: None,
            // the project's goal, unless it is 0,
            project: self.settings.goal.filter(|&goal| goal > 0),
            // and the deadline, if it is a real date.
            deadline: self.settings.deadline.as_ref().and_then(|d| d.parse().ok()),
        }
    }

    /// Saved by the next `save_goals`.
    pub fn set_goals(&mut self, goals: Goals) {
        // Look at the goals we had.
        let old = self.goals();
        // If the project's goal or the deadline is different:
        if (old.project, old.deadline) != (goals.project, goals.deadline) {
            // Keep the new goal.
            self.settings.goal = goals.project;
            // Keep the new deadline, written as text.
            self.settings.deadline = goals.deadline.map(|date| date.to_string());
            // Remember that they need saving.
            self.unsaved_goals = true;
        }
    }

    // Saves the goals if they have changed.
    pub fn save_goals(&mut self) -> Result<()> {
        // It depends on whether they have:
        match self.unsaved_goals {
            // if so, save the settings,
            true => self.write_settings(),
            // and if not, there is nothing to do.
            false => Ok(()),
        }
    }

    /// The scene the writer was last in, or the first one.
    pub fn last_scene(&self) -> usize {
        // Take the scene we wrote down.
        let last = self.settings.last_scene.as_deref();
        // Find it in the list, or use the first one.
        self.position(last.unwrap_or_default()).unwrap_or(0)
    }

    /// The scene last remembered, wherever it is now. `None` if it's gone.
    pub fn remembered(&self) -> Option<usize> {
        // Find the scene we wrote down, and answer nothing if it is gone.
        self.position(self.settings.last_scene.as_deref()?)
    }

    // Writes down which scene is open.
    pub fn remember_scene(&mut self, index: usize) -> Result<()> {
        // Keep its path.
        self.settings.last_scene = self.scenes.get(index).map(|scene| scene.path.clone());
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    // Finds a scene by its path.
    pub fn position(&self, path: &str) -> Option<usize> {
        // Look through them until one has this path.
        self.scenes.iter().position(|scene| scene.path == path)
    }

    /// Chapters in reading order, each with the positions of its scenes.
    pub fn chapters(&self) -> Vec<(&str, Vec<usize>)> {
        // Start with no chapters.
        let mut chapters: Vec<(&str, Vec<usize>)> = Vec::new();
        // Go through the scenes, numbered:
        for (i, scene) in self.scenes.iter().enumerate() {
            // Look among the chapters we have
            match chapters
                // one by one,
                .iter_mut()
                // for the chapter this scene is in.
                .find(|(name, _)| *name == scene.chapter())
            {
                // If we have it, add the scene to it.
                Some((_, scenes)) => scenes.push(i),
                // If not, start a new chapter with it.
                None => chapters.push((scene.chapter(), vec![i])),
            }
        }
        // Hand back the chapters.
        chapters
    }

    /// Reads the list of scenes again. Files that aren't in the saved order go
    /// last, so nothing is ever hidden.
    pub fn rescan(&mut self) {
        // Start with no files.
        let mut paths = Vec::new();
        // Find every scene in the project's folder.
        find_scenes(&self.folder, "", self.characters_name(), &mut paths);
        // Make a list of each scene's place in the order:
        let place: HashMap<&str, usize> = self
            // take the settings,
            .settings
            // and the order kept in them,
            .order
            // Go through them one at a time.
            .iter()
            // Number them, starting from 0.
            .enumerate()
            // and note each path with its number.
            .map(|(i, path)| (path.as_str(), i))
            // Gather the results into a list.
            .collect();
        // Sort what we found:
        paths.sort_by_key(|path| {
            // Look up its place. New ones go last.
            let i = place.get(path.as_str()).copied().unwrap_or(usize::MAX);
            // If two have the same place, go by name.
            (i, path.clone())
        });
        // Turn every path into a scene:
        self.scenes = paths
            // Take them one at a time.
            .into_iter()
            // for each one:
            .map(|path| {
                // Read the scene's file.
                let text = fs::read(self.folder.join(&path)).unwrap_or_default();
                // Count its words.
                let words = count_words(&String::from_utf8_lossy(&text));
                // Read the notes that belong to it.
                let SceneNotes { tags, notes, .. } = self.read_notes_of(&path);
                // Put it all together:
                Scene {
                    // where it is,
                    path,
                    // how many words it has,
                    words,
                    // its tags,
                    tags,
                    // and its notes.
                    notes,
                }
            })
            // Gather the results into a list.
            .collect();
    }

    // Reads the notes of the scene at this place in the project.
    fn read_notes_of(&self, path: &str) -> SceneNotes {
        // Read the file. Most scenes don't have one.
        let notes = fs::read(self.folder.join(NOTES_FOLDER).join(path)).unwrap_or_default();
        // Take it apart.
        SceneNotes::parse(&String::from_utf8_lossy(&notes))
    }

    /// Reads every scene's notes and tags again, in case another app changed them.
    pub fn reread_notes(&mut self) {
        // For each scene:
        for i in 0..self.scenes.len() {
            // Read its file.
            let SceneNotes { tags, notes, .. } = self.read_notes_of(&self.scenes[i].path);
            // Keep the tags,
            self.scenes[i].tags = tags;
            // and the notes.
            self.scenes[i].notes = notes;
        }
    }

    /// Adds an empty scene to the end of a chapter and returns its position.
    pub fn add_scene(&mut self, chapter: &str) -> Result<usize> {
        // Work out the chapter's folder.
        let folder = self.folder.join(chapter);
        // Make sure that it is there.
        fs::create_dir_all(&folder).map_err(|e| problem("make the chapter", e))?;
        // Try the numbers 1, 2, 3 and so on:
        for n in 1.. {
            // Make a name with the number.
            let name = format!("Scene {n}.md");
            // `create_new` refuses to open a file that already exists.
            match fs::File::create_new(folder.join(&name)) {
                // If the file could be made:
                Ok(_) => {
                    // Write its path:
                    let path = match chapter {
                        // with no chapter, only the name,
                        "" => name,
                        // and otherwise the chapter first.
                        chapter => format!("{chapter}/{name}"),
                    };
                    // Find where it goes in the list:
                    let at = self
                        // look at the scenes,
                        .scenes
                        // Go through them one at a time.
                        .iter()
                        // find the last one in this chapter,
                        .rposition(|scene| scene.chapter() == chapter)
                        // and take the place after it, or the very end.
                        .map_or(self.scenes.len(), |i| i + 1);
                    // Put it in the list,
                    self.scenes.insert(
                        // at that place,
                        at,
                        // as a scene with:
                        Scene {
                            // its path,
                            path,
                            // no words,
                            words: 0,
                            // no tags,
                            tags: Vec::new(),
                            // and no notes.
                            notes: Vec::new(),
                        },
                    );
                    // Save the settings, or stop if that fails.
                    self.write_settings()?;
                    // Hand back its place, and stop here.
                    return Ok(at);
                }
                // If that name is taken, try the next number.
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                // If something else went wrong, say so.
                Err(e) => return Err(problem("make the scene", e)),
            }
        }
        // The numbers never run out, so we can't get here.
        unreachable!("the loop only ends by returning")
    }

    /// Adds the next free `Chapter N` with one empty scene in it.
    pub fn add_chapter(&mut self) -> Result<usize> {
        // Start with 1.
        let mut n = 1;
        // While there is a chapter with this number:
        while self.folder.join(format!("Chapter {n}")).exists() {
            // try the next one.
            n += 1;
        }
        // Make the chapter, with an empty scene in it.
        self.add_scene(&format!("Chapter {n}"))
    }

    /// Renames a scene's file. Refuses a name that is already taken.
    pub fn rename_scene(&mut self, index: usize, name: &str) -> Result<()> {
        // Find the scene.
        let scene = &self.scenes[index];
        // Check the new name.
        let name = file_name(name)?;
        // If it is the same as before:
        if name == scene.name() {
            // Stop here: there is nothing to do.
            return Ok(());
        }
        // Work out the new path.
        let path = in_chapter(scene.chapter(), &format!("{name}.md"));
        // Move the scene's files there.
        self.relocate(index, path)?;
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    /// Moves a scene's file, and its notes, to another path in the project.
    fn relocate(&mut self, index: usize, path: String) -> Result<()> {
        // Find the scene.
        let scene = &self.scenes[index];
        // Describe it as it will be, with:
        let moved = Scene {
            // the new path,
            path,
            // and everything else as it was.
            ..scene.clone()
        };
        // Work out where it is and where it goes.
        let (from, to) = (self.full_path(scene), self.full_path(&moved));
        // If something is already there:
        if is_taken(&from, &to) {
            // say so,
            return Err(format!(
                // in these words,
                "That chapter already has a scene called “{}”.",
                // with the scene's name.
                moved.name()
            ));
        }
        // Make the folder it goes in.
        make_folder_for(&to)?;

        // Work out the same for its notes.
        let (notes_from, notes_to) = (self.notes_path(scene), self.notes_path(&moved));
        // See if it has any.
        let has_notes = notes_from.exists();
        // Move the notes first.
        move_notes(&notes_from, &notes_to)?;
        // Move the scene. If that fails:
        if let Err(e) = fs::rename(&from, &to) {
            // If we moved its notes:
            if has_notes {
                // Put the notes back beside the scene they belong to.
                let _ = fs::rename(&notes_to, &notes_from);
            }
            // Say what went wrong.
            return Err(problem("move the scene", e));
        }
        // If this scene is written down as the open one:
        if self.settings.last_scene.as_deref() == Some(&self.scenes[index].path) {
            // write down its new path.
            self.settings.last_scene = Some(moved.path.clone());
        }
        // Put the new description in the list.
        self.scenes[index] = moved;
        // Say that it worked.
        Ok(())
    }

    /// Moves a scene into `chapter`, in front of the scene now at `before`, or
    /// last if `before` is past the end. Returns the scene's new position.
    pub fn move_scene(&mut self, index: usize, chapter: &str, before: usize) -> Result<usize> {
        // Take a note of the chapter it is in now.
        let old_chapter = self.scenes[index].chapter().to_string();
        // If it goes to another chapter:
        if old_chapter != chapter {
            // Work out its file's name.
            let file = format!("{}.md", self.scenes[index].name());
            // Move its files.
            self.relocate(index, in_chapter(chapter, &file))?;
        }
        // Take it out of the list.
        let scene = self.scenes.remove(index);
        // If it was above its new place, that place has moved up by one.
        let to = if before > index { before - 1 } else { before };
        // Never go past the end of the list.
        let to = to.min(self.scenes.len());
        // Put it back in at its new place.
        self.scenes.insert(to, scene);
        // Clear away the old chapter if it is empty now.
        self.remove_if_empty(&old_chapter);
        // Save the settings, or stop if that fails.
        self.write_settings()?;
        // Hand back the new place.
        Ok(to)
    }

    /// Renames a chapter's folder, and returns the chapter's new path.
    pub fn rename_chapter(&mut self, chapter: &str, name: &str) -> Result<String> {
        // Check the new name.
        let name = file_name(name)?;
        // Work out the new path:
        let new = match chapter.rsplit_once('/') {
            // a chapter inside another folder stays there,
            Some((parent, _)) => format!("{parent}/{name}"),
            // and otherwise the name is all there is.
            None => name.to_string(),
        };
        // If it is the same as before:
        if new == chapter {
            // There is nothing to do.
            return Ok(new);
        }
        // If it is the name of the folder for notes:
        if new.eq_ignore_ascii_case(NOTES_FOLDER) {
            // say no,
            return Err(format!(
                // and explain why.
                "Zamysel keeps your notes in “{NOTES_FOLDER}”. Try another name."
            ));
        }
        // If it is the name of the folder for characters:
        if self
            // take that name, if there is one,
            .characters_name()
            // and compare it. Capitals don't matter.
            .is_some_and(|ours| ours.eq_ignore_ascii_case(&new))
        {
            // say no, and explain why.
            return Err(format!(
                // This is what to say.
                "Zamysel keeps your characters in “{new}”. Try another name."
            ));
        }
        // Work out where the folder is and where it goes.
        let (from, to) = (self.folder.join(chapter), self.folder.join(&new));
        // If something is already there:
        if is_taken(&from, &to) {
            // say so.
            return Err(format!("You already have a chapter called “{name}”."));
        }
        // Find the folder for notes.
        let notes = self.folder.join(NOTES_FOLDER);
        // Work out the same for this chapter's notes.
        let (notes_from, notes_to) = (notes.join(chapter), notes.join(&new));
        // See if it has any.
        let has_notes = notes_from.exists();
        // Move the notes first.
        move_notes(&notes_from, &notes_to)?;
        // Move the chapter. If that fails:
        if let Err(e) = fs::rename(&from, &to) {
            // If we moved its notes:
            if has_notes {
                // put them back.
                let _ = fs::rename(&notes_to, &notes_from);
            }
            // Say what went wrong.
            return Err(problem("rename the chapter", e));
        }
        // Chapters inside this one move with it.
        let inside = format!("{chapter}/");
        // Take the path of every scene in the list,
        let paths = self.scenes.iter_mut().map(|scene| &mut scene.path);
        // and of the open scene we wrote down:
        for path in paths.chain(&mut self.settings.last_scene) {
            // If it is in this chapter:
            if let Some(rest) = path.strip_prefix(&inside) {
                // write the new name in front of it.
                *path = format!("{new}/{rest}");
            }
        }
        // Save the settings, or stop if that fails.
        self.write_settings()?;
        // Hand back the new path.
        Ok(new)
    }

    /// Puts a scene and its notes in the Trash, using `trash`.
    pub fn delete_scene(
        // This object, which we may change.
        &mut self,
        // Which one, counting from 0.
        index: usize,
        // How to put something in the Trash.
        trash: impl Fn(&Path) -> Result<()>,
        // It gives back what is needed for Undo.
    ) -> Result<Deleted> {
        // Take the scene's name.
        let name = self.scenes[index].name().to_string();
        // Delete just this one.
        self.delete(name, &[index], trash)
    }

    /// Puts a chapter's scenes and their notes in the Trash, using `trash`.
    pub fn delete_chapter(
        // This object, which we may change.
        &mut self,
        // The chapter to delete.
        chapter: &str,
        // How to put something in the Trash.
        trash: impl Fn(&Path) -> Result<()>,
        // It gives back what is needed for Undo.
    ) -> Result<Deleted> {
        // Go through the scenes,
        let scenes: Vec<usize> = (0..self.scenes.len())
            // and keep the ones in this chapter.
            .filter(|&i| self.scenes[i].chapter() == chapter)
            // Gather the results into a list.
            .collect();
        // Take the chapter's name.
        let name = last_part(Path::new(chapter));
        // Delete them all together.
        self.delete(name, &scenes, trash)
    }

    /// A copy goes in the Trash first. The files are only removed once it's
    /// there, so at every moment the words are in at least one place.
    fn delete(
        // This object, which we may change.
        &mut self,
        // What to call it in the Trash.
        name: String,
        // Which scenes to delete.
        indexes: &[usize],
        // How to put something in the Trash.
        trash: impl Fn(&Path) -> Result<()>,
        // It gives back what is needed for Undo.
    ) -> Result<Deleted> {
        // If this would delete every scene:
        if indexes.len() == self.scenes.len() {
            // say no, as there has to be something to write in.
            return Err("A project needs at least one scene, so this one has to stay.".into());
        }
        // A way to say what went wrong.
        let failed = |e: &dyn std::fmt::Display| problem(&format!("move “{name}” to the Trash"), e);
        // What we will need for Undo.
        let mut scenes = Vec::new();
        // For each scene:
        for &index in indexes {
            // Find it.
            let scene = &self.scenes[index];
            // Read its text.
            let text = fs::read(self.full_path(scene)).map_err(|e| failed(&e))?;
            // Read its notes:
            let notes = match fs::read(self.notes_path(scene)) {
                // if there are some, keep them,
                Ok(notes) => Some(notes),
                // if there aren't, that is fine,
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                // and if something else went wrong, stop.
                Err(e) => return Err(failed(&e)),
            };
            // Keep for Undo:
            scenes.push(DeletedScene {
                // its place in the list,
                index,
                // its description,
                scene: scene.clone(),
                // its text,
                text,
                // and its notes.
                notes,
            });
        }

        // Start a list of what goes in the Trash.
        let mut files = Vec::new();
        // For each scene:
        for deleted in &scenes {
            // Its text goes in the same folder as before.
            files.push((PathBuf::from(&deleted.scene.path), &deleted.text[..]));
            // If it has notes:
            if let Some(notes) = &deleted.notes {
                // they do too.
                files.push((
                    // This is where they go,
                    Path::new(NOTES_FOLDER).join(&deleted.scene.path),
                    // and this is what is in them.
                    &notes[..],
                ));
            }
        }
        // Put a copy of all of it there. If that fails, stop here. Nothing is lost.
        put_in_trash(&name, &files, trash).map_err(|e| failed(&e))?;

        // So far all is well.
        let mut removed = Ok(());
        // For each scene:
        for deleted in &scenes {
            // Take its description.
            let scene = &deleted.scene;
            // Now that the Trash has a copy,
            let result =
                // remove the scene, but only if it is still the same.
                remove_unchanged(&self.full_path(scene), &deleted.text).and_then(
                    // Then look at its notes:
                    |()| match &deleted.notes {
                        // if it has some, remove them in the same way,
                        Some(notes) => remove_unchanged(&self.notes_path(scene), notes),
                        // and if not, that is fine.
                        None => Ok(()),
                    },
                );
            // Remember the first thing that went wrong.
            removed = removed.and(result);
            // Clear away the chapter if it is empty now.
            self.remove_if_empty(scene.chapter());
        }
        // In the list of scenes,
        self.scenes
            // keep only the ones that are still there.
            .retain(|scene| self.folder.join(&scene.path).exists());
        // If something went wrong, say so.
        removed.map_err(|e| failed(&e))?;
        // Save the settings, or stop if that fails.
        self.write_settings()?;
        // Hand back what is needed for Undo.
        Ok(Deleted { name, scenes })
    }

    /// Puts deleted scenes back where they were. The copy in the Trash stays.
    /// If it fails part way, `deleted` still holds what isn't back yet.
    pub fn restore(&mut self, deleted: &mut Deleted) -> Result<()> {
        // While there are scenes to bring back:
        while let Some(next) = deleted.scenes.first() {
            // Take the next one.
            let mut scene = next.scene.clone();
            // See if its name has been taken:
            if self.full_path(&scene).exists() {
                // Something new has that name. Keep both.
                let copy = last_part(&free_copy_path(&self.full_path(&scene)));
                // Use the name of a copy.
                scene.path = in_chapter(scene.chapter(), &copy);
            }
            // If it had notes:
            if let Some(notes) = &next.notes {
                // Work out where they go.
                let mut path = self.notes_path(&scene);
                // If something is there already:
                if path.exists() {
                    // use the name of a copy.
                    path = free_copy_path(&path);
                }
                // Write the notes.
                write_new(&path, notes)?;
            }
            // Write the text.
            write_new(&self.full_path(&scene), &next.text)?;
            // Find its old place, but never past the end.
            let at = next.index.min(self.scenes.len());
            // Put it back in the list.
            self.scenes.insert(at, scene);
            // This one is done.
            deleted.scenes.remove(0);
        }
        // Save the settings, and say whether that worked.
        self.write_settings()
    }

    /// Clears away a chapter's folders once nothing is left in them.
    fn remove_if_empty(&self, chapter: &str) {
        // Only for real chapters:
        if !chapter.is_empty() {
            // `remove_dir` refuses a folder that still has something in it.
            let _ = fs::remove_dir(self.folder.join(chapter));
            // Do the same for its folder of notes.
            let _ = fs::remove_dir(self.folder.join(NOTES_FOLDER).join(chapter));
        }
    }

    // Saves the settings.
    pub fn write_settings(&mut self) -> Result<()> {
        // Write down the order the scenes are in.
        self.settings.order = self.scenes.iter().map(|scene| scene.path.clone()).collect();
        // Turn the settings into text.
        let text = toml::to_string(&self.settings).map_err(|e| problem("save the order", e))?;
        // Write the file safely,
        write_safely(&self.folder.join(SETTINGS_FILE), &text)
            // or say what went wrong.
            .map_err(|e| problem("save the project's settings", e))?;
        // The goals are saved now too.
        self.unsaved_goals = false;
        // Say that it worked.
        Ok(())
    }
}

/// Scenes that were just deleted, kept so that Undo can put them back.
pub struct Deleted {
    /// The scene or chapter that was deleted.
    pub name: String,
    // The scenes, with all that was in them.
    scenes: Vec<DeletedScene>,
}

// One deleted scene.
struct DeletedScene {
    // Which one, counting from 0.
    index: usize,
    // Its description.
    scene: Scene,
    // Its text.
    text: Vec<u8>,
    // Its notes, if it had any.
    notes: Option<Vec<u8>>,
}

/// The scene being written, and what we last saw in its file.
pub struct SceneFile {
    // Where the file is.
    path: PathBuf,
    // What the file had in it when we last looked.
    on_disk: String,
    // The number of the newest save.
    revision: u64,
}

// What a file can do.
impl SceneFile {
    /// Opens a scene and returns its text.
    pub fn open(path: PathBuf) -> Result<(Self, String)> {
        // Do it in the usual way.
        Self::open_the("scene", path)
    }

    /// Opens a file. `what` says what is in it, for when that goes wrong.
    pub fn open_the(what: &str, path: PathBuf) -> Result<(Self, String)> {
        // Read the text, or say what went wrong.
        let text =
            // This is how to do that.
            fs::read_to_string(&path).map_err(|e| problem(&format!("open the {what}"), e))?;
        // Remember:
        let file = Self {
            // where it is,
            path,
            // what is in it,
            on_disk: text.clone(),
            // and that nothing has been saved yet.
            revision: 0,
        };
        // Hand back the file and its text.
        Ok((file, text))
    }

    /// Opens a file that may not exist yet. It's only made when there is
    /// something to save. A file that can't be read is left alone, and ours goes
    /// beside it.
    pub fn open_or_new(path: PathBuf) -> (Self, String) {
        // Try to read the file:
        let (path, text) = match fs::read_to_string(&path) {
            // if it worked, use its text,
            Ok(text) => (path, text),
            // if there isn't one, start with nothing,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (path, String::new()),
            // and if it can't be read, leave it alone and use a copy.
            Err(_) => (free_copy_path(&path), String::new()),
        };
        // Remember:
        let file = Self {
            // where it is,
            path,
            // what is in it,
            on_disk: text.clone(),
            // and that nothing has been saved yet.
            revision: 0,
        };
        // Hand back the file and its text.
        (file, text)
    }

    // Tells where the file is.
    pub fn path(&self) -> &Path {
        // Give the place.
        &self.path
    }

    /// Call after the file has been renamed.
    pub fn moved_to(&mut self, path: PathBuf) {
        // Remember the new place.
        self.path = path;
    }

    /// Saves the text. `revision` goes up with every save asked for, so a slow
    /// save that arrives late can't replace newer words with older ones.
    ///
    /// If another app changed the file, that version is left alone and ours
    /// goes into a copy beside it. `path` is then the copy's path.
    pub fn save(&mut self, text: &str, revision: u64) -> Result<()> {
        // If something newer has been saved already:
        if revision < self.revision {
            // Stop here: there is nothing to do.
            return Ok(());
        }
        // If the file already has these words:
        if text == self.on_disk {
            // note that this save is done.
            self.revision = revision;
            // Stop here: there is nothing to do.
            return Ok(());
        }
        // See if another app changed the file:
        let changed_elsewhere = match fs::read(&self.path) {
            // it did if the words are neither the old ones nor the new ones.
            Ok(found) => found != self.on_disk.as_bytes() && found != text.as_bytes(),
            // Deleted by another app: writing it again brings the words back.
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            // If we can't tell, don't touch it.
            Err(e) => return Err(problem("save", e)),
        };
        // If it was changed:
        if changed_elsewhere {
            // leave it, and write to a copy instead.
            self.path = free_copy_path(&self.path);
        }
        // Find the folder the file is in.
        if let Some(folder) = self.path.parent() {
            // Make sure that it is there.
            fs::create_dir_all(folder).map_err(|e| problem("save", e))?;
        }
        // Write the words safely.
        write_safely(&self.path, text).map_err(|e| problem("save", e))?;
        // Remember what is in the file now.
        self.on_disk = text.into();
        // Remember which save this was.
        self.revision = revision;
        // Say that it worked.
        Ok(())
    }
}

/// Gives a copied scene a copy of the notes too, unless it already has some.
pub fn copy_notes(from: &Path, to: &Path) -> Result<()> {
    // Only if there are notes, and nothing at the new place:
    if from.exists() && !to.exists() {
        // Copy them.
        fs::copy(from, to).map_err(|e| problem("copy the notes", e))?;
    }
    // Say that it worked.
    Ok(())
}

// Puts a chapter and a file's name together.
fn in_chapter(chapter: &str, file: &str) -> String {
    // It depends on the chapter:
    match chapter {
        // with none, use only the name,
        "" => file.to_string(),
        // and otherwise put the chapter first.
        chapter => format!("{chapter}/{file}"),
    }
}

// Makes the folder that a file goes in.
fn make_folder_for(path: &Path) -> Result<()> {
    // Work out which folder that is.
    let folder = path.parent().unwrap_or(path);
    // Make it, or say what went wrong.
    fs::create_dir_all(folder).map_err(|e| problem("make the folder", e))
}

/// Moves a notes file or folder, if there is one. Notes left at the new place
/// by something that's gone are kept, out of the way.
fn move_notes(from: &Path, to: &Path) -> Result<()> {
    // If something is already there:
    if is_taken(from, to) {
        // give it the name of a copy.
        fs::rename(to, free_copy_path(to)).map_err(|e| problem("move the old notes", e))?;
    }
    // If there are notes to move:
    if from.exists() {
        // Make the folder they go in.
        make_folder_for(to)?;
        // Move them.
        fs::rename(from, to).map_err(|e| problem("move the notes", e))?;
    }
    // Say that it worked.
    Ok(())
}

/// Puts copies of files in the Trash, together in a folder with this name.
pub(crate) fn put_in_trash(
    // What to call the folder.
    name: &str,
    // Where each file goes in it, and what is in the file.
    files: &[(PathBuf, &[u8])],
    // How to put something in the Trash.
    trash: impl Fn(&Path) -> Result<()>,
    // It gives back whether it worked.
) -> Result<()> {
    // Make the copies in a temporary folder.
    let temporary = std::env::temp_dir().join(format!(
        // Its name has two numbers in it,
        "zamysel-{}-{}",
        // this app's own number,
        std::process::id(),
        // and the time:
        SystemTime::now()
            // since 1970,
            .duration_since(UNIX_EPOCH)
            // or 0 if the clock is wrong,
            .unwrap_or_default()
            // in very small steps, so that no two are the same.
            .as_nanos()
    ));
    // Inside it, make a folder with the name for the Trash.
    let bundle = temporary.join(name);
    // Try all of this:
    let copied = (|| {
        // For each file:
        for (path, contents) in files {
            // Write a copy.
            write_new(&bundle.join(path), contents)?;
        }
        // Put the whole folder in the Trash.
        trash(&bundle)
    })();
    // Clear away the temporary folder.
    let _ = fs::remove_dir_all(&temporary);
    // Say whether it worked.
    copied
}

/// Writes a file that must not exist yet.
pub(crate) fn write_new(path: &Path, contents: &[u8]) -> Result<()> {
    // Make the folder it goes in.
    make_folder_for(path)?;
    // Make the file, but only if there isn't one.
    fs::File::create_new(path)
        // If that worked:
        .and_then(|mut file| {
            // Write everything into it.
            file.write_all(contents)?;
            // Wait until it is really on the disk.
            file.sync_all()
        })
        // If anything failed, say so.
        .map_err(|e| problem("write the file", e))
}

/// Removes a file, unless another app has changed it since it was read.
pub(crate) fn remove_unchanged(path: &Path, contents: &[u8]) -> Result<()> {
    // Look at the file:
    match fs::read(path) {
        // if it is what we expect, remove it,
        Ok(now) if now == contents => fs::remove_file(path).map_err(|e| e.to_string()),
        // if it is different, leave it,
        Ok(_) => Err("another app just changed it".into()),
        // if it is gone already, that is fine,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        // and if something else went wrong, say so.
        Err(e) => Err(e.to_string()),
    }
}

/// Whether renaming `from` to `to` would land on another file.
pub(crate) fn is_taken(from: &Path, to: &Path) -> bool {
    // A way to write a path in small letters.
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    // If the two names differ by more than capitals:
    if lower(from) != lower(to) {
        // just see if something is there.
        return to.exists();
    }
    // Macs treat `kitchen` and `Kitchen` as one file, so when only the capitals
    // change, look for a file with exactly the new name.
    let entries = to.parent().and_then(|folder| fs::read_dir(folder).ok());
    // If the folder could be read:
    entries.is_some_and(|mut entries| {
        // see if it has something with exactly this name.
        entries.any(|entry| entry.is_ok_and(|entry| Some(&*entry.file_name()) == to.file_name()))
    })
}

/// Writes to a temporary file, then swaps it in. A crash halfway leaves the old
/// file whole.
pub(crate) fn write_safely(path: &Path, text: &str) -> io::Result<()> {
    // Choose a hidden name beside the real file.
    let temporary = path.with_file_name(format!(".{}.saving", last_part(path)));
    // Make that file.
    let mut file = fs::File::create(&temporary)?;
    // Write the text into it.
    file.write_all(text.as_bytes())?;
    // Wait until it is really on the disk.
    file.sync_all()?;
    // Swap it in for the real file, all at once.
    fs::rename(&temporary, path)
}

// Finds a name for a copy.
pub(crate) fn free_copy_path(path: &Path) -> PathBuf {
    // Take the file's name.
    let name = last_part(path);
    // Cut the ending off:
    let (name, ending) = match name.strip_suffix(".md") {
        // for a scene, that is “.md”,
        Some(name) => (name, ".md"),
        // and anything else has none.
        None => (name.as_str(), ""),
    };
    // A copy of a copy is `copy 2`, not `copy) (copy`.
    let name = name.split(" (Zamysel copy").next().unwrap_or(name);
    // Try the numbers 1, 2, 3 and so on:
    (1..)
        // Make a name with the number:
        .map(|n| match n {
            // the first copy has no number,
            1 => path.with_file_name(format!("{name} (Zamysel copy){ending}")),
            // and the others do.
            n => path.with_file_name(format!("{name} (Zamysel copy {n}){ending}")),
        })
        // Take the first one that isn't used.
        .find(|path| !path.exists())
        // There always is one.
        .expect("there is always a free number")
}

// Finds every scene in a folder, and in the folders inside it.
fn find_scenes(
    // The folder to look in.
    folder: &Path,
    // How that folder is called inside the project.
    inside: &str,
    // The folder with the characters, if there is one.
    characters: Option<&str>,
    // The scenes we have found.
    found: &mut Vec<String>,
    // It gives back nothing.
) {
    // Look in the folder. If that can't be done,
    let Ok(entries) = fs::read_dir(folder) else {
        // Stop here.
        return;
    };
    // For each thing in it:
    for entry in entries.flatten() {
        // Take its place and its name.
        let (path, name) = (entry.path(), last_part(&entry.path()));
        // Some folders at the top hold something else:
        let ours = name == NOTES_FOLDER
            // the one for notes, and the one for characters.
            || characters.is_some_and(|ours| ours.eq_ignore_ascii_case(&name));
        // If it is hidden, or one of those:
        if is_hidden(&path) || (inside.is_empty() && ours) {
            // skip it.
            continue;
        }
        // Write its path:
        let name = match inside {
            // at the top, only the name,
            "" => name,
            // and otherwise the folders first.
            inside => format!("{inside}/{name}"),
        };
        // See what kind of thing it is:
        match entry.file_type() {
            // look inside a folder,
            Ok(kind) if kind.is_dir() => find_scenes(&path, &name, characters, found),
            // and keep a file that ends in “.md”.
            Ok(kind) if kind.is_file() && name.ends_with(".md") => found.push(name),
            // Ignore anything else.
            _ => {}
        }
    }
}

/// Checks that a title can be used as a file name on a Mac and on Windows.
pub(crate) fn file_name(name: &str) -> Result<&str> {
    // Drop spaces from both ends.
    let name = name.trim();
    // If nothing is left:
    if name.is_empty() {
        // ask for a name.
        return Err("Give it a name first.".into());
    }
    // If there is a full stop at either end:
    if name.starts_with('.') || name.ends_with('.') {
        // say that it can't be there.
        return Err("A name can't start or end with a full stop.".into());
    }
    // Look in the name
    if let Some(c) = name
        // letter by letter
        .chars()
        // for one that can't be in a file's name.
        .find(|c| c.is_control() || r#"/\:*?"<>|"#.contains(*c))
    {
        // Say which one it is.
        return Err(format!("A name can't have {c} in it."));
    }
    // If it is longer than a file's name can be:
    if name.len() > 200 {
        // say so.
        return Err("That name is too long.".into());
    }
    // Hand back the tidy name.
    Ok(name)
}

// Tells whether a file is hidden.
pub(crate) fn is_hidden(path: &Path) -> bool {
    // Hidden names start with a dot.
    last_part(path).starts_with('.')
}

// Tells the last part of a path, like “Scene 1.md”.
pub(crate) fn last_part(path: &Path) -> String {
    // Take the name,
    path.file_name()
        // or nothing if there isn't one,
        .unwrap_or_default()
        // and turn it into text,
        .to_string_lossy()
        // of our own.
        .into_owned()
}

// Writes what went wrong in a way people can read.
pub(crate) fn problem(action: &str, error: impl std::fmt::Display) -> String {
    // What we were doing, and then why it failed.
    format!("Zamysel couldn't {action}: {error}")
}

// Turns a time into a number of seconds.
fn seconds(time: SystemTime) -> u64 {
    // Count from the start of 1970,
    time.duration_since(UNIX_EPOCH)
        // in seconds, or 0 if it was before that.
        .map_or(0, |time| time.as_secs())
}

// Tells the time right now.
fn now() -> u64 {
    // Ask the computer's clock.
    seconds(SystemTime::now())
}

// Tells when a file was last changed.
fn modified(path: &Path) -> u64 {
    // Ask the disk about it,
    fs::metadata(path)
        // take the time,
        .and_then(|data| data.modified())
        // and turn it into seconds, or 0 if that fails.
        .map_or(0, seconds)
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // Makes an empty library for a test.
    fn library() -> (tempfile::TempDir, Library) {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Put a library in it.
        let library = Library::new(dir.path().join("Zamysel"), dir.path().join("projects.toml"));
        // Hand back both.
        (dir, library)
    }

    // A quick way to see the scenes' paths.
    fn names(project: &OpenProject) -> Vec<&str> {
        // Take the path of each one.
        project.scenes.iter().map(|s| s.path.as_str()).collect()
    }

    // The next function is a test.
    #[test]
    // Checks what a new project looks like.
    fn a_new_project_is_a_folder_with_one_empty_scene() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make one, with extra spaces in its name.
        let folder = library.create("  The Clockmaker ").unwrap();
        // The folder has the tidy name.
        assert!(folder.ends_with("Zamysel/The Clockmaker"));
        // Open that project.
        let project = OpenProject::open(&folder).unwrap();
        // So has the project.
        assert_eq!(project.title(), "The Clockmaker");
        // It has one chapter with one scene.
        assert_eq!(names(&project), ["Chapter 1/Scene 1.md"]);
    }

    // Makes a project outside the library, with some words in it.
    fn project_elsewhere(dir: &tempfile::TempDir) -> PathBuf {
        // Use a second library to make it.
        let other = Library::new(dir.path().join("Novels"), dir.path().join("other.toml"));
        // Make the project.
        let folder = other.create("The Lighthouse").unwrap();
        // Write something in its scene.
        fs::write(folder.join("Chapter 1/Scene 1.md"), "The lamp went out.").unwrap();
        // Hand back where it is.
        folder
    }

    // Reads every file in a folder, to see later whether anything changed.
    fn everything_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        // Start with nothing.
        let mut all = Vec::new();
        // For each thing in the folder:
        for entry in fs::read_dir(folder).unwrap() {
            // Take its place.
            let path = entry.unwrap().path();
            // See what it is:
            match path.is_dir() {
                // look inside a folder,
                true => all.extend(everything_in(&path)),
                // and read a file.
                false => all.push((path.clone(), fs::read(&path).unwrap())),
            }
        }
        // Put them in order, so that two lists can be compared.
        all.sort();
        // Hand back the list.
        all
    }

    // The next function is a test.
    #[test]
    // Checks projects that aren't in the Zamysel folder.
    fn projects_kept_elsewhere_are_remembered_and_stay_put() {
        // Make an empty library to try things in.
        let (dir, library) = library();
        // Make a project in it, opened a while ago.
        let ours = library.create("Ours").unwrap();
        // Make one somewhere else.
        let folder = project_elsewhere(&dir);
        // Take a note of everything in it.
        let before = everything_in(&folder);
        // It is a project.
        library.check(&folder).unwrap();
        // Remember both.
        library.remember(&ours).unwrap();
        // The one from somewhere else too.
        library.remember(&folder).unwrap();
        // Remembering one twice shouldn't list it twice.
        library.remember(&folder).unwrap();
        // Only the one from somewhere else is written down.
        assert_eq!(places::read(&library.places).len(), 1);
        // Nothing in it has changed.
        assert_eq!(everything_in(&folder), before);
        // Both are on the home page.
        let recent = library.recent();
        // There are two of them.
        assert_eq!(recent.len(), 2);
        // Find each one.
        let find = |title: &str| recent.iter().find(|p| p.title == title).unwrap();
        // Only the one from somewhere else says where it is.
        assert!(find("The Lighthouse").place.ends_with("Novels"));
        // The other doesn't have to.
        assert_eq!(find("Ours").place, "");

        // Its folder goes away, like a drive that is unplugged.
        let away = dir.path().join("Away");
        // Move everything out of the way.
        fs::rename(dir.path().join("Novels"), &away).unwrap();
        // Look at the home page again.
        let recent = library.recent();
        // The one that can be opened comes first,
        assert_eq!(
            // the first one
            (recent[0].title.as_str(), recent[0].missing),
            // is ours, and it is there,
            ("Ours", false)
        );
        // and the missing one still has its name.
        assert_eq!(
            // the second one
            (recent[1].title.as_str(), recent[1].missing),
            // is the other, and it is missing.
            ("The Lighthouse", true)
        );
        // It can't be opened now,
        assert!(
            // ask the library
            library
                // to look at the missing one,
                .check(&recent[1].folder)
                // expect a problem,
                .unwrap_err()
                // and see that it says so.
                .contains("can’t be found")
        );
        // and trying to didn't make anything there.
        assert!(!dir.path().join("Novels").exists());

        // The folder comes back.
        fs::rename(&away, dir.path().join("Novels")).unwrap();
        // So does the project.
        assert!(library.recent().iter().all(|project| !project.missing));
        // Take it off the list.
        library.forget(&recent[1].folder).unwrap();
        // It isn't shown any more,
        assert_eq!(library.recent().len(), 1);
        // but it is still on the disk, as it was.
        assert_eq!(everything_in(&folder), before);
    }

    // The next function is a test.
    #[test]
    // Checks that only projects can be opened, and nothing else is touched.
    fn folders_that_are_not_projects_are_left_alone() {
        // Make an empty library to try things in.
        let (dir, library) = library();
        // Make a project somewhere else.
        let folder = project_elsewhere(&dir);
        // Make a folder that has nothing to do with us.
        let photos = dir.path().join("Holiday photos");
        // Put a file in it.
        write_new(&photos.join("Beach/notes.md"), b"sunny").unwrap();
        // Take a note of everything there is.
        let before = everything_in(dir.path());
        // A quick way to see what is wrong with a folder.
        let wrong = |folder: &Path| library.check(folder).unwrap_err();
        // The photos aren't a project.
        assert!(wrong(&photos).contains("“Holiday photos” has no project in it"));
        // A chapter is only a part of one.
        assert!(wrong(&folder.join("Chapter 1")).contains("Choose “The Lighthouse” instead"));
        // The folder around projects isn't one itself.
        assert!(wrong(folder.parent().unwrap()).contains("has projects inside it"));
        // Some folders aren't there at all.
        assert!(wrong(&dir.path().join("Gone")).contains("can’t be found"));
        // Nothing has changed anywhere.
        assert_eq!(everything_in(dir.path()), before);
    }

    // The next function is a test.
    #[test]
    // Checks that goals are saved.
    fn project_goals_are_kept() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // It starts with no goals.
        assert_eq!(project.goals(), Goals::default());
        // Choose some:
        let goals = Goals {
            // none for the scene,
            scene: None,
            // ten thousand words,
            project: Some(10_000),
            // and a day in August.
            deadline: Some(jiff::civil::date(2027, 8, 7)),
        };
        // Set them.
        project.set_goals(goals);
        // Save them.
        project.save_goals().unwrap();
        // They are there when it is opened again.
        assert_eq!(OpenProject::open(&folder).unwrap().goals(), goals);
        // The home page knows the goal too.
        assert_eq!(library.recent()[0].goal, Some(10_000));
    }

    /// Two chapters: One has A and B, Two has C. A and C have notes.
    fn small_book() -> (tempfile::TempDir, PathBuf, OpenProject) {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose a folder for the book.
        let folder = dir.path().join("Book");
        // These are its files,
        for (path, text) in [
            // a scene of two words,
            ("One/A.md", "a a"),
            // a scene of one word,
            ("One/B.md", "b"),
            // a scene in another chapter,
            ("Two/C.md", "c"),
            // notes for the first scene,
            ("Scene notes/One/A.md", "notes a"),
            // and notes for the last one.
            ("Scene notes/Two/C.md", "notes c"),
        ] {
            // For each one:
            // Write the file.
            write_new(&folder.join(path), text.as_bytes()).unwrap();
        }
        // Open that project.
        let project = OpenProject::open(&folder).unwrap();
        // Hand back all three.
        (dir, folder, project)
    }

    /// Stands in for the Trash.
    fn trash_in(dir: &tempfile::TempDir) -> impl Fn(&Path) -> Result<()> {
        // Choose a folder to be the Trash.
        let trash = dir.path().join("Trash");
        // Make it.
        fs::create_dir_all(&trash).unwrap();
        // To put something in it:
        move |path| {
            // move it there.
            fs::rename(path, trash.join(path.file_name().unwrap())).map_err(|e| e.to_string())
        }
    }

    // The next function is a test.
    #[test]
    // Checks that scenes can be put in another order.
    fn scenes_can_be_reordered_and_moved_between_chapters() {
        // Start with the small book.
        let (_dir, folder, mut project) = small_book();
        // A quick way to read a file.
        let read = |path: &str| fs::read_to_string(folder.join(path));
        // Move the first scene down by one.
        assert_eq!(project.move_scene(0, "One", 2), Ok(1));
        // They have changed places.
        assert_eq!(names(&project), ["One/B.md", "One/A.md", "Two/C.md"]);
        // Move it to the other chapter.
        assert_eq!(project.move_scene(1, "Two", 2), Ok(1));
        // This is how it should be now.
        let order = ["One/B.md", "Two/A.md", "Two/C.md"];
        // The list says so,
        assert_eq!(names(&project), order);
        // and it still does when the project is opened again.
        assert_eq!(names(&OpenProject::open(&folder).unwrap()), order);
        // The word count came with it.
        assert_eq!(project.scenes[1].words, 2);
        // So did the text,
        assert_eq!(read("Two/A.md").unwrap(), "a a");
        // and so did the notes.
        assert_eq!(read("Scene notes/Two/A.md").unwrap(), "notes a");
        // Nothing is left at the old place.
        assert!(read("One/A.md").is_err());

        // A chapter goes when its last scene leaves.
        assert_eq!(project.move_scene(0, "Two", 99), Ok(2));
        // The empty chapter is gone.
        assert!(!folder.join("One").exists());
    }

    // The next function is a test.
    #[test]
    // Checks that tags are found, and stay with their scene.
    fn tags_are_read_and_follow_their_scene() {
        // Start with the small book.
        let (dir, folder, _) = small_book();
        // Find the first scene's notes.
        let notes = folder.join("Scene notes/One/A.md");
        // Put two tags in them.
        fs::write(&notes, "## Tags\n\ndraft, Anna\n\n## The idea\n\nidea\n").unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // A quick way to see which scenes have both tags:
        let tagged = |project: &OpenProject| -> Vec<String> {
            // take the project's
            let tagged = project
                // scenes,
                .scenes
                // Go through them one at a time.
                .iter()
                // keep the ones with both,
                .filter(|s| s.tags == ["draft", "Anna"]);
            // and give their paths.
            tagged.map(|scene| scene.path.clone()).collect()
        };
        // The first scene has them.
        assert_eq!(tagged(&project), ["One/A.md"]);
        // Rename the scene.
        project.rename_scene(0, "New").unwrap();
        // Move it to the other chapter.
        project.move_scene(0, "Two", 3).unwrap();
        // Rename that chapter.
        project.rename_chapter("Two", "Three").unwrap();
        // The tags are still with it,
        assert_eq!(tagged(&project), ["Three/New.md"]);
        // Check that these two are the same:
        assert_eq!(
            // and when the project is opened again,
            tagged(&OpenProject::open(&folder).unwrap()),
            // they are too.
            ["Three/New.md"]
        );
        // Find where it is now.
        let at = project.position("Three/New.md").unwrap();
        // Delete it.
        let mut deleted = project.delete_scene(at, trash_in(&dir)).unwrap();
        // No scene has the tags now.
        assert!(tagged(&project).is_empty());
        // Bring it back.
        project.restore(&mut deleted).unwrap();
        // Check that these two are the same:
        assert_eq!(
            // When the project is opened again,
            tagged(&OpenProject::open(&folder).unwrap()),
            // the tags are back too.
            ["Three/New.md"]
        );
    }

    // The next function is a test.
    #[test]
    // Checks that characters are never taken for scenes.
    fn characters_are_not_scenes() {
        // Start with the small book.
        let (_dir, folder, mut project) = small_book();
        // Remember its scenes and how many words they have.
        let (before, words) = (project.scenes.clone(), project.words());
        // It has no place for characters yet.
        assert_eq!(project.characters_folder(), None);
        // Find one.
        let characters = project.make_characters_folder().unwrap();
        // It has the usual name,
        assert_eq!(characters, folder.join("Characters"));
        // and isn't there until someone is put in it.
        assert!(!characters.exists());
        // Put someone there.
        fs::create_dir_all(characters.join("Pictures")).unwrap();
        // This is her file.
        fs::write(
            // This is where it goes,
            characters.join("Anna.md"),
            // and this is what is in it.
            "# Notes\n\nMany more words here",
        )
        // Fail the test if that went wrong.
        .unwrap();
        // Look at the project again.
        project.rescan();
        // Its scenes are the same,
        assert_eq!(project.scenes, before);
        // and so they are after opening it again.
        let mut project = OpenProject::open(&folder).unwrap();
        // The words are the same too.
        assert_eq!((&project.scenes, project.words()), (&before, words));
        // The place is remembered.
        assert_eq!(project.make_characters_folder().unwrap(), characters);
        // A chapter can't get that name, whatever its capitals.
        let chapter = project.scenes[0].chapter().to_string();
        // Try it.
        let refused = project.rename_chapter(&chapter, "characters").unwrap_err();
        // It says why.
        assert!(refused.contains("keeps your characters"));
        // Someone puts a strange place in the settings:
        for name in ["../Other", "", "Scene notes", ".."] {
            // this one.
            project.settings.characters = Some(name.into());
            // It isn't used.
            assert_eq!(project.characters_folder(), None);
        }
    }

    // The next function is a test.
    #[test]
    // Checks a book with a chapter called “Characters”.
    fn a_chapter_called_characters_stays_a_chapter() {
        // Start with the small book.
        let (_dir, folder, mut project) = small_book();
        // Take its first chapter.
        let chapter = project.scenes[0].chapter().to_string();
        // Give it that name.
        project.rename_chapter(&chapter, "Characters").unwrap();
        // Remember its scenes.
        let before = project.scenes.clone();
        // Find a place for the characters.
        let characters = project.make_characters_folder().unwrap();
        // It is somewhere else.
        assert_eq!(characters, folder.join("Character profiles"));
        // Open the project again.
        let project = OpenProject::open(&folder).unwrap();
        // The chapter still has its scenes.
        assert_eq!(project.scenes, before);
    }

    // The next function is a test.
    #[test]
    // Checks that the panels are as the writer left them.
    fn panels_are_remembered() {
        // Start with the small book.
        let (_dir, folder, mut project) = small_book();
        // A quick way to see both widths:
        let widths = |project: &OpenProject| {
            // the left one, and the right one.
            (project.width(Side::Left), project.width(Side::Right))
        };
        // Both start with their usual width,
        assert_eq!(widths(&project), (240., 280.));
        // and the list of scenes is open.
        assert!(project.sidebar_open());
        // Make the list of scenes wider,
        project.set_width(Side::Left, Some(320.));
        // and close it, which saves both.
        project.set_sidebar_open(false).unwrap();
        // Open the project again.
        let mut project = OpenProject::open(&folder).unwrap();
        // It is still closed,
        assert!(!project.sidebar_open());
        // and its width is remembered for later. The other one is as it was.
        assert_eq!(widths(&project), (320., 280.));
        // Put it back to the usual width.
        project.set_width(Side::Left, None);
        // That works too.
        assert_eq!(project.width(Side::Left), 240.);
        // Someone writes strange widths in the file, one of them a whole number.
        let text = "title = \"Book\"\nsidebar_width = 9000\npanel_width = -1.5\n";
        // Put them there.
        fs::write(folder.join(SETTINGS_FILE), text).unwrap();
        // Open the project again.
        let project = OpenProject::open(&folder).unwrap();
        // The nearest allowed widths are used.
        assert_eq!(widths(&project), (400., 240.));
    }

    // The next function is a test.
    #[test]
    // Checks that every scene knows its notes, without changing any files.
    fn notes_are_read_again_when_asked() {
        // Start with the small book.
        let (_dir, folder, _) = small_book();
        // Find the first scene's notes.
        let notes = folder.join("Scene notes/One/A.md");
        // They will have an idea and two notes.
        let text = "## The idea\n\nidea\n\n## Note\n\nfirst\n\n## Note\n\nsecond\n";
        // Write them.
        fs::write(&notes, text).unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // Both notes are there, and the idea isn't one of them.
        assert_eq!(project.scenes[0].notes, ["first", "second"]);
        // Another app writes other notes, with a tag.
        fs::write(&notes, "## Tags\n\nAnna\n\n## Note\n\nthird\n").unwrap();
        // Another app leaves something in a file that isn't text.
        fs::write(folder.join("Scene notes/Two/C.md"), b"## Note\n\n\xff\xfe").unwrap();
        // Look at every file, to compare later.
        let before = everything_in(&folder);
        // Read the notes again.
        project.reread_notes();
        // The new note is there,
        assert_eq!(project.scenes[0].notes, ["third"]);
        // and so is the tag.
        assert_eq!(project.scenes[0].tags, ["Anna"]);
        // A scene without notes still has none.
        assert!(project.scenes[1].notes.is_empty());
        // Reading changed nothing on the disk.
        assert_eq!(everything_in(&folder), before);
    }

    // The next function is a test.
    #[test]
    // Checks that moving a scene can't destroy another.
    fn moving_never_replaces_a_scene() {
        // Start with the small book.
        let (_dir, folder, mut project) = small_book();
        // Put a file where the scene would go.
        fs::write(folder.join("Two/A.md"), "another a").unwrap();
        // Moving it there isn't allowed.
        assert!(project.move_scene(0, "Two", 3).is_err());
        // The list is as it was.
        assert_eq!(names(&project)[0], "One/A.md");
        // The scene is as it was.
        assert_eq!(fs::read_to_string(folder.join("One/A.md")).unwrap(), "a a");
        // Check that these two are the same:
        assert_eq!(
            // The file in the way
            fs::read_to_string(folder.join("Two/A.md")).unwrap(),
            // is as it was too.
            "another a"
        );
        // The notes haven't moved either.
        assert!(folder.join("Scene notes/One/A.md").exists());
    }

    // The next function is a test.
    #[test]
    // Checks that chapters can be renamed.
    fn chapters_can_be_renamed() {
        // Start with the small book.
        let (_dir, folder, mut project) = small_book();
        // Open the second scene.
        project.remember_scene(1).unwrap();
        // The name of another chapter isn't allowed.
        assert!(project.rename_chapter("One", "two").is_err());
        // Nor is the name of the folder for notes.
        assert!(project.rename_chapter("One", "scene notes").is_err());
        // A new name is fine.
        assert_eq!(project.rename_chapter("One", "Winter"), Ok("Winter".into()));
        // The scenes are in the renamed chapter.
        assert_eq!(names(&project), ["Winter/A.md", "Winter/B.md", "Two/C.md"]);
        // The same scene is still open.
        assert_eq!(project.last_scene(), 1);
        // The notes have moved too.
        assert!(folder.join("Scene notes/Winter/A.md").exists());
        // Check that these two are the same:
        assert_eq!(
            // Changing only the capitals
            project.rename_chapter("Winter", "winter"),
            // works as well.
            Ok("winter".into())
        );
        // Open the project again.
        let again = OpenProject::open(&folder).unwrap();
        // The new name and the order are still there.
        assert_eq!(names(&again), ["winter/A.md", "winter/B.md", "Two/C.md"]);
    }

    // The next function is a test.
    #[test]
    // Checks that deleting is safe.
    fn a_deleted_scene_is_in_the_trash_and_can_come_back() {
        // Start with the small book.
        let (dir, folder, mut project) = small_book();
        // Delete the first scene.
        let mut deleted = project.delete_scene(0, trash_in(&dir)).unwrap();
        // It is gone from the list.
        assert_eq!(names(&project), ["One/B.md", "Two/C.md"]);
        // Its file is gone.
        assert!(!folder.join("One/A.md").exists());
        // So are its notes.
        assert!(!folder.join("Scene notes/One/A.md").exists());
        // A quick way to read a file in the Trash.
        let in_trash = |path: &str| fs::read_to_string(dir.path().join("Trash").join(path));
        // The scene is there,
        assert_eq!(in_trash("A/One/A.md").unwrap(), "a a");
        // and so are its notes.
        assert_eq!(in_trash("A/Scene notes/One/A.md").unwrap(), "notes a");

        // Undo it.
        project.restore(&mut deleted).unwrap();
        // The scene is back in its place.
        assert_eq!(names(&project), ["One/A.md", "One/B.md", "Two/C.md"]);
        // A quick way to read a file.
        let read = |path: &str| fs::read_to_string(folder.join(path)).unwrap();
        // Its text is the same,
        assert_eq!(read("One/A.md"), "a a");
        // and so are its notes.
        assert_eq!(read("Scene notes/One/A.md"), "notes a");
    }

    // The next function is a test.
    #[test]
    // Checks Undo for a whole chapter.
    fn a_deleted_chapter_can_come_back() {
        // Start with the small book.
        let (dir, folder, mut project) = small_book();
        // Delete the first chapter.
        let mut deleted = project.delete_chapter("One", trash_in(&dir)).unwrap();
        // Only the other one is left.
        assert_eq!(names(&project), ["Two/C.md"]);
        // Its folder is gone.
        assert!(!folder.join("One").exists());
        // A new scene has taken the old name by the time Undo is pressed.
        write_new(&folder.join("One/A.md"), b"new a").unwrap();
        // Undo the deleting.
        project.restore(&mut deleted).unwrap();
        // A quick way to read a file.
        let read = |path: &str| fs::read_to_string(folder.join(path)).unwrap();
        // The new scene is as it was.
        assert_eq!(read("One/A.md"), "new a");
        // The old one came back as a copy.
        assert_eq!(read("One/A (Zamysel copy).md"), "a a");
        // The other scene came back as itself.
        assert_eq!(read("One/B.md"), "b");
    }

    // The next function is a test.
    #[test]
    // Checks that a full Trash loses nothing.
    fn nothing_is_removed_unless_the_trash_has_it() {
        // Start with the small book.
        let (dir, folder, mut project) = small_book();
        // Pretend that the Trash has no room.
        let full = |_: &Path| Err("no room".to_string());
        // Deleting fails.
        assert!(project.delete_chapter("One", full).is_err());
        // All three scenes are still in the list.
        assert_eq!(names(&project).len(), 3);
        // The text is still there,
        assert_eq!(fs::read_to_string(folder.join("One/A.md")).unwrap(), "a a");
        // and so are the notes.
        assert!(folder.join("Scene notes/One/A.md").exists());

        // Another app changes the scene while it's on its way to the Trash.
        let trash = trash_in(&dir);
        // A Trash during which the file changes:
        let changed = |path: &Path| {
            // write something new in the scene,
            fs::write(folder.join("One/B.md"), "newer").unwrap();
            // and then put the copy in the Trash.
            trash(path)
        };
        // Deleting fails.
        assert!(project.delete_scene(1, changed).is_err());
        // Check that these two are the same:
        assert_eq!(
            // What the other app wrote
            fs::read_to_string(folder.join("One/B.md")).unwrap(),
            // is still there.
            "newer"
        );
        // The scene is still in the list.
        assert_eq!(names(&project).len(), 3);
    }

    // The next function is a test.
    #[test]
    // Checks that a project always has a scene.
    fn the_last_scene_stays() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // The only scene can't be deleted.
        assert!(project.delete_scene(0, |_| Ok(())).is_err());
        // Nor can the only chapter.
        assert!(project.delete_chapter("Chapter 1", |_| Ok(())).is_err());
        // The file is still there.
        assert!(folder.join("Chapter 1/Scene 1.md").exists());
    }

    // The next function is a test.
    #[test]
    // Checks that a wrong date does no harm.
    fn a_damaged_deadline_does_not_stop_the_project_opening() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Find the settings.
        let settings = folder.join(SETTINGS_FILE);
        // Write a file:
        fs::write(
            // the settings,
            &settings,
            // with a deadline that isn't a date and a goal of 0.
            "title = \"Book\"\ndeadline = \"soon\"\ngoal = 0\n",
        )
        // Fail the test if that went wrong.
        .unwrap();
        // Open that project.
        let project = OpenProject::open(&folder).unwrap();
        // It opens, with no goals.
        assert_eq!(project.goals(), Goals::default());
        // What was written there is kept.
        assert!(fs::read_to_string(settings).unwrap().contains("soon"));
    }

    // The next function is a test.
    #[test]
    // Checks that a project can't be made twice.
    fn a_new_project_never_replaces_an_old_one() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Find its first scene.
        let scene = folder.join("Chapter 1/Scene 1.md");
        // Write something in it.
        fs::write(&scene, "precious").unwrap();
        // Making the same project again isn't allowed.
        assert!(library.create("Book").is_err());
        // The words are still there.
        assert_eq!(fs::read_to_string(scene).unwrap(), "precious");
    }

    // The next function is a test.
    #[test]
    // Checks the names we can't use.
    fn names_that_cannot_be_files_are_refused() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Try each of these:
        for name in ["", "   ", "../up", "a/b", ".hidden", "what?", "end."] {
            // none of them should be allowed.
            assert!(library.create(name).is_err(), "{name:?} was allowed");
        }
        // Other alphabets and signs are fine.
        assert!(library.create("Кухня & the “letter”").is_ok());
    }

    // The next function is a test.
    #[test]
    // Checks that what was written is saved.
    fn writing_is_there_after_reopening() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Open that project.
        let project = OpenProject::open(&folder).unwrap();
        // Find the first scene's file.
        let path = project.full_path(&project.scenes[0]);
        // Open it.
        let (mut file, text) = SceneFile::open(path.clone()).unwrap();
        // It is empty.
        assert_eq!(text, "");
        // Write something and save it.
        file.save("She got twelve. 🕰️ Привет", 1).unwrap();
        // Check that these two are the same:
        assert_eq!(
            // Open it again:
            SceneFile::open(path).unwrap().1,
            // the words are there.
            "She got twelve. 🕰️ Привет"
        );

        // Ask what the home page would show.
        let recent = library.recent();
        // It has four words.
        assert_eq!(recent[0].words, 4);
        // The last line is right.
        assert_eq!(recent[0].last_line, "🕰️ Привет");
        // So is the chapter.
        assert_eq!(recent[0].chapter, "Chapter 1");
    }

    // The next function is a test.
    #[test]
    // Checks that saves can't happen in the wrong order.
    fn a_late_save_cannot_undo_a_newer_one() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose where the scene goes.
        let path = dir.path().join("a.md");
        // Start with an empty file.
        fs::write(&path, "").unwrap();
        // Open the scene.
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        // The second save gets there first.
        file.save("newer words", 2).unwrap();
        // The first one arrives late.
        file.save("older", 1).unwrap();
        // The newer words are still there.
        assert_eq!(fs::read_to_string(path).unwrap(), "newer words");
    }

    // The next function is a test.
    #[test]
    // Checks that another app's words are never lost.
    fn changes_from_another_app_are_kept_beside_ours() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose where the scene goes.
        let path = dir.path().join("a.md");
        // Start with one word.
        fs::write(&path, "start").unwrap();
        // Open the scene.
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        // Another app changes the file.
        fs::write(&path, "from Obsidian").unwrap();

        // Work out where our copy should go.
        let copy = dir.path().join("a (Zamysel copy).md");
        // Save our words.
        file.save("ours", 1).unwrap();
        // We are now writing in the copy.
        assert_eq!(file.path(), copy);
        // The other app's words are still there.
        assert_eq!(fs::read_to_string(&path).unwrap(), "from Obsidian");
        // Ours are in the copy.
        assert_eq!(fs::read_to_string(&copy).unwrap(), "ours");
        // From here on we carry on in the copy.
        file.save("ours, more", 2).unwrap();
        // It is still the same copy.
        assert_eq!(file.path(), copy);
        // The new words are in it.
        assert_eq!(fs::read_to_string(&copy).unwrap(), "ours, more");
    }

    // The next function is a test.
    #[test]
    // Checks that a file can be written again.
    fn a_deleted_file_comes_back_on_save() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose a place inside a chapter.
        let path = dir.path().join("Chapter 1/a.md");
        // Make the chapter.
        fs::create_dir(path.parent().unwrap()).unwrap();
        // Write the file.
        fs::write(&path, "start").unwrap();
        // Open the scene.
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        // Remove the whole chapter.
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
        // Save again.
        file.save("start again", 1).unwrap();
        // The file is back.
        assert_eq!(fs::read_to_string(path).unwrap(), "start again");
    }

    // The next function is a test.
    #[test]
    // Checks what happens when saving fails.
    fn a_failed_save_says_so_and_can_be_tried_again() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose where the scene goes.
        let path = dir.path().join("a.md");
        // Start with one word.
        fs::write(&path, "start").unwrap();
        // Open the scene.
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        // A folder where the temporary file should go makes the write fail.
        let blocker = dir.path().join(".a.md.saving");
        // Put a folder there.
        fs::create_dir(&blocker).unwrap();
        // Saving fails, and says so.
        assert!(file.save("more", 1).is_err());
        // The old words are still there.
        assert_eq!(fs::read_to_string(&path).unwrap(), "start");
        // Take the folder away.
        fs::remove_dir(blocker).unwrap();
        // Try again.
        file.save("more", 2).unwrap();
        // This time it worked.
        assert_eq!(fs::read_to_string(path).unwrap(), "more");
    }

    // The next function is a test.
    #[test]
    // Checks the order, with files we haven't seen before.
    fn scenes_keep_their_order_and_strays_are_shown_last() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // Add a chapter. It comes second.
        assert_eq!(project.add_chapter().unwrap(), 1);
        // Add a scene to the first chapter. It comes after the first.
        assert_eq!(project.add_scene("Chapter 1").unwrap(), 1);
        // Rename the first scene. It shouldn't move.
        project.rename_scene(0, "Zebra").unwrap();
        // Put a new file straight in the project's folder.
        fs::write(folder.join("A stray.md"), "found me").unwrap();

        // Open that project.
        let project = OpenProject::open(&folder).unwrap();
        // This is the order we expect:
        let expected = [
            // the renamed scene,
            "Chapter 1/Zebra.md",
            // the one added to its chapter,
            "Chapter 1/Scene 2.md",
            // the other chapter's scene,
            "Chapter 2/Scene 1.md",
            // and the new file last.
            "A stray.md",
        ];
        // The scenes are in that order.
        assert_eq!(names(&project), expected);
        // Look at the chapters.
        let chapters = project.chapters();
        // The first has two scenes.
        assert_eq!(chapters[0], ("Chapter 1", vec![0, 1]));
        // The new file isn't in any chapter.
        assert_eq!(chapters[2], ("", vec![3]));
    }

    // The next function is a test.
    #[test]
    // Checks that renaming can't destroy a scene.
    fn renaming_never_replaces_another_scene() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // Add a second scene.
        project.add_scene("Chapter 1").unwrap();
        // Write something in the first.
        fs::write(folder.join("Chapter 1/Scene 1.md"), "one").unwrap();
        // The second can't take its name.
        assert!(project.rename_scene(1, "Scene 1").is_err());
        // Check that these two are the same:
        assert_eq!(
            // The first scene
            fs::read_to_string(folder.join("Chapter 1/Scene 1.md")).unwrap(),
            // is as it was.
            "one"
        );
        // A new name is fine.
        project.rename_scene(1, "scene TWO").unwrap();
        // So is changing only the capitals.
        project.rename_scene(1, "Scene Two").unwrap();
        // The scene has the last name.
        assert_eq!(project.scenes[1].name(), "Scene Two");
    }

    // The next function is a test.
    #[test]
    // Checks that notes stay with their scene.
    fn notes_follow_their_scene_and_are_not_scenes() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Open that project.
        let mut project = OpenProject::open(&folder).unwrap();
        // Find where the first scene's notes go.
        let path = project.notes_path(&project.scenes[0]);
        // Open them, even though there aren't any.
        let (mut file, text) = SceneFile::open_or_new(path.clone());
        // They are empty.
        assert_eq!(text, "");
        // Save nothing.
        file.save("", 1).unwrap();
        // No folder is made for that.
        assert!(!folder.join(NOTES_FOLDER).exists(), "nothing to save yet");
        // Save an idea.
        file.save("an idea", 2).unwrap();

        // Old notes already sitting at the new name are kept, not replaced.
        let new = folder.join("Scene notes/Chapter 1/Arrival.md");
        // Put old notes there.
        fs::write(&new, "old notes").unwrap();
        // Rename the scene.
        project.rename_scene(0, "Arrival").unwrap();
        // Its own notes have moved with it.
        assert_eq!(fs::read_to_string(&new).unwrap(), "an idea");
        // Work out where the old notes should be.
        let kept = new.with_file_name("Arrival (Zamysel copy).md");
        // They are there.
        assert_eq!(fs::read_to_string(kept).unwrap(), "old notes");
        // Nothing is left at the old place.
        assert!(!path.exists());

        // Change only the capitals.
        project.rename_scene(0, "ARRIVAL").unwrap();
        // The new name is used.
        assert_eq!(project.scenes[0].name(), "ARRIVAL");
        // Check that these two are the same:
        assert_eq!(
            // When the project is opened again,
            names(&OpenProject::open(&folder).unwrap()),
            // there is still only one scene.
            ["Chapter 1/ARRIVAL.md"]
        );
    }

    // The next function is a test.
    #[test]
    // Checks notes that aren't really text.
    fn unreadable_notes_are_left_alone() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Choose where the scene goes.
        let path = dir.path().join("a.md");
        // Write a file that isn't text.
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        // Open it as notes.
        let (mut file, _) = SceneFile::open_or_new(path.clone());
        // Save our own.
        file.save("mine", 1).unwrap();
        // The file is as it was.
        assert_eq!(fs::read(path).unwrap(), [0xff, 0xfe, 0x00]);
    }

    // The next function is a test.
    #[test]
    // Checks settings that we can't read.
    fn damaged_settings_are_left_alone_and_the_project_still_shows() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Find the settings.
        let settings = folder.join(SETTINGS_FILE);
        // Break them.
        fs::write(&settings, "not [ toml").unwrap();
        // The project can't be opened.
        assert!(OpenProject::open(&folder).is_err());
        // It is still on the home page.
        assert_eq!(library.recent()[0].title, "Book");
        // The file is as it was.
        assert_eq!(fs::read_to_string(settings).unwrap(), "not [ toml");
    }

    // The next function is a test.
    #[test]
    // Checks settings that we don't know.
    fn settings_from_a_newer_version_survive() {
        // Make an empty library to try things in.
        let (_dir, library) = library();
        // Make a project called “Book”.
        let folder = library.create("Book").unwrap();
        // Find the settings.
        let settings = folder.join(SETTINGS_FILE);
        // Read them.
        let mut text = fs::read_to_string(&settings).unwrap();
        // Add something from the future.
        text.push_str("\n[future]\ntheme = \"paper\"\n");
        // Write them back.
        fs::write(&settings, text).unwrap();
        // Open the project, which saves its settings.
        OpenProject::open(&folder).unwrap();
        // The new part is still there.
        assert!(fs::read_to_string(settings).unwrap().contains("paper"));
    }

    // The next function is a test.
    #[test]
    // Checks that light mode is remembered.
    fn remembers_light_mode() {
        // Make a temporary folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // Use a list of projects in a folder that isn't there yet.
        let places = dir.path().join("Settings/projects.toml");
        // Keep the projects somewhere else.
        let library = Library::new(dir.path().join("Zamysel"), places);
        // It starts dark.
        assert!(!library.light());
        // Choose light.
        library.set_light(true).unwrap();
        // It is remembered.
        assert!(library.light());
        // This is the file.
        let file = dir.path().join("Settings/settings.toml");
        // Put something from a newer Zamysel in it.
        fs::write(&file, "theme = \"light\"\nother = 1\n").unwrap();
        // Choose dark.
        library.set_light(false).unwrap();
        // It is dark again,
        assert!(!library.light());
        // and the other setting is still there.
        assert!(fs::read_to_string(&file).unwrap().contains("other = 1"));
    }
}
