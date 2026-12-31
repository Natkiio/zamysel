//! Projects on disk. A project is a plain folder of Markdown files, and a small
//! `zamysel.toml` beside them remembers the order of the scenes.
//!
//! The rule for everything here: never lose the writer's words.

use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    goals::Goals,
    notes::SceneNotes,
    project::{Project, RECENT_LIMIT},
    text::{count_words, last_sentence},
};

const SETTINGS_FILE: &str = "zamysel.toml";
/// Holds one file of notes for each scene, in the same chapter folders.
const NOTES_FOLDER: &str = "Scene notes";

/// Errors are plain sentences, ready to show to the writer.
pub type Result<T> = std::result::Result<T, String>;

/// The folder that holds every project, normally `~/Zamysel`.
#[derive(Clone)]
pub struct Library {
    root: PathBuf,
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `~/Zamysel`, or the folder in `ZAMYSEL_LIBRARY` when trying things out.
    pub fn default_location() -> Self {
        Self::new(match std::env::var_os("ZAMYSEL_LIBRARY") {
            Some(folder) => PathBuf::from(folder),
            None => std::env::home_dir().unwrap_or_default().join("Zamysel"),
        })
    }

    /// Makes a new project with one empty scene, and returns its folder.
    pub fn create(&self, name: &str) -> Result<PathBuf> {
        let name = name.trim();
        let folder = self.root.join(file_name(name)?);
        fs::create_dir_all(&self.root).map_err(|e| problem("make the Zamysel folder", e))?;
        // `create_dir` refuses a folder that already exists, so a new project
        // can never land on top of an old one.
        fs::create_dir(&folder).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => format!("You already have a project called “{name}”."),
            _ => problem("create the project", e),
        })?;
        let mut project = OpenProject {
            settings: Settings {
                title: name.into(),
                last_opened: now(),
                ..Default::default()
            },
            folder,
            scenes: Vec::new(),
            unsaved_goals: false,
        };
        project.add_scene("Chapter 1")?;
        Ok(project.folder)
    }

    /// The projects opened most recently, newest first.
    pub fn recent(&self) -> Vec<Project> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut found: Vec<(u64, PathBuf, Settings)> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir() && !is_hidden(&entry.path()))
            .map(|entry| {
                let folder = entry.path();
                // A damaged settings file must not hide the project.
                let settings = Settings::read(&folder).unwrap_or_else(|_| Settings::named(&folder));
                let opened = match settings.last_opened {
                    0 => modified(&folder),
                    time => time,
                };
                (opened, folder, settings)
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        found.truncate(RECENT_LIMIT);
        found
            .into_iter()
            .enumerate()
            .map(|(i, (opened, folder, settings))| {
                let mut project = Project {
                    title: settings.title.clone(),
                    goal: settings.goal,
                    days_since_opened: (now().saturating_sub(opened) / 86_400) as u32,
                    ..Default::default()
                };
                // Only the main card shows the writing, so only read that one.
                if i == 0 {
                    fill_card(&mut project, &folder, settings);
                }
                project.folder = folder;
                project
            })
            .collect()
    }
}

fn fill_card(project: &mut Project, folder: &Path, settings: Settings) {
    let open = OpenProject::with_settings(folder.into(), settings);
    project.words = open.scenes.iter().map(|scene| scene.words as u32).sum();
    if let Some(scene) = open.scenes.get(open.last_scene()) {
        project.chapter = scene.chapter().into();
        project.scene = scene.name().into();
        let text = fs::read_to_string(folder.join(&scene.path)).unwrap_or_default();
        project.last_line = last_sentence(&text).into();
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    title: String,
    goal: Option<u32>,
    /// Kept as text, such as `2027-08-07`, so a mistake in a file edited by
    /// hand can't stop the project opening.
    deadline: Option<String>,
    /// Seconds since 1970.
    last_opened: u64,
    last_scene: Option<String>,
    /// Every scene, in reading order.
    order: Vec<String>,
    /// The writer closed the panel on the right.
    panel_closed: bool,
    typewriter: bool,
    /// Anything a newer Zamysel wrote is kept as it was.
    #[serde(flatten)]
    other: toml::Table,
}

impl Settings {
    fn named(folder: &Path) -> Self {
        Self {
            title: last_part(folder),
            ..Default::default()
        }
    }

    fn read(folder: &Path) -> Result<Self> {
        let text = match fs::read_to_string(folder.join(SETTINGS_FILE)) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::named(folder)),
            Err(e) => return Err(problem("read the project's settings", e)),
        };
        let mut settings: Self = toml::from_str(&text).map_err(|_| {
            format!(
                "Zamysel can't understand {SETTINGS_FILE} in this project. Your scenes are safe."
            )
        })?;
        if settings.title.is_empty() {
            settings.title = last_part(folder);
        }
        Ok(settings)
    }
}

/// One scene in the list. `path` is inside the project, always with `/`.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub path: String,
    pub words: usize,
    /// Kept in the scene's notes file.
    pub tags: Vec<String>,
}

impl Scene {
    pub fn chapter(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    pub fn name(&self) -> &str {
        let file = self.path.rsplit('/').next().unwrap_or_default();
        file.strip_suffix(".md").unwrap_or(file)
    }
}

pub struct OpenProject {
    folder: PathBuf,
    settings: Settings,
    pub scenes: Vec<Scene>,
    /// The goals have changed since the settings were saved.
    unsaved_goals: bool,
}

impl OpenProject {
    /// Opens a project folder. It always has at least one scene afterwards.
    pub fn open(folder: &Path) -> Result<Self> {
        if !folder.is_dir() {
            return Err("That project's folder isn't there any more.".into());
        }
        let mut project = Self::with_settings(folder.into(), Settings::read(folder)?);
        project.settings.last_opened = now();
        if project.scenes.is_empty() {
            project.add_scene("Chapter 1")?;
        }
        project.remember_scene(project.last_scene())?;
        Ok(project)
    }

