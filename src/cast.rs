//! The characters of a project. Each one is a Markdown file in a folder of its
//! own, named after them, so `Characters/Anna.md` is Anna.

// Borrow these from Rust itself:
use std::{
    // files and folders,
    fs,
    // reading from memory,
    io::Cursor,
    // and places on the disk.
    path::{Path, PathBuf},
};

// Borrow the tools for pictures.
use image::{
    // The kinds of pictures there are, and one that has been read.
    DynamicImage,
    // This tells which way up a photo is.
    ImageDecoder,
    // This finds out what kind it is.
    ImageReader,
    // This writes the ones we keep.
    codecs::jpeg::JpegEncoder,
};

// Borrow the tools for letters with accents.
use unicode_normalization::{
    // This takes them apart and puts them together,
    UnicodeNormalization,
    // and this knows which part is the accent.
    char::is_combining_mark,
};

// Borrow these from our own files:
use crate::{
    // what a profile looks like,
    profile::{PICTURES, Profile},
    // and the careful ways to change files.
    store::{
        // These are all of them.
        Result,
        // an open file,
        SceneFile,
        // a check for names,
        file_name,
        // whether a file is hidden,
        is_hidden,
        // whether a name is taken,
        is_taken,
        // the name at the end of a path,
        last_part,
        // a sentence about what went wrong,
        problem,
        // and copies for the Trash.
        put_in_trash,
        // This one removes a file, and this one makes one.
        remove_unchanged,
        // It never replaces another.
        write_new,
    },
};

/// What someone is called until the writer names them.
const UNNAMED: &str = "Unnamed";
/// Pictures are made at most this wide and tall, which is plenty for the screen.
const PICTURE_SIZE: u32 = 600;
/// A file bigger than this isn't a picture of someone's face.
const PICTURE_LIMIT: u64 = 100_000_000;

// Let it be copied, printed and compared.
#[derive(Clone, Debug, PartialEq)]
/// What the list of characters shows about someone.
pub struct Character {
    /// The name, which is also the name of the file.
    pub name: String,
    // Who they are in the story.
    pub role: String,
    // What they want, in one line.
    pub wants: String,
    // The name of their picture, if there is one.
    pub picture: Option<String>,
}

// How it is made.
impl Character {
    /// Picks out what the list shows.
    pub fn of(name: &str, profile: &Profile) -> Self {
        // Put together:
        Self {
            // the name,
            name: name.into(),
            // the role,
            role: profile.role.clone(),
            // what they want,
            wants: profile.wants().into(),
            // and the picture.
            picture: profile.picture.clone(),
        }
    }
}

/// Everyone in the project, in order of their names.
#[derive(Default)]
// What we know about them.
pub struct Cast {
    /// Their folder. A project without characters has none.
    folder: Option<PathBuf>,
    // The people themselves.
    people: Vec<Character>,
}

/// Someone who was just deleted, kept so that Undo can bring them back.
// Let it be copied.
#[derive(Clone)]
// What we keep.
pub struct DeletedCharacter {
    /// The name they had.
    pub name: String,
    // The file with the profile.
    text: Vec<u8>,
    // The picture's name, and the picture itself.
    picture: Option<(String, Vec<u8>)>,
}

// What it can do.
impl Cast {
    /// Reads everyone in this folder. Nothing is written.
    pub fn read(folder: Option<PathBuf>) -> Self {
        // Start with nobody.
        let mut cast = Self {
            // Remember where to look.
            folder,
            // This is nobody.
            people: Vec::new(),
        };
        // Look there.
        cast.reread();
        // Hand it back.
        cast
    }

