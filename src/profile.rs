//! What is known about a character, and how it looks in a file:
//!
//! ```text
//! ![](<Pictures/Anna.jpg>)
//!
//! Role: Main character
//! Age: 34
//!
//! # Appearance
//!
//! Tall, always in the same grey coat.
//!
//! # Secrets
//!
//! She still has the letter.
//! ```

/// The parts every profile starts with. The writer can add others.
pub const PARTS: [&str; 5] = [
    // How they look,
    "Appearance",
    // what they are like,
    "Personality",
    // what they want,
    "Motivation",
    // what happened before the story,
    "Backstory",
    // and anything else.
    "Notes",
];

/// The folder for pictures, inside the one for characters.
pub const PICTURES: &str = "Pictures";
// What stands before the role.
const ROLE: &str = "Role:";
// What stands before the age.
const AGE: &str = "Age:";
// What a part gets if the writer gave it no name.
const NAMELESS: &str = "More notes";

// Let it be copied, printed and compared.
#[derive(Clone, Debug, PartialEq)]
/// One part of a profile, such as “Backstory”.
pub struct Part {
    // What it is called.
    pub name: String,
    // What the writer wrote in it.
    pub text: String,
}

// Let it be copied, printed and compared.
#[derive(Clone, Debug, PartialEq)]
/// Everything about a character but the name, which is the name of the file.
pub struct Profile {
    // Who they are in the story.
    pub role: String,
    // How old they are, in the writer's own words.
    pub age: String,
    /// The name of a file in the folder for pictures.
    pub picture: Option<String>,
    /// The usual parts first, even when they are empty, and then the writer's own.
    pub parts: Vec<Part>,
}

// What an empty profile looks like.
impl Default for Profile {
    // Makes one.
    fn default() -> Self {
        // Reading nothing gives the usual parts, all empty.
        Self::parse("")
    }
}

// What a profile can do.
impl Profile {
    /// Reads a file. Anything we don't know goes in the notes, so nothing in a
    /// file edited by hand is dropped.
    pub fn parse(text: &str) -> Self {
        // Start with nothing above the first part:
        let (mut role, mut age, mut picture) = (None, None, None);
        // Start with the usual parts:
        let mut parts: Vec<(String, Vec<String>)> = PARTS
            // take each name,
            .iter()
            // with no lines under it yet,
            .map(|name| (name.to_string(), Vec::new()))
            // and gather them into a list.
            .collect();
        // Lines above the first part that we don't know belong to the notes.
        let notes = PARTS.len() - 1;
        // This is the part we are in, if we are in one.
        let mut here = None;
        // Go through the file line by line:
        for line in text.lines() {
            // A line with one # starts a part.
            if let Some(name) = line.strip_prefix("# ") {
                // Take its name without spaces around it.
                let name = name.trim();
                // See if we have that part already.
                let known = parts.iter().position(|(other, _)| same(other, name));
                // If not, it goes at the end:
                let index = known.unwrap_or_else(|| {
                    // add it, with no lines yet,
                    parts.push((name.to_string(), Vec::new()));
                    // and say where it is.
                    parts.len() - 1
                });
                // If the file has this part twice, leave a gap between them.
                parts[index].1.push(String::new());
                // The next lines go in this part.
                here = Some(index);
                // Go on with the next line.
                continue;
            }
            // Above the first part, look for the things we know:
            if here.is_none() {
                // a role,
                let found_role = role.is_none().then(|| line.strip_prefix(ROLE)).flatten();
                // an age,
                let found_age = age.is_none().then(|| line.strip_prefix(AGE)).flatten();
                // or a picture.
                let found_picture = picture.is_none().then(|| picture_in(line)).flatten();
                // If it is a role:
                if let Some(found) = found_role {
                    // keep it,
                    role = Some(found.trim().to_string());
                    // and go on with the next line.
                    continue;
                }
                // If it is an age:
                if let Some(found) = found_age {
                    // keep it,
                    age = Some(found.trim().to_string());
                    // and go on with the next line.
                    continue;
                }
                // If it is a picture:
                if let Some(found) = found_picture {
                    // keep its name,
                    picture = Some(found.to_string());
                    // and go on with the next line.
                    continue;
                }
            }
            // Anything else is the writer's own text.
            parts[here.unwrap_or(notes)].1.push(unmark(line));
        }
        // Put it all together:
        Self {
            // the role, or nothing,
            role: role.unwrap_or_default(),
            // the age, or nothing,
            age: age.unwrap_or_default(),
            // the picture, if there is one,
            picture,
            // and the parts:
            parts: parts
                // go through them,
                .into_iter()
                // and make each one:
                .map(|(name, lines)| Part {
                    // with its name,
                    name,
                    // and its lines, without empty ones at the ends.
                    text: tidy(&lines.join("\n")).to_string(),
                })
                // Gather them into a list.
                .collect(),
        }
    }