    fn with_settings(folder: PathBuf, settings: Settings) -> Self {
        let mut project = Self {
            folder,
            settings,
            scenes: Vec::new(),
            unsaved_goals: false,
        };
        project.rescan();
        project
    }

    pub fn title(&self) -> &str {
        &self.settings.title
    }

    pub fn full_path(&self, scene: &Scene) -> PathBuf {
        self.folder.join(&scene.path)
    }

    /// Where a scene's idea and notes are kept. The file may not exist yet.
    pub fn notes_path(&self, scene: &Scene) -> PathBuf {
        self.folder.join(NOTES_FOLDER).join(&scene.path)
    }

    pub fn panel_open(&self) -> bool {
        !self.settings.panel_closed
    }

    pub fn set_panel_open(&mut self, open: bool) -> Result<()> {
        self.settings.panel_closed = !open;
        self.write_settings()
    }

    pub fn typewriter(&self) -> bool {
        self.settings.typewriter
    }

    pub fn set_typewriter(&mut self, on: bool) -> Result<()> {
        self.settings.typewriter = on;
        self.write_settings()
    }

    /// Words in the whole project.
    pub fn words(&self) -> u32 {
        self.scenes.iter().map(|scene| scene.words as u32).sum()
    }

    /// The project's goals. A scene's own goal is kept with its notes.
    pub fn goals(&self) -> Goals {
        Goals {
            scene: None,
            project: self.settings.goal.filter(|&goal| goal > 0),
            deadline: self.settings.deadline.as_ref().and_then(|d| d.parse().ok()),
        }
    }

    /// Saved by the next `save_goals`.
    pub fn set_goals(&mut self, goals: Goals) {
        let old = self.goals();
        if (old.project, old.deadline) != (goals.project, goals.deadline) {
            self.settings.goal = goals.project;
            self.settings.deadline = goals.deadline.map(|date| date.to_string());
            self.unsaved_goals = true;
        }
    }

    pub fn save_goals(&mut self) -> Result<()> {
        match self.unsaved_goals {
            true => self.write_settings(),
            false => Ok(()),
        }
    }

    /// The scene the writer was last in, or the first one.
    pub fn last_scene(&self) -> usize {
        let last = self.settings.last_scene.as_deref();
        self.position(last.unwrap_or_default()).unwrap_or(0)
    }

    /// The scene last remembered, wherever it is now. `None` if it's gone.
    pub fn remembered(&self) -> Option<usize> {
        self.position(self.settings.last_scene.as_deref()?)
    }

    pub fn remember_scene(&mut self, index: usize) -> Result<()> {
        self.settings.last_scene = self.scenes.get(index).map(|scene| scene.path.clone());
        self.write_settings()
    }

    pub fn position(&self, path: &str) -> Option<usize> {
        self.scenes.iter().position(|scene| scene.path == path)
    }

    /// Chapters in reading order, each with the positions of its scenes.
    pub fn chapters(&self) -> Vec<(&str, Vec<usize>)> {
        let mut chapters: Vec<(&str, Vec<usize>)> = Vec::new();
        for (i, scene) in self.scenes.iter().enumerate() {
            match chapters
                .iter_mut()
                .find(|(name, _)| *name == scene.chapter())
            {
                Some((_, scenes)) => scenes.push(i),
                None => chapters.push((scene.chapter(), vec![i])),
            }
        }
        chapters
    }

    /// Reads the list of scenes again. Files that aren't in the saved order go
    /// last, so nothing is ever hidden.
    pub fn rescan(&mut self) {
        let mut paths = Vec::new();
        find_scenes(&self.folder, "", &mut paths);
        let place: HashMap<&str, usize> = self
            .settings
            .order
            .iter()
            .enumerate()
            .map(|(i, path)| (path.as_str(), i))
            .collect();
        paths.sort_by_key(|path| {
            let i = place.get(path.as_str()).copied().unwrap_or(usize::MAX);
            (i, path.clone())
        });
        self.scenes = paths
            .into_iter()
            .map(|path| {
                let text = fs::read(self.folder.join(&path)).unwrap_or_default();
                let words = count_words(&String::from_utf8_lossy(&text));
                let notes = fs::read(self.folder.join(NOTES_FOLDER).join(&path));
                let notes = notes.unwrap_or_default();
                let tags = SceneNotes::parse(&String::from_utf8_lossy(&notes)).tags;
                Scene { path, words, tags }
            })
            .collect();
    }