    /// Reads everyone again, in case another app changed something.
    pub fn reread(&mut self) {
        // Forget everyone.
        self.people.clear();
        // Without a folder there is nobody.
        let Some(folder) = &self.folder else {
            // Stop here.
            return;
        };
        // For each thing in the folder, if it can be read:
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Take its place and its name.
            let (path, name) = (entry.path(), last_part(&entry.path()));
            // Only visible files that end in “.md” are people.
            let name = name
                // take off the ending,
                .strip_suffix(".md")
                // and leave out hidden files and folders.
                .filter(|_| !is_hidden(&path) && path.is_file());
            // If this is one:
            if let Some(name) = name {
                // read the file,
                let text = fs::read(&path).unwrap_or_default();
                // take it apart,
                let profile = Profile::parse(&String::from_utf8_lossy(&text));
                // and keep what the list shows.
                self.people.push(Character::of(name, &profile));
            }
        }
        // Put them in order.
        self.sort();
    }

    // Puts everyone in order of their names.
    fn sort(&mut self) {
        // Capitals and accents don't matter, unless that is the only difference.
        self.people
            // Two names that only differ in that stay in a fixed order.
            .sort_by_cached_key(|person| (sorted_as(&person.name), person.name.clone()));
    }

    /// Everyone, in order.
    pub fn people(&self) -> &[Character] {
        // Hand them over.
        &self.people
    }

    /// The people whose name or role has these words. A name that starts with
    /// them comes first, as that is most likely who is meant.
    pub fn search(&self, words: &str) -> Vec<&Character> {
        // Capitals and spaces around the words don't matter.
        let words = plain(words);
        // Give each person a number that says how well they fit:
        let fit = |person: &Character| {
            // take the name and the role in the same way.
            let (name, role) = (plain(&person.name), plain(&person.role));
            // The best is a name that starts with the words,
            match () {
                // like this,
                _ if name.starts_with(&words) => Some(0),
                // then a name with them somewhere,
                _ if name.contains(&words) => Some(1),
                // then a role with them,
                _ if role.contains(&words) => Some(2),
                // and anyone else doesn't fit.
                _ => None,
            }
        };
        // Go through everyone,
        let people = self.people.iter();
        // and keep the ones that fit.
        let mut found: Vec<_> = people.filter_map(|p| fit(p).map(|fit| (fit, p))).collect();
        // Put the best first. Others stay in order.
        found.sort_by_key(|(fit, _)| *fit);
        // Leave the numbers out.
        found.into_iter().map(|(_, person)| person).collect()
    }

    /// Where their files go. It is given once the first one is made.
    pub fn set_folder(&mut self, folder: PathBuf) {
        // Remember it.
        self.folder = Some(folder);
    }

    // The folder, or a sentence for the writer if there is none.
    fn folder(&self) -> Result<&Path> {
        // This can only be missing by a mistake of ours.
        self.folder
            // look at it, if there is one,
            .as_deref()
            // and say so if there is none.
            .ok_or("The characters have no folder yet.".into())
    }

    /// Where someone's file is.
    pub fn path(&self, name: &str) -> Result<PathBuf> {
        // It is in the folder, and named after them.
        Ok(self.folder()?.join(format!("{name}.md")))
    }

    /// Where a picture is.
    pub fn picture_path(&self, picture: &str) -> Option<PathBuf> {
        // It is in a folder of its own.
        self.folder
            // look at it, if there is one,
            .as_ref()
            // and add the picture's name to it.
            .map(|folder| folder.join(PICTURES).join(picture))
    }

    /// Opens someone's file, and reads what is in it.
    pub fn open(&self, name: &str) -> Result<(SceneFile, Profile)> {
        // Read it, or say what went wrong.
        let (file, text) = SceneFile::open_the("character", self.path(name)?)?;
        // Take it apart.
        Ok((file, Profile::parse(&text)))
    }

    /// Makes a file for someone new, and returns their name. With no name yet,
    /// they get one of ours.
    pub fn add(&mut self, name: &str, profile: &Profile) -> Result<(String, SceneFile)> {
        // Look at the name:
        let name = match name.trim() {
            // without one, find one that is free,
            "" => self.free_name(UNNAMED)?,
            // and otherwise check that it can be used.
            name => file_name(name)?.to_string(),
        };
        // Work out where the file goes.
        let path = self.path(&name)?;
        // If someone has that name already:
        if path.exists() {
            // say so.
            return Err(taken(&name));
        }
        // Write the file. This fails if there is one after all.
        write_new(&path, profile.to_text().as_bytes())?;
        // Open it, so that it can be saved later.
        let (file, _) = SceneFile::open_the("character", path)?;
        // Add them to the list.
        self.update(None, &name, profile);
        // Hand back both.
        Ok((name, file))
    }

    // Finds a name nobody has: “Unnamed”, “Unnamed 2” and so on.
    fn free_name(&self, start: &str) -> Result<String> {
        // Try the numbers one by one:
        for n in 1.. {
            // make a name with the number,
            let name = match n {
                // but leave out the first one.
                1 => start.to_string(),
                // This is any other.
                n => format!("{start} {n}"),
            };
            // If there is no such file:
            if !self.path(&name)?.exists() {
                // use it.
                return Ok(name);
            }
        }
        // Numbers never run out.
        unreachable!("there is always a free number")
    }

    /// Changes someone's name, and returns it without spaces around it.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<String> {
        // Check that it can be the name of a file.
        let new = file_name(new)?.to_string();
        // Work out both places.
        let (from, to) = (self.path(old)?, self.path(&new)?);
        // If someone else has that name:
        if new != old && is_taken(&from, &to) {
            // say so.
            return Err(taken(&new));
        }
        // Rename the file, or say what went wrong.
        fs::rename(from, to).map_err(|e| problem("rename the character", e))?;
        // Look for them in the list.
        if let Some(person) = self.people.iter_mut().find(|person| person.name == old) {
            // Change the name there too.
            person.name = new.clone();
        }
        // Put everyone in order again.
        self.sort();
        // Hand back the name.
        Ok(new)
    }

    /// Someone was saved, so the list may have to change. `old` is the name they
    /// had in it, if they were there.
    pub fn update(&mut self, old: Option<&str>, name: &str, profile: &Profile) {
        // Take out what we had about them.
        self.people
            // Keep everyone but them.
            .retain(|person| Some(person.name.as_str()) != old && person.name != name);
        // Put in what we have now,
        self.people.push(Character::of(name, profile));
        // in the right place.
        self.sort();
    }

    /// Moves someone and their picture to the Trash. A copy goes there first, so
    /// at every moment the words are in at least one place.
    pub fn delete(
        // The people, who we may change.
        &mut self,
        // Who it is.
        name: &str,
        // How to put something in the Trash.
        trash: impl Fn(&Path) -> Result<()>,
        // It gives back what Undo needs.
    ) -> Result<DeletedCharacter> {
        // A way to say what went wrong.
        let failed = |e: String| problem(&format!("move “{name}” to the Trash"), e);
        // Find the file.
        let path = self.path(name)?;
        // Read it.
        let text = fs::read(&path).map_err(|e| failed(e.to_string()))?;
        // See which picture it has.
        let picture = Profile::parse(&String::from_utf8_lossy(&text)).picture;
        // Two people can share a picture if a file was copied. It stays then.
        let shared = |picture: &String| {
            // Look at everyone else:
            self.people
                // go through them,
                .iter()
                // and see if one of them has it.
                .any(|other| other.name != name && other.picture.as_ref() == Some(picture))
        };
        // Leave out a picture that someone else needs.
        let picture = picture.filter(|picture| !shared(picture));
        // Read the picture. One that is missing can't be kept.
        let picture = picture.and_then(|picture| {
            // This is where it is.
            let bytes = fs::read(self.picture_path(&picture)?).ok()?;
            // Keep its name with it.
            Some((picture, bytes))
        });
        // Start a list of what goes in the Trash.
        let mut files = vec![(PathBuf::from(format!("{name}.md")), &text[..])];
        // If there is a picture:
        if let Some((picture, bytes)) = &picture {
            // it goes in the same folder as before.
            files.push((Path::new(PICTURES).join(picture), &bytes[..]));
        }
        // Put a copy of all of it there. If that fails, nothing has changed.
        put_in_trash(name, &files, trash).map_err(failed)?;
        // Now the file can go, unless another app just changed it.
        remove_unchanged(&path, &text).map_err(failed)?;
        // If there is a picture:
        if let Some((picture, bytes)) = &picture
            // and we know where it is,
            && let Some(path) = self.picture_path(picture)
        {
            // it can go too. It does no harm if it stays.
            let _ = remove_unchanged(&path, bytes);
        }
        // Take them out of the list.
        self.people.retain(|person| person.name != name);
        // Hand back what Undo needs:
        Ok(DeletedCharacter {
            // the name,
            name: name.into(),
            // the profile,
            text,
            // and the picture.
            picture,
        })
    }

    /// Brings someone back. If their name was taken since, both are kept.
    pub fn restore(&mut self, deleted: &DeletedCharacter) -> Result<()> {
        // Take the profile.
        let mut text = deleted.text.clone();
        // If there was a picture:
        if let Some((name, bytes)) = &deleted.picture {
            // put it back,
            let new = self.write_picture(name, bytes)?;
            // and if it has another name now:
            if new != *name {
                // read the profile,
                let mut profile = Profile::parse(&String::from_utf8_lossy(&text));
                // point it to the new one,
                profile.picture = Some(new);
                // and write that.
                text = profile.to_text().into_bytes();
            }
        }
        // Find a name that is free.
        let name = self.free_name(&deleted.name)?;
        // Write the file.
        write_new(&self.path(&name)?, &text)?;
        // Read everyone again, now that they are back.
        self.reread();
        // Say that it worked.
        Ok(())
    }

    /// Puts a picture in the folder for pictures, and returns its name there.
    pub fn write_picture(&self, name: &str, bytes: &[u8]) -> Result<String> {
        // Split off the ending, like “jpg”.
        let (stem, ending) = name.rsplit_once('.').unwrap_or((name, "jpg"));
        // Try the numbers one by one:
        for n in 1.. {
            // make a name with the number,
            let name = match n {
                // but leave out the first one.
                1 => format!("{stem}.{ending}"),
                // This is any other.
                n => format!("{stem} {n}.{ending}"),
            };
            // Work out where it goes.
            let path = self.folder()?.join(PICTURES).join(&name);
            // See what is there:
            match fs::read(&path) {
                // the very same picture, so there is nothing to do,
                Ok(there) if there == bytes => return Ok(name),
                // or something else, so try the next number.
                Ok(_) => continue,
                // If there is nothing we can read:
                Err(_) if path.exists() => continue,
                // the name is free, so use it.
                Err(_) => write_new(&path, bytes)?,
            }
            // Hand back the name.
            return Ok(name);
        }
        // Numbers never run out.
        unreachable!("there is always a free number")
    }

    /// Puts a picture nobody uses any more in the Trash. It does no harm if that
    /// fails, so nothing is said about it.
    pub fn drop_picture(&self, picture: &str, trash: impl Fn(&Path) -> Result<()>) {
        // See if someone still has it.
        let used = self
            // go to the people,
            .people
            // go through them,
            .iter()
            // and look for this picture.
            .any(|person| person.picture.as_deref() == Some(picture));
        // If nobody does, and we know where it is:
        if let Some(path) = self
            // work out where it is,
            .picture_path(picture)
            // and go on only if it can go.
            .filter(|path| !used && path.is_file())
        {
            // it goes in the Trash.
            let _ = trash(&path);
        }
    }
}

