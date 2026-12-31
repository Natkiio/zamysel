//! Tags on scenes. A tag is a short word or two. Capital letters don't make a
//! tag different: “Anna” and “anna” are the same one.

// Checks whether two tags are the same.
pub fn same(a: &str, b: &str) -> bool {
    // Turn both into small letters, then see if they match.
    a.to_lowercase() == b.to_lowercase()
}

// Checks whether a tag is in a list.
pub fn has(tags: &[String], tag: &str) -> bool {
    // See if any tag in the list is the same as this one.
    tags.iter().any(|other| same(other, tag))
}

/// Splits what was typed, or a line in a file, into tags. Commas separate them.
pub fn split(text: &str) -> Vec<String> {
    // Start with no tags.
    let mut tags = Vec::new();
    // Cut the text at each comma and each new line.
    for tag in text.split([',', '\n']) {
        // Tidy the spaces: none at the ends, and one between words.
        let tag = tag.split_whitespace().collect::<Vec<_>>().join(" ");
        // If something is left, and we don't have it yet,
        if !tag.is_empty() && !has(&tags, &tag) {
            // keep it.
            tags.push(tag);
        }
    }
    // Hand back the tags.
    tags
}

/// Every tag in use and how many scenes have it, in alphabetical order.
pub fn count<'a>(scenes: impl Iterator<Item = &'a [String]>) -> Vec<(String, usize)> {
    // Start with an empty list.
    let mut all: Vec<(String, usize)> = Vec::new();
    // Go through every tag of every scene:
    for tag in scenes.flatten() {
        // See if we have met it before:
        match all.iter_mut().find(|(other, _)| same(other, tag)) {
            // if we have, count one more scene,
            Some((_, count)) => *count += 1,
            // and if not, add it with one scene.
            None => all.push((tag.clone(), 1)),
        }
    }
    // Put them in alphabetical order, ignoring capitals.
    all.sort_by_key(|(tag, _)| tag.to_lowercase());
    // Hand back the list.
    all
}

/// Tags to offer for what's been typed so far: those that start with it, then
/// those with it further in. Tags the scene already has are left out.
pub fn suggest(all: &[(String, usize)], typed: &str, scene: &[String]) -> Vec<(String, usize)> {
    // Tidy what was typed, and ignore capitals.
    let typed = typed.trim().to_lowercase();
    // Look through all the tags,
    let mut found: Vec<_> = all
        // Go through them one at a time.
        .iter()
        // and keep the ones that contain it and aren't on the scene yet.
        .filter(|(tag, _)| !has(scene, tag) && tag.to_lowercase().contains(&typed))
        // Make our own copy of each.
        .cloned()
        // Gather the results into a list.
        .collect();
    // An exact match is first, as it's the shortest that starts this way.
    found.sort_by_key(|(tag, _)| {
        // Ignore capitals here too.
        let tag = tag.to_lowercase();
        // The same word comes first, then tags that start with it.
        (tag != typed, !tag.starts_with(&typed))
    });
    // Five are enough.
    found.truncate(5);
    // Hand back the suggestions.
    found
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;

    // A quick way to write a list of tags for a test.
    fn tags(tags: &[&str]) -> Vec<String> {
        // Turn each word into a tag.
        tags.iter().map(|tag| tag.to_string()).collect()
    }

    // The next function is a test.
    #[test]
    // Checks that typed tags are tidied.
    fn splitting_tidies_tags() {
        // Check that these two are the same:
        assert_eq!(
            // With extra spaces, commas and repeats,
            split(" needs  work, Анна,,anna, ANNA \r\n"),
            // only three clean tags are left.
            tags(&["needs work", "Анна", "anna"])
        );
        // A comma by itself is no tag.
        assert_eq!(split(" , "), tags(&[]));
    }

    // The next function is a test.
    #[test]
    // Checks how many scenes have each tag.
    fn tags_are_counted_across_scenes() {
        // Three scenes, one of them with no tags.
        let scenes = [tags(&["draft", "Anna"]), tags(&["anna"]), tags(&[])];
        // Check that these two are the same:
        assert_eq!(
            // Count them:
            count(scenes.iter().map(Vec::as_slice)),
            // Anna is in two, and draft in one.
            [("Anna".into(), 2), ("draft".into(), 1)]
        );
    }

    // The next function is a test.
    #[test]
    // Checks the order of the suggestions.
    fn the_closest_tags_are_offered_first() {
        // Take four tags,
        let all: Vec<_> = ["cliffhanger", "clocks", "needs clue", "clock"]
            // each on one scene,
            .map(|tag| (tag.to_string(), 1))
            // as a list.
            .into();
        // A quick way to get only the names:
        let names = |typed: &str, scene: &[&str]| -> Vec<String> {
            // find the suggestions,
            let found = suggest(&all, typed, &tags(scene));
            // and drop the numbers.
            found.into_iter().map(|(tag, _)| tag).collect()
        };
        // Check that these two are the same:
        assert_eq!(
            // For “CL”,
            names("CL", &[]),
            // the one with it further in comes last.
            ["cliffhanger", "clocks", "clock", "needs clue"]
        );
        // A tag the scene already has isn't offered.
        assert_eq!(names("clock", &["Clocks"]), ["clock"]);
        // The exact same word comes first.
        assert_eq!(names("clock", &[])[0], "clock");
        // Nothing is offered when nothing fits.
        assert!(names("zebra", &[]).is_empty());
    }
}