    /// The text for the file. Empty parts are left out, but a part the writer
    /// added stays, as its name is their own words.
    pub fn to_text(&self) -> String {
        // Start with no pieces.
        let mut pieces = Vec::new();
        // If there is a picture:
        if let Some(picture) = &self.picture {
            // point to it, in a way that other Markdown apps can show too.
            pieces.push(format!("![](<{PICTURES}/{picture}>)"));
        }
        // Write the role and the age,
        let facts = [(ROLE, one_line(&self.role)), (AGE, one_line(&self.age))];
        // but only the ones that have something in them.
        let facts = facts.iter().filter(|(_, value)| !value.is_empty());
        // Each one gets a line.
        let facts: Vec<_> = facts
            // put the name before its value,
            .map(|(name, value)| format!("{name} {value}"))
            // and gather them.
            .collect();
        // If there are any:
        if !facts.is_empty() {
            // put them under each other.
            pieces.push(facts.join("\n"));
        }
        // For each part:
        for part in &self.parts {
            // Take its name and its text.
            let (name, text) = (one_line(&part.name), tidy(&part.text));
            // See if it is one of the usual parts.
            let usual = PARTS.iter().any(|other| same(other, &name));
            // With no text, only the name of the writer's own part is worth keeping.
            if text.is_empty() && (usual || name.is_empty()) {
                // Leave this one out.
                continue;
            }
            // Text without a name still needs a heading:
            let name = match name.is_empty() {
                // this one,
                true => NAMELESS,
                // or its own.
                false => &name,
            };
            // Write the heading.
            pieces.push(format!("# {name}"));
            // Mark lines that would look like a heading of ours.
            let lines: Vec<_> = text.lines().map(mark).collect();
            // If there is any text:
            if !lines.is_empty() {
                // write it under the heading.
                pieces.push(lines.join("\n"));
            }
        }
        // With nothing at all, the file stays empty.
        if pieces.is_empty() {
            // This is that.
            return String::new();
        }
        // Leave an empty line between the pieces, and end the last line.
        pieces.join("\n\n") + "\n"
    }

    /// What they want, in one line, for the list of characters.
    pub fn wants(&self) -> &str {
        // Find that part.
        let part = self.parts.iter().find(|part| part.name == PARTS[2]);
        // Take its first line, or nothing.
        part.and_then(|part| part.text.lines().next()).unwrap_or("")
    }
}

// Tells whether two names are the same, apart from capitals.
fn same(a: &str, b: &str) -> bool {
    // Compare them in small letters.
    a.to_lowercase() == b.to_lowercase()
}

// Finds the name of the picture in a line that shows one of ours.
fn picture_in(line: &str) -> Option<&str> {
    // It looks like this,
    let inside = line.trim().strip_prefix("![](<")?.strip_suffix(">)")?;
    // and is in our folder.
    let name = inside.strip_prefix(PICTURES)?.strip_prefix('/')?;
    // It has to be a plain name, so that it can't lead to another folder.
    let plain = !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\']);
    // Hand it back if it is.
    plain.then_some(name)
}