/// Tells whether this is a name we gave to someone without one.
pub fn is_unnamed(name: &str) -> bool {
    // It is our word, sometimes with a number after it.
    name.strip_prefix(UNNAMED).is_some_and(|rest| {
        // With nothing after it, or a space and a number, it is ours.
        rest.is_empty()
            // or, if there is something,
            || rest
                // it is a space
                .strip_prefix(' ')
                // and a number.
                .is_some_and(|n| n.parse::<u32>().is_ok())
    })
}

// Says that a name is taken.
fn taken(name: &str) -> String {
    // In the same words as for scenes.
    format!("You already have a character called “{name}”.")
}

// A text in small letters, without spaces around it.
fn plain(text: &str) -> String {
    // This is how. An accent can be typed in two ways, so make them one.
    text.trim().to_lowercase().nfc().collect()
}

// How a name is put in order: without accents, so that Élodie is beside Emma.
fn sorted_as(name: &str) -> String {
    // Take the accents apart from their letters,
    let letters = name.nfd().filter(|c| !is_combining_mark(*c));
    // and leave them out. Capitals don't matter either.
    letters.collect::<String>().to_lowercase()
}

/// Reads a picture the writer chose, and makes a smaller copy for the project.
/// Their own file isn't touched. Returns the copy and the ending for its name.
/// This is slow for a big photo, so it shouldn't happen while drawing.
pub fn shrink_picture(path: &Path) -> Result<(Vec<u8>, &'static str)> {
    // What to say if it can't be read.
    let wrong = || {
        // This says what would work.
        "Zamysel can't read that picture. Choose a JPEG, PNG, WebP or GIF.".to_string()
    };
    // Look at how big the file is.
    let size = fs::metadata(path)
        // or say what went wrong,
        .map_err(|e| problem("open the picture", e))?
        // and take its size.
        .len();
    // If it is far too big:
    if size > PICTURE_LIMIT {
        // don't even try.
        return Err("That picture is too big.".into());
    }
    // Read the file.
    let bytes = fs::read(path).map_err(|e| problem("open the picture", e))?;
    // Find out what kind it is by looking inside, not at its name.
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format();
    // Get ready to read it.
    let mut decoder = reader
        // or say what would work,
        .map_err(|_| wrong())?
        // get what reads this kind,
        .into_decoder()
        // or say the same.
        .map_err(|_| wrong())?;
    // Phones save photos on their side, with a note on how to turn them.
    let turn = decoder.orientation().map_err(|_| wrong())?;
    // Read the picture itself.
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|_| wrong())?;
    // Turn it the right way up.
    picture.apply_orientation(turn);
    // If it is bigger than we need:
    if picture.width().max(picture.height()) > PICTURE_SIZE {
        // make it smaller, in the same shape.
        picture = picture.thumbnail(PICTURE_SIZE, PICTURE_SIZE);
    }
    // Start with an empty file.
    let mut small = Cursor::new(Vec::new());
    // See if you can look through parts of it:
    let (written, ending) = match picture.color().has_alpha() {
        // then it has to be a PNG,
        true => (picture.write_to(&mut small, image::ImageFormat::Png), "png"),
        // and otherwise a good JPEG is much smaller.
        false => {
            // This makes one of high quality.
            let jpeg = JpegEncoder::new_with_quality(&mut small, 90);
            // Write the picture with it.
            (picture.to_rgb8().write_with_encoder(jpeg), "jpg")
        }
    };
    // Say what went wrong, if anything did.
    written.map_err(|e| problem("copy the picture", e))?;
    // Hand back the copy.
    Ok((small.into_inner(), ending))
}