    /// Adds an empty scene to the end of a chapter and returns its position.
    pub fn add_scene(&mut self, chapter: &str) -> Result<usize> {
        let folder = self.folder.join(chapter);
        fs::create_dir_all(&folder).map_err(|e| problem("make the chapter", e))?;
        for n in 1.. {
            let name = format!("Scene {n}.md");
            // `create_new` refuses to open a file that already exists.
            match fs::File::create_new(folder.join(&name)) {
                Ok(_) => {
                    let path = match chapter {
                        "" => name,
                        chapter => format!("{chapter}/{name}"),
                    };
                    let at = self
                        .scenes
                        .iter()
                        .rposition(|scene| scene.chapter() == chapter)
                        .map_or(self.scenes.len(), |i| i + 1);
                    self.scenes.insert(
                        at,
                        Scene {
                            path,
                            words: 0,
                            tags: Vec::new(),
                        },
                    );
                    self.write_settings()?;
                    return Ok(at);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(problem("make the scene", e)),
            }
        }
        unreachable!("the loop only ends by returning")
    }

    /// Adds the next free `Chapter N` with one empty scene in it.
    pub fn add_chapter(&mut self) -> Result<usize> {
        let mut n = 1;
        while self.folder.join(format!("Chapter {n}")).exists() {
            n += 1;
        }
        self.add_scene(&format!("Chapter {n}"))
    }

    /// Renames a scene's file. Refuses a name that is already taken.
    pub fn rename_scene(&mut self, index: usize, name: &str) -> Result<()> {
        let scene = &self.scenes[index];
        let name = file_name(name)?;
        if name == scene.name() {
            return Ok(());
        }
        let path = in_chapter(scene.chapter(), &format!("{name}.md"));
        self.relocate(index, path)?;
        self.write_settings()
    }

    /// Moves a scene's file, and its notes, to another path in the project.
    fn relocate(&mut self, index: usize, path: String) -> Result<()> {
        let scene = &self.scenes[index];
        let moved = Scene {
            path,
            ..scene.clone()
        };
        let (from, to) = (self.full_path(scene), self.full_path(&moved));
        if is_taken(&from, &to) {
            return Err(format!(
                "That chapter already has a scene called “{}”.",
                moved.name()
            ));
        }
        make_folder_for(&to)?;

        let (notes_from, notes_to) = (self.notes_path(scene), self.notes_path(&moved));
        let has_notes = notes_from.exists();
        move_notes(&notes_from, &notes_to)?;
        if let Err(e) = fs::rename(&from, &to) {
            if has_notes {
                // Put the notes back beside the scene they belong to.
                let _ = fs::rename(&notes_to, &notes_from);
            }
            return Err(problem("move the scene", e));
        }
        if self.settings.last_scene.as_deref() == Some(&self.scenes[index].path) {
            self.settings.last_scene = Some(moved.path.clone());
        }
        self.scenes[index] = moved;
        Ok(())
    }

    /// Moves a scene into `chapter`, in front of the scene now at `before`, or
    /// last if `before` is past the end. Returns the scene's new position.
    pub fn move_scene(&mut self, index: usize, chapter: &str, before: usize) -> Result<usize> {
        let old_chapter = self.scenes[index].chapter().to_string();
        if old_chapter != chapter {
            let file = format!("{}.md", self.scenes[index].name());
            self.relocate(index, in_chapter(chapter, &file))?;
        }
        let scene = self.scenes.remove(index);
        let to = if before > index { before - 1 } else { before };
        let to = to.min(self.scenes.len());
        self.scenes.insert(to, scene);
        self.remove_if_empty(&old_chapter);
        self.write_settings()?;
        Ok(to)
    }

    /// Renames a chapter's folder, and returns the chapter's new path.
    pub fn rename_chapter(&mut self, chapter: &str, name: &str) -> Result<String> {
        let name = file_name(name)?;
        let new = match chapter.rsplit_once('/') {
            Some((parent, _)) => format!("{parent}/{name}"),
            None => name.to_string(),
        };
        if new == chapter {
            return Ok(new);
        }
        if new.eq_ignore_ascii_case(NOTES_FOLDER) {
            return Err(format!(
                "Zamysel keeps your notes in “{NOTES_FOLDER}”. Try another name."
            ));
        }
        let (from, to) = (self.folder.join(chapter), self.folder.join(&new));
        if is_taken(&from, &to) {
            return Err(format!("You already have a chapter called “{name}”."));
        }
        let notes = self.folder.join(NOTES_FOLDER);
        let (notes_from, notes_to) = (notes.join(chapter), notes.join(&new));
        let has_notes = notes_from.exists();
        move_notes(&notes_from, &notes_to)?;
        if let Err(e) = fs::rename(&from, &to) {
            if has_notes {
                let _ = fs::rename(&notes_to, &notes_from);
            }
            return Err(problem("rename the chapter", e));
        }
        // Chapters inside this one move with it.
        let inside = format!("{chapter}/");
        let paths = self.scenes.iter_mut().map(|scene| &mut scene.path);
        for path in paths.chain(&mut self.settings.last_scene) {
            if let Some(rest) = path.strip_prefix(&inside) {
                *path = format!("{new}/{rest}");
            }
        }
        self.write_settings()?;
        Ok(new)
    }

    /// Puts a scene and its notes in the Trash, using `trash`.
    pub fn delete_scene(
        &mut self,
        index: usize,
        trash: impl Fn(&Path) -> Result<()>,
    ) -> Result<Deleted> {
        let name = self.scenes[index].name().to_string();
        self.delete(name, &[index], trash)
    }

    /// Puts a chapter's scenes and their notes in the Trash, using `trash`.
    pub fn delete_chapter(
        &mut self,
        chapter: &str,
        trash: impl Fn(&Path) -> Result<()>,
    ) -> Result<Deleted> {
        let scenes: Vec<usize> = (0..self.scenes.len())
            .filter(|&i| self.scenes[i].chapter() == chapter)
            .collect();
        let name = last_part(Path::new(chapter));
        self.delete(name, &scenes, trash)
    }

    /// A copy goes in the Trash first. The files are only removed once it's
    /// there, so at every moment the words are in at least one place.
    fn delete(
        &mut self,
        name: String,
        indexes: &[usize],
        trash: impl Fn(&Path) -> Result<()>,
    ) -> Result<Deleted> {
        if indexes.len() == self.scenes.len() {
            return Err("A project needs at least one scene, so this one has to stay.".into());
        }
        let failed = |e: &dyn std::fmt::Display| problem(&format!("move “{name}” to the Trash"), e);
        let mut scenes = Vec::new();
        for &index in indexes {
            let scene = &self.scenes[index];
            let text = fs::read(self.full_path(scene)).map_err(|e| failed(&e))?;
            let notes = match fs::read(self.notes_path(scene)) {
                Ok(notes) => Some(notes),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(failed(&e)),
            };
            scenes.push(DeletedScene {
                index,
                scene: scene.clone(),
                text,
                notes,
            });
        }

        // One folder in the Trash, laid out like the project.
        let temporary = std::env::temp_dir().join(format!(
            "zamysel-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let bundle = temporary.join(&name);
        let copied = (|| {
            for deleted in &scenes {
                write_new(&bundle.join(&deleted.scene.path), &deleted.text)?;
                if let Some(notes) = &deleted.notes {
                    let path = bundle.join(NOTES_FOLDER).join(&deleted.scene.path);
                    write_new(&path, notes)?;
                }
            }
            trash(&bundle)
        })();
        let _ = fs::remove_dir_all(&temporary);
        copied.map_err(|e| failed(&e))?;

        let mut removed = Ok(());
        for deleted in &scenes {
            let scene = &deleted.scene;
            let result =
                remove_unchanged(&self.full_path(scene), &deleted.text).and_then(
                    |()| match &deleted.notes {
                        Some(notes) => remove_unchanged(&self.notes_path(scene), notes),
                        None => Ok(()),
                    },
                );
            removed = removed.and(result);
            self.remove_if_empty(scene.chapter());
        }
        self.scenes
            .retain(|scene| self.folder.join(&scene.path).exists());
        removed.map_err(|e| failed(&e))?;
        self.write_settings()?;
        Ok(Deleted { name, scenes })
    }

    /// Puts deleted scenes back where they were. The copy in the Trash stays.
    /// If it fails part way, `deleted` still holds what isn't back yet.
    pub fn restore(&mut self, deleted: &mut Deleted) -> Result<()> {
        while let Some(next) = deleted.scenes.first() {
            let mut scene = next.scene.clone();
            if self.full_path(&scene).exists() {
                // Something new has that name. Keep both.
                let copy = last_part(&free_copy_path(&self.full_path(&scene)));
                scene.path = in_chapter(scene.chapter(), &copy);
            }
            if let Some(notes) = &next.notes {
                let mut path = self.notes_path(&scene);
                if path.exists() {
                    path = free_copy_path(&path);
                }
                write_new(&path, notes)?;
            }
            write_new(&self.full_path(&scene), &next.text)?;
            let at = next.index.min(self.scenes.len());
            self.scenes.insert(at, scene);
            deleted.scenes.remove(0);
        }
        self.write_settings()
    }

    /// Clears away a chapter's folders once nothing is left in them.
    fn remove_if_empty(&self, chapter: &str) {
        if !chapter.is_empty() {
            // `remove_dir` refuses a folder that still has something in it.
            let _ = fs::remove_dir(self.folder.join(chapter));
            let _ = fs::remove_dir(self.folder.join(NOTES_FOLDER).join(chapter));
        }
    }

    pub fn write_settings(&mut self) -> Result<()> {
        self.settings.order = self.scenes.iter().map(|scene| scene.path.clone()).collect();
        let text = toml::to_string(&self.settings).map_err(|e| problem("save the order", e))?;
        write_safely(&self.folder.join(SETTINGS_FILE), &text)
            .map_err(|e| problem("save the project's settings", e))?;
        self.unsaved_goals = false;
        Ok(())
    }
}

/// Scenes that were just deleted, kept so that Undo can put them back.
pub struct Deleted {
    /// The scene or chapter that was deleted.
    pub name: String,
    scenes: Vec<DeletedScene>,
}

struct DeletedScene {
    index: usize,
    scene: Scene,
    text: Vec<u8>,
    notes: Option<Vec<u8>>,
}

/// The scene being written, and what we last saw in its file.
pub struct SceneFile {
    path: PathBuf,
    on_disk: String,
    revision: u64,
}

impl SceneFile {
    /// Opens a scene and returns its text.
    pub fn open(path: PathBuf) -> Result<(Self, String)> {
        let text = fs::read_to_string(&path).map_err(|e| problem("open the scene", e))?;
        let file = Self {
            path,
            on_disk: text.clone(),
            revision: 0,
        };
        Ok((file, text))
    }

    /// Opens a file that may not exist yet. It's only made when there is
    /// something to save. A file that can't be read is left alone, and ours goes
    /// beside it.
    pub fn open_or_new(path: PathBuf) -> (Self, String) {
        let (path, text) = match fs::read_to_string(&path) {
            Ok(text) => (path, text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (path, String::new()),
            Err(_) => (free_copy_path(&path), String::new()),
        };
        let file = Self {
            path,
            on_disk: text.clone(),
            revision: 0,
        };
        (file, text)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Call after the file has been renamed.
    pub fn moved_to(&mut self, path: PathBuf) {
        self.path = path;
    }

    /// Saves the text. `revision` goes up with every save asked for, so a slow
    /// save that arrives late can't replace newer words with older ones.
    ///
    /// If another app changed the file, that version is left alone and ours
    /// goes into a copy beside it. `path` is then the copy's path.
    pub fn save(&mut self, text: &str, revision: u64) -> Result<()> {
        if revision < self.revision {
            return Ok(());
        }
        if text == self.on_disk {
            self.revision = revision;
            return Ok(());
        }
        let changed_elsewhere = match fs::read(&self.path) {
            Ok(found) => found != self.on_disk.as_bytes() && found != text.as_bytes(),
            // Deleted by another app: writing it again brings the words back.
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(problem("save", e)),
        };
        if changed_elsewhere {
            self.path = free_copy_path(&self.path);
        }
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|e| problem("save", e))?;
        }
        write_safely(&self.path, text).map_err(|e| problem("save", e))?;
        self.on_disk = text.into();
        self.revision = revision;
        Ok(())
    }
}

/// Gives a copied scene a copy of the notes too, unless it already has some.
pub fn copy_notes(from: &Path, to: &Path) -> Result<()> {
    if from.exists() && !to.exists() {
        fs::copy(from, to).map_err(|e| problem("copy the notes", e))?;
    }
    Ok(())
}

fn in_chapter(chapter: &str, file: &str) -> String {
    match chapter {
        "" => file.to_string(),
        chapter => format!("{chapter}/{file}"),
    }
}

fn make_folder_for(path: &Path) -> Result<()> {
    let folder = path.parent().unwrap_or(path);
    fs::create_dir_all(folder).map_err(|e| problem("make the folder", e))
}

/// Moves a notes file or folder, if there is one. Notes left at the new place
/// by something that's gone are kept, out of the way.
fn move_notes(from: &Path, to: &Path) -> Result<()> {
    if is_taken(from, to) {
        fs::rename(to, free_copy_path(to)).map_err(|e| problem("move the old notes", e))?;
    }
    if from.exists() {
        make_folder_for(to)?;
        fs::rename(from, to).map_err(|e| problem("move the notes", e))?;
    }
    Ok(())
}

/// Writes a file that must not exist yet.
fn write_new(path: &Path, contents: &[u8]) -> Result<()> {
    make_folder_for(path)?;
    fs::File::create_new(path)
        .and_then(|mut file| {
            file.write_all(contents)?;
            file.sync_all()
        })
        .map_err(|e| problem("write the file", e))
}

/// Removes a file, unless another app has changed it since it was read.
fn remove_unchanged(path: &Path, contents: &[u8]) -> Result<()> {
    match fs::read(path) {
        Ok(now) if now == contents => fs::remove_file(path).map_err(|e| e.to_string()),
        Ok(_) => Err("another app just changed it".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Whether renaming `from` to `to` would land on another file.
fn is_taken(from: &Path, to: &Path) -> bool {
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    if lower(from) != lower(to) {
        return to.exists();
    }
    // Macs treat `kitchen` and `Kitchen` as one file, so when only the capitals
    // change, look for a file with exactly the new name.
    let entries = to.parent().and_then(|folder| fs::read_dir(folder).ok());
    entries.is_some_and(|mut entries| {
        entries.any(|entry| entry.is_ok_and(|entry| Some(&*entry.file_name()) == to.file_name()))
    })
}

/// Writes to a temporary file, then swaps it in. A crash halfway leaves the old
/// file whole.
fn write_safely(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_file_name(format!(".{}.saving", last_part(path)));
    let mut file = fs::File::create(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

fn free_copy_path(path: &Path) -> PathBuf {
    let name = last_part(path);
    let (name, ending) = match name.strip_suffix(".md") {
        Some(name) => (name, ".md"),
        None => (name.as_str(), ""),
    };
    // A copy of a copy is `copy 2`, not `copy) (copy`.
    let name = name.split(" (Zamysel copy").next().unwrap_or(name);
    (1..)
        .map(|n| match n {
            1 => path.with_file_name(format!("{name} (Zamysel copy){ending}")),
            n => path.with_file_name(format!("{name} (Zamysel copy {n}){ending}")),
        })
        .find(|path| !path.exists())
        .expect("there is always a free number")
}

fn find_scenes(folder: &Path, inside: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let (path, name) = (entry.path(), last_part(&entry.path()));
        if is_hidden(&path) || (inside.is_empty() && name == NOTES_FOLDER) {
            continue;
        }
        let name = match inside {
            "" => name,
            inside => format!("{inside}/{name}"),
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => find_scenes(&path, &name, found),
            Ok(kind) if kind.is_file() && name.ends_with(".md") => found.push(name),
            _ => {}
        }
    }
}

/// Checks that a title can be used as a file name on a Mac and on Windows.
fn file_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give it a name first.".into());
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err("A name can't start or end with a full stop.".into());
    }
    if let Some(c) = name
        .chars()
        .find(|c| c.is_control() || r#"/\:*?"<>|"#.contains(*c))
    {
        return Err(format!("A name can't have {c} in it."));
    }
    if name.len() > 200 {
        return Err("That name is too long.".into());
    }
    Ok(name)
}

fn is_hidden(path: &Path) -> bool {
    last_part(path).starts_with('.')
}

fn last_part(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn problem(action: &str, error: impl std::fmt::Display) -> String {
    format!("Zamysel couldn't {action}: {error}")
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn now() -> u64 {
    seconds(SystemTime::now())
}

fn modified(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|data| data.modified())
        .map_or(0, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("Zamysel"));
        (dir, library)
    }

    fn names(project: &OpenProject) -> Vec<&str> {
        project.scenes.iter().map(|s| s.path.as_str()).collect()
    }

    #[test]
    fn a_new_project_is_a_folder_with_one_empty_scene() {
        let (_dir, library) = library();
        let folder = library.create("  The Clockmaker ").unwrap();
        assert!(folder.ends_with("Zamysel/The Clockmaker"));
        let project = OpenProject::open(&folder).unwrap();
        assert_eq!(project.title(), "The Clockmaker");
        assert_eq!(names(&project), ["Chapter 1/Scene 1.md"]);
    }

    #[test]
    fn project_goals_are_kept() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let mut project = OpenProject::open(&folder).unwrap();
        assert_eq!(project.goals(), Goals::default());
        let goals = Goals {
            scene: None,
            project: Some(10_000),
            deadline: Some(jiff::civil::date(2027, 8, 7)),
        };
        project.set_goals(goals);
        project.save_goals().unwrap();
        assert_eq!(OpenProject::open(&folder).unwrap().goals(), goals);
        assert_eq!(library.recent()[0].goal, Some(10_000));
    }

    /// Two chapters: One has A and B, Two has C. A and C have notes.
    fn small_book() -> (tempfile::TempDir, PathBuf, OpenProject) {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Book");
        for (path, text) in [
            ("One/A.md", "a a"),
            ("One/B.md", "b"),
            ("Two/C.md", "c"),
            ("Scene notes/One/A.md", "notes a"),
            ("Scene notes/Two/C.md", "notes c"),
        ] {
            write_new(&folder.join(path), text.as_bytes()).unwrap();
        }
        let project = OpenProject::open(&folder).unwrap();
        (dir, folder, project)
    }

    /// Stands in for the Trash.
    fn trash_in(dir: &tempfile::TempDir) -> impl Fn(&Path) -> Result<()> {
        let trash = dir.path().join("Trash");
        fs::create_dir_all(&trash).unwrap();
        move |path| {
            fs::rename(path, trash.join(path.file_name().unwrap())).map_err(|e| e.to_string())
        }
    }

    #[test]
    fn scenes_can_be_reordered_and_moved_between_chapters() {
        let (_dir, folder, mut project) = small_book();
        let read = |path: &str| fs::read_to_string(folder.join(path));
        assert_eq!(project.move_scene(0, "One", 2), Ok(1));
        assert_eq!(names(&project), ["One/B.md", "One/A.md", "Two/C.md"]);
        assert_eq!(project.move_scene(1, "Two", 2), Ok(1));
        let order = ["One/B.md", "Two/A.md", "Two/C.md"];
        assert_eq!(names(&project), order);
        assert_eq!(names(&OpenProject::open(&folder).unwrap()), order);
        assert_eq!(project.scenes[1].words, 2);
        assert_eq!(read("Two/A.md").unwrap(), "a a");
        assert_eq!(read("Scene notes/Two/A.md").unwrap(), "notes a");
        assert!(read("One/A.md").is_err());

        // A chapter goes when its last scene leaves.
        assert_eq!(project.move_scene(0, "Two", 99), Ok(2));
        assert!(!folder.join("One").exists());
    }

    #[test]
    fn tags_are_read_and_follow_their_scene() {
        let (dir, folder, _) = small_book();
        let notes = folder.join("Scene notes/One/A.md");
        fs::write(&notes, "## Tags\n\ndraft, Anna\n\n## The idea\n\nidea\n").unwrap();
        let mut project = OpenProject::open(&folder).unwrap();
        let tagged = |project: &OpenProject| -> Vec<String> {
            let tagged = project
                .scenes
                .iter()
                .filter(|s| s.tags == ["draft", "Anna"]);
            tagged.map(|scene| scene.path.clone()).collect()
        };
        assert_eq!(tagged(&project), ["One/A.md"]);
        project.rename_scene(0, "New").unwrap();
        project.move_scene(0, "Two", 3).unwrap();
        project.rename_chapter("Two", "Three").unwrap();
        assert_eq!(tagged(&project), ["Three/New.md"]);
        assert_eq!(
            tagged(&OpenProject::open(&folder).unwrap()),
            ["Three/New.md"]
        );
        let at = project.position("Three/New.md").unwrap();
        let mut deleted = project.delete_scene(at, trash_in(&dir)).unwrap();
        assert!(tagged(&project).is_empty());
        project.restore(&mut deleted).unwrap();
        assert_eq!(
            tagged(&OpenProject::open(&folder).unwrap()),
            ["Three/New.md"]
        );
    }

    #[test]
    fn moving_never_replaces_a_scene() {
        let (_dir, folder, mut project) = small_book();
        fs::write(folder.join("Two/A.md"), "another a").unwrap();
        assert!(project.move_scene(0, "Two", 3).is_err());
        assert_eq!(names(&project)[0], "One/A.md");
        assert_eq!(fs::read_to_string(folder.join("One/A.md")).unwrap(), "a a");
        assert_eq!(
            fs::read_to_string(folder.join("Two/A.md")).unwrap(),
            "another a"
        );
        assert!(folder.join("Scene notes/One/A.md").exists());
    }

    #[test]
    fn chapters_can_be_renamed() {
        let (_dir, folder, mut project) = small_book();
        project.remember_scene(1).unwrap();
        assert!(project.rename_chapter("One", "two").is_err());
        assert!(project.rename_chapter("One", "scene notes").is_err());
        assert_eq!(project.rename_chapter("One", "Winter"), Ok("Winter".into()));
        assert_eq!(names(&project), ["Winter/A.md", "Winter/B.md", "Two/C.md"]);
        assert_eq!(project.last_scene(), 1);
        assert!(folder.join("Scene notes/Winter/A.md").exists());
        assert_eq!(
            project.rename_chapter("Winter", "winter"),
            Ok("winter".into())
        );
        let again = OpenProject::open(&folder).unwrap();
        assert_eq!(names(&again), ["winter/A.md", "winter/B.md", "Two/C.md"]);
    }

    #[test]
    fn a_deleted_scene_is_in_the_trash_and_can_come_back() {
        let (dir, folder, mut project) = small_book();
        let mut deleted = project.delete_scene(0, trash_in(&dir)).unwrap();
        assert_eq!(names(&project), ["One/B.md", "Two/C.md"]);
        assert!(!folder.join("One/A.md").exists());
        assert!(!folder.join("Scene notes/One/A.md").exists());
        let in_trash = |path: &str| fs::read_to_string(dir.path().join("Trash").join(path));
        assert_eq!(in_trash("A/One/A.md").unwrap(), "a a");
        assert_eq!(in_trash("A/Scene notes/One/A.md").unwrap(), "notes a");

        project.restore(&mut deleted).unwrap();
        assert_eq!(names(&project), ["One/A.md", "One/B.md", "Two/C.md"]);
        let read = |path: &str| fs::read_to_string(folder.join(path)).unwrap();
        assert_eq!(read("One/A.md"), "a a");
        assert_eq!(read("Scene notes/One/A.md"), "notes a");
    }

    #[test]
    fn a_deleted_chapter_can_come_back() {
        let (dir, folder, mut project) = small_book();
        let mut deleted = project.delete_chapter("One", trash_in(&dir)).unwrap();
        assert_eq!(names(&project), ["Two/C.md"]);
        assert!(!folder.join("One").exists());
        // A new scene has taken the old name by the time Undo is pressed.
        write_new(&folder.join("One/A.md"), b"new a").unwrap();
        project.restore(&mut deleted).unwrap();
        let read = |path: &str| fs::read_to_string(folder.join(path)).unwrap();
        assert_eq!(read("One/A.md"), "new a");
        assert_eq!(read("One/A (Zamysel copy).md"), "a a");
        assert_eq!(read("One/B.md"), "b");
    }

    #[test]
    fn nothing_is_removed_unless_the_trash_has_it() {
        let (dir, folder, mut project) = small_book();
        let full = |_: &Path| Err("no room".to_string());
        assert!(project.delete_chapter("One", full).is_err());
        assert_eq!(names(&project).len(), 3);
        assert_eq!(fs::read_to_string(folder.join("One/A.md")).unwrap(), "a a");
        assert!(folder.join("Scene notes/One/A.md").exists());

        // Another app changes the scene while it's on its way to the Trash.
        let trash = trash_in(&dir);
        let changed = |path: &Path| {
            fs::write(folder.join("One/B.md"), "newer").unwrap();
            trash(path)
        };
        assert!(project.delete_scene(1, changed).is_err());
        assert_eq!(
            fs::read_to_string(folder.join("One/B.md")).unwrap(),
            "newer"
        );
        assert_eq!(names(&project).len(), 3);
    }

    #[test]
    fn the_last_scene_stays() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let mut project = OpenProject::open(&folder).unwrap();
        assert!(project.delete_scene(0, |_| Ok(())).is_err());
        assert!(project.delete_chapter("Chapter 1", |_| Ok(())).is_err());
        assert!(folder.join("Chapter 1/Scene 1.md").exists());
    }

    #[test]
    fn a_damaged_deadline_does_not_stop_the_project_opening() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let settings = folder.join(SETTINGS_FILE);
        fs::write(
            &settings,
            "title = \"Book\"\ndeadline = \"soon\"\ngoal = 0\n",
        )
        .unwrap();
        let project = OpenProject::open(&folder).unwrap();
        assert_eq!(project.goals(), Goals::default());
        assert!(fs::read_to_string(settings).unwrap().contains("soon"));
    }

    #[test]
    fn a_new_project_never_replaces_an_old_one() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let scene = folder.join("Chapter 1/Scene 1.md");
        fs::write(&scene, "precious").unwrap();
        assert!(library.create("Book").is_err());
        assert_eq!(fs::read_to_string(scene).unwrap(), "precious");
    }

    #[test]
    fn names_that_cannot_be_files_are_refused() {
        let (_dir, library) = library();
        for name in ["", "   ", "../up", "a/b", ".hidden", "what?", "end."] {
            assert!(library.create(name).is_err(), "{name:?} was allowed");
        }
        assert!(library.create("Кухня & the “letter”").is_ok());
    }

    #[test]
    fn writing_is_there_after_reopening() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let project = OpenProject::open(&folder).unwrap();
        let path = project.full_path(&project.scenes[0]);
        let (mut file, text) = SceneFile::open(path.clone()).unwrap();
        assert_eq!(text, "");
        file.save("She got twelve. 🕰️ Привет", 1).unwrap();
        assert_eq!(
            SceneFile::open(path).unwrap().1,
            "She got twelve. 🕰️ Привет"
        );

        let recent = library.recent();
        assert_eq!(recent[0].words, 4);
        assert_eq!(recent[0].last_line, "🕰️ Привет");
        assert_eq!(recent[0].chapter, "Chapter 1");
    }

    #[test]
    fn a_late_save_cannot_undo_a_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "").unwrap();
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        file.save("newer words", 2).unwrap();
        file.save("older", 1).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "newer words");
    }

    #[test]
    fn changes_from_another_app_are_kept_beside_ours() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "start").unwrap();
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        fs::write(&path, "from Obsidian").unwrap();

        let copy = dir.path().join("a (Zamysel copy).md");
        file.save("ours", 1).unwrap();
        assert_eq!(file.path(), copy);
        assert_eq!(fs::read_to_string(&path).unwrap(), "from Obsidian");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "ours");
        // From here on we carry on in the copy.
        file.save("ours, more", 2).unwrap();
        assert_eq!(file.path(), copy);
        assert_eq!(fs::read_to_string(&copy).unwrap(), "ours, more");
    }

    #[test]
    fn a_deleted_file_comes_back_on_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Chapter 1/a.md");
        fs::create_dir(path.parent().unwrap()).unwrap();
        fs::write(&path, "start").unwrap();
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
        file.save("start again", 1).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "start again");
    }

    #[test]
    fn a_failed_save_says_so_and_can_be_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "start").unwrap();
        let (mut file, _) = SceneFile::open(path.clone()).unwrap();
        // A folder where the temporary file should go makes the write fail.
        let blocker = dir.path().join(".a.md.saving");
        fs::create_dir(&blocker).unwrap();
        assert!(file.save("more", 1).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "start");
        fs::remove_dir(blocker).unwrap();
        file.save("more", 2).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "more");
    }

    #[test]
    fn scenes_keep_their_order_and_strays_are_shown_last() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let mut project = OpenProject::open(&folder).unwrap();
        assert_eq!(project.add_chapter().unwrap(), 1);
        assert_eq!(project.add_scene("Chapter 1").unwrap(), 1);
        project.rename_scene(0, "Zebra").unwrap();
        fs::write(folder.join("A stray.md"), "found me").unwrap();

        let project = OpenProject::open(&folder).unwrap();
        let expected = [
            "Chapter 1/Zebra.md",
            "Chapter 1/Scene 2.md",
            "Chapter 2/Scene 1.md",
            "A stray.md",
        ];
        assert_eq!(names(&project), expected);
        let chapters = project.chapters();
        assert_eq!(chapters[0], ("Chapter 1", vec![0, 1]));
        assert_eq!(chapters[2], ("", vec![3]));
    }

    #[test]
    fn renaming_never_replaces_another_scene() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let mut project = OpenProject::open(&folder).unwrap();
        project.add_scene("Chapter 1").unwrap();
        fs::write(folder.join("Chapter 1/Scene 1.md"), "one").unwrap();
        assert!(project.rename_scene(1, "Scene 1").is_err());
        assert_eq!(
            fs::read_to_string(folder.join("Chapter 1/Scene 1.md")).unwrap(),
            "one"
        );
        project.rename_scene(1, "scene TWO").unwrap();
        project.rename_scene(1, "Scene Two").unwrap();
        assert_eq!(project.scenes[1].name(), "Scene Two");
    }

    #[test]
    fn notes_follow_their_scene_and_are_not_scenes() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let mut project = OpenProject::open(&folder).unwrap();
        let path = project.notes_path(&project.scenes[0]);
        let (mut file, text) = SceneFile::open_or_new(path.clone());
        assert_eq!(text, "");
        file.save("", 1).unwrap();
        assert!(!folder.join(NOTES_FOLDER).exists(), "nothing to save yet");
        file.save("an idea", 2).unwrap();

        // Old notes already sitting at the new name are kept, not replaced.
        let new = folder.join("Scene notes/Chapter 1/Arrival.md");
        fs::write(&new, "old notes").unwrap();
        project.rename_scene(0, "Arrival").unwrap();
        assert_eq!(fs::read_to_string(&new).unwrap(), "an idea");
        let kept = new.with_file_name("Arrival (Zamysel copy).md");
        assert_eq!(fs::read_to_string(kept).unwrap(), "old notes");
        assert!(!path.exists());

        project.rename_scene(0, "ARRIVAL").unwrap();
        assert_eq!(project.scenes[0].name(), "ARRIVAL");
        assert_eq!(
            names(&OpenProject::open(&folder).unwrap()),
            ["Chapter 1/ARRIVAL.md"]
        );
    }

    #[test]
    fn unreadable_notes_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let (mut file, _) = SceneFile::open_or_new(path.clone());
        file.save("mine", 1).unwrap();
        assert_eq!(fs::read(path).unwrap(), [0xff, 0xfe, 0x00]);
    }

    #[test]
    fn damaged_settings_are_left_alone_and_the_project_still_shows() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let settings = folder.join(SETTINGS_FILE);
        fs::write(&settings, "not [ toml").unwrap();
        assert!(OpenProject::open(&folder).is_err());
        assert_eq!(library.recent()[0].title, "Book");
        assert_eq!(fs::read_to_string(settings).unwrap(), "not [ toml");
    }

    #[test]
    fn settings_from_a_newer_version_survive() {
        let (_dir, library) = library();
        let folder = library.create("Book").unwrap();
        let settings = folder.join(SETTINGS_FILE);
        let mut text = fs::read_to_string(&settings).unwrap();
        text.push_str("\n[future]\ntheme = \"paper\"\n");
        fs::write(&settings, text).unwrap();
        OpenProject::open(&folder).unwrap();
        assert!(fs::read_to_string(settings).unwrap().contains("paper"));
    }
}