// Puts a text on one line.
fn one_line(text: &str) -> String {
    // Split it at every space or new line, and put single spaces between.
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Takes empty lines off both ends, but leaves the first line's own spaces.
fn tidy(text: &str) -> &str {
    // Nothing matters after the last letter.
    let text = text.trim_end();
    // Find where the first letter is.
    let first = text.len() - text.trim_start().len();
    // Its line starts after the last new line before it.
    let start = text[..first].rfind('\n').map_or(0, |i| i + 1);
    // Begin there.
    &text[start..]
}

/// Tells whether a line, without the slashes in front, looks like our heading.
fn looks_like_heading(line: &str) -> bool {
    // Our headings have one # and a space.
    line.trim_start_matches('\\').starts_with("# ")
}

// Marks a line of the writer's that looks like the start of a part.
fn mark(line: &str) -> String {
    // See if it does:
    match looks_like_heading(line) {
        // a slash in front says that it isn't, as usual in Markdown,
        true => format!("\\{line}"),
        // and any other line stays as it is.
        false => line.to_string(),
    }
}

// Takes that mark away again.
fn unmark(line: &str) -> String {
    // See if there is one:
    match line.strip_prefix('\\') {
        // if so, take one slash off,
        Some(rest) if looks_like_heading(rest) => rest.to_string(),
        // and otherwise leave the line as it is.
        _ => line.to_string(),
    }
}

// Only build this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Use everything from the code above.
    use super::*;

    // Finds the text of a part.
    fn part<'a>(profile: &'a Profile, name: &str) -> &'a str {
        // Look for its name, and take its text.
        &profile
            // look at the parts,
            .parts
            // go through them,
            .iter()
            // find the one with this name,
            .find(|part| part.name == name)
            // which has to be there,
            .unwrap()
            // and take its text.
            .text
    }

    // The next function is a test.
    #[test]
    // Checks that a full profile reads well, and comes back the same.
    fn a_profile_survives_the_file() {
        // Start with an empty one, with the usual parts.
        let mut anna = Profile::default();
        // It has nothing to write.
        assert_eq!(anna.to_text(), "");
        // Fill in the role,
        anna.role = "Main character".into();
        // the age,
        anna.age = "34, or so she says".into();
        // a picture,
        anna.picture = Some("Anna Lee.jpg".into());
        // one of the usual parts,
        anna.parts[2].text = "To be forgiven.\n\nWithout *asking*.".into();
        // and a part of her own,
        anna.parts.push(Part {
            // with a name,
            name: "Secrets".into(),
            // and no text yet.
            text: String::new(),
        });
        // This is how it looks in the file:
        let text = "![](<Pictures/Anna Lee.jpg>)\n\nRole: Main character\nAge: 34, or so she says\n\n# Motivation\n\nTo be forgiven.\n\nWithout *asking*.\n\n# Secrets\n";
        // Check that.
        assert_eq!(anna.to_text(), text);
        // Reading it gives the same profile.
        assert_eq!(Profile::parse(text), anna);
        // The list shows the first line of what she wants.
        assert_eq!(anna.wants(), "To be forgiven.");
    }

    // The next function is a test.
    #[test]
    // Checks that no text can be mistaken for something else.
    fn any_text_comes_back_the_same() {
        // These could all be confusing:
        for text in [
            // a heading of the writer's,
            "# Appearance\n\nshe wrote",
            // one with a slash in front already,
            "\\# not a heading",
            // and with two,
            "\\\\# x\n#tag\n## smaller",
            // things that look like facts,
            "Role: mother\nAge: 3\n![](<Pictures/x.png>)",
            // spaces in front, and other letters,
            "    four spaces\n\n\nПётр, 🕰\n\\",
        ] {
            // Put it in every part,
            for index in 0..=PARTS.len() {
                // of a new profile
                let mut profile = Profile::default();
                // with one part of its own.
                profile.parts.push(Part {
                    // This is its name,
                    name: "Own".into(),
                    // and it has some text.
                    text: "x".into(),
                });
                // This is where it goes.
                profile.parts[index].text = text.into();
                // It comes back the same.
                assert_eq!(Profile::parse(&profile.to_text()), profile);
            }
        }
    }

    // The next function is a test.
    #[test]
    // Checks that a file from another app keeps all of its words.
    fn nothing_in_another_apps_file_is_dropped() {
        // This one is a bit of a mess.
        let text = "A tall woman.\r\nRole: Nurse\r\nRole: Spy\r\n# notes\r\nFirst.\r\n# Looks\r\nGrey coat.\r\n# Notes\r\nSecond.\r\n![](<Pictures/../../x.png>)";
        // Read it.
        let profile = Profile::parse(text);
        // The first role counts,
        assert_eq!(profile.role, "Nurse");
        // and a picture outside our folder doesn't.
        assert_eq!(profile.picture, None);
        // Everything else is in the notes,
        assert_eq!(
            // including both parts with that name.
            part(&profile, "Notes"),
            // This is all of it.
            "A tall woman.\nRole: Spy\n\nFirst.\n\nSecond.\n![](<Pictures/../../x.png>)"
        );
        // A part we don't know is kept as it is.
        assert_eq!(part(&profile, "Looks"), "Grey coat.");
    }

    // The next function is a test.
    #[test]
    // Checks a part that was given no name.
    fn text_without_a_name_is_kept() {
        // Start with an empty profile.
        let mut profile = Profile::default();
        // Add a part with no name and no text.
        profile.parts.push(Part {
            // This is no name,
            name: " ".into(),
            // and this is no text.
            text: String::new(),
        });
        // There is nothing to write.
        assert_eq!(profile.to_text(), "");
        // Give it some text.
        profile.parts[5].text = "She sings.".into();
        // Now it gets a name of ours.
        assert_eq!(profile.to_text(), "# More notes\n\nShe sings.\n");
    }
}