// Only build this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Use everything from the code above.
    use super::*;

    // Makes a cast in a folder that cleans itself up.
    fn cast() -> (tempfile::TempDir, Cast) {
        // Make the folder.
        let dir = tempfile::tempdir().unwrap();
        // The characters go in a folder that isn't there yet.
        let cast = Cast::read(Some(dir.path().join("Characters")));
        // Hand back both.
        (dir, cast)
    }

    // A profile with only a role.
    fn role(role: &str) -> Profile {
        // Fill that in.
        Profile {
            // This is it.
            role: role.into(),
            // The rest is empty.
            ..Default::default()
        }
    }

    // A quick way to see who there is.
    fn names(cast: &Cast) -> Vec<&str> {
        // Take each name.
        cast.people()
            // go through them,
            .iter()
            // take each name,
            .map(|person| person.name.as_str())
            // and gather them.
            .collect()
    }

    // The next function is a test.
    #[test]
    // Checks adding, finding and renaming people.
    fn people_are_files_with_their_names() {
        // Start with nobody.
        let (dir, mut cast) = cast();
        // Looking didn't make the folder.
        assert!(!dir.path().join("Characters").exists());
        // Add someone, with spaces around the name.
        cast.add(" Pyotr ", &role("The clockmaker")).unwrap();
        // Add two people without a name,
        cast.add("", &Profile::default()).unwrap();
        // who both get one.
        cast.add("  ", &Profile::default()).unwrap();
        // Add one with a small letter.
        cast.add("anna", &role("Main character")).unwrap();
        // They are in order.
        assert_eq!(names(&cast), ["anna", "Pyotr", "Unnamed", "Unnamed 2"]);
        // A name can only be used once,
        assert!(cast.add("Pyotr", &Profile::default()).is_err());
        // and has to work as a file.
        assert!(cast.add("a/b", &Profile::default()).is_err());
        // Someone can't take another's name,
        assert!(cast.rename("anna", "Pyotr").is_err());
        // but can get a capital.
        assert_eq!(cast.rename("anna", " Anna ").unwrap(), "Anna");
        // Search for one letter.
        let found: Vec<_> = cast.search("P").iter().map(|p| p.name.as_str()).collect();
        // Only one name has it.
        assert_eq!(found, ["Pyotr"]);
        // Roles count too.
        assert_eq!(cast.search("main")[0].name, "Anna");
        // Names that start with the words come first.
        let found: Vec<_> = cast.search("n").iter().map(|p| p.name.as_str()).collect();
        // This is everyone with that letter.
        assert_eq!(found, ["Anna", "Unnamed", "Unnamed 2"]);
        // Reading the folder again gives the same people.
        let again = Cast::read(Some(dir.path().join("Characters")));
        // Compare them.
        assert_eq!(again.people(), cast.people());
    }

    // The next function is a test.
    #[test]
    // Checks names with accents, and in other alphabets.
    fn accents_do_not_get_in_the_way() {
        // Start with nobody.
        let (_dir, mut cast) = cast();
        // Add some people in no order.
        for name in ["Zoë", "Élodie", "Пётр", "emma"] {
            // Each one gets a file.
            cast.add(name, &Profile::default()).unwrap();
        }
        // They are in the order you would expect.
        assert_eq!(names(&cast), ["Élodie", "emma", "Zoë", "Пётр"]);
        // An accent typed as a mark of its own is still found.
        assert_eq!(cast.search("e\u{301}lo").len(), 1);
    }

    // The next function is a test.
    #[test]
    // Checks deleting someone, and bringing them back.
    fn deleted_people_come_back_with_their_picture() {
        // Start with nobody.
        let (dir, mut cast) = cast();
        // Put a picture in the folder.
        let picture = cast.write_picture("Anna.jpg", b"her face").unwrap();
        // The same picture isn't written twice,
        assert_eq!(
            // This is the same one,
            cast.write_picture("Anna.jpg", b"her face").unwrap(),
            // so it keeps its name,
            "Anna.jpg"
        );
        // but another one gets another name.
        assert_eq!(
            // This is another one,
            cast.write_picture("Anna.jpg", b"other").unwrap(),
            // so it gets a number.
            "Anna 2.jpg"
        );
        // Add someone with it.
        let anna = Profile {
            // This is the picture.
            picture: Some(picture),
            // The rest has a role.
            ..role("Main character")
        };
        // This is her name.
        cast.add("Anna", &anna).unwrap();
        // If the Trash doesn't work,
        let failed = cast.delete("Anna", |_| Err("no".into()));
        // nothing is deleted.
        assert!(failed.is_err() && names(&cast) == ["Anna"]);
        // Make a pretend Trash.
        let trash = dir.path().join("Trash");
        // Delete her.
        let deleted = cast.delete("Anna", |bundle| {
            // Everything is in it at that moment.
            fs::rename(bundle, &trash).map_err(|e| e.to_string())
        });
        // That worked.
        let deleted = deleted.unwrap();
        // The Trash has her profile,
        assert!(trash.join("Anna.md").exists());
        // and her picture.
        assert_eq!(
            // This is what is there,
            fs::read(trash.join("Pictures/Anna.jpg")).unwrap(),
            // and this is what it should be.
            b"her face"
        );
        // The project doesn't have them any more.
        assert!(names(&cast).is_empty() && !cast.path("Anna").unwrap().exists());
        // Meanwhile, someone else gets her name,
        cast.add("Anna", &role("Another Anna")).unwrap();
        // and that picture's name.
        cast.write_picture("Anna.jpg", b"new face").unwrap();
        // Bring her back.
        cast.restore(&deleted).unwrap();
        // Both are there.
        assert_eq!(names(&cast), ["Anna", "Anna 2"]);
        // The other one is as she was.
        assert_eq!(cast.people()[0].role, "Another Anna");
        // The first one has her own picture, under another name.
        let picture = cast.people()[1].picture.clone().unwrap();
        // Look at it.
        let path = cast.picture_path(&picture).unwrap();
        // It is the right one.
        assert_eq!(fs::read(path).unwrap(), b"her face");
    }

    // The next function is a test.
    #[test]
    // Checks that a picture someone else uses stays.
    fn a_shared_picture_is_kept() {
        // Start with nobody.
        let (_dir, mut cast) = cast();
        // Put a picture in the folder.
        cast.write_picture("Twins.png", b"both").unwrap();
        // Make a profile with it.
        let twin = Profile {
            // This is the picture.
            picture: Some("Twins.png".into()),
            // The rest is empty.
            ..Default::default()
        };
        // Two people have it.
        cast.add("Vera", &twin).unwrap();
        // This is the other one.
        cast.add("Nadia", &twin).unwrap();
        // Delete one of them.
        cast.delete("Vera", |_| Ok(())).unwrap();
        // Try to drop the picture too.
        cast.drop_picture("Twins.png", |path| {
            // This would remove it.
            fs::remove_file(path).map_err(|e| e.to_string())
        });
        // It is still there for the other.
        assert!(cast.picture_path("Twins.png").unwrap().exists());
    }

    // The next function is a test.
    #[test]
    // Checks that big pictures are made smaller, and other files refused.
    fn pictures_are_copied_small() {
        // Make a folder that cleans itself up.
        let dir = tempfile::tempdir().unwrap();
        // A wide picture without see-through parts,
        let wide = DynamicImage::new_rgb8(1500, 500);
        // with a name that says the wrong thing.
        let path = dir.path().join("photo.jpg");
        // Save it as another kind than its name says.
        wide.save_with_format(&path, image::ImageFormat::Png)
            // Fail the test if that went wrong.
            .unwrap();
        // Make a copy.
        let (bytes, ending) = shrink_picture(&path).unwrap();
        // It is a JPEG,
        assert_eq!(ending, "jpg");
        // in the same shape, but smaller.
        let small = image::load_from_memory(&bytes).unwrap();
        // This is its size.
        assert_eq!((small.width(), small.height()), (600, 200));
        // A small one with see-through parts,
        DynamicImage::new_rgba8(40, 40)
            // saved under this name,
            .save(dir.path().join("logo.png"))
            // Fail the test if that went wrong.
            .unwrap();
        // stays a PNG.
        assert_eq!(
            // This is its ending,
            shrink_picture(&dir.path().join("logo.png")).unwrap().1,
            // which is still the same.
            "png"
        );
        // Something that isn't a picture
        fs::write(dir.path().join("story.png"), "Once upon a time").unwrap();
        // is refused,
        assert!(shrink_picture(&dir.path().join("story.png")).is_err());
        // and so is a file that isn't there.
        assert!(shrink_picture(&dir.path().join("nothing.png")).is_err());
    }
}
