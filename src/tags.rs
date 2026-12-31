//! Tags on scenes. A tag is a short word or two. Capital letters don't make a
//! tag different: “Anna” and “anna” are the same one.

pub fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

pub fn has(tags: &[String], tag: &str) -> bool {
    tags.iter().any(|other| same(other, tag))
}

/// Splits what was typed, or a line in a file, into tags. Commas separate them.
pub fn split(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for tag in text.split([',', '\n']) {
        let tag = tag.split_whitespace().collect::<Vec<_>>().join(" ");
        if !tag.is_empty() && !has(&tags, &tag) {
            tags.push(tag);
        }
    }
    tags
}

/// Every tag in use and how many scenes have it, in alphabetical order.
pub fn count<'a>(scenes: impl Iterator<Item = &'a [String]>) -> Vec<(String, usize)> {
    let mut all: Vec<(String, usize)> = Vec::new();
    for tag in scenes.flatten() {
        match all.iter_mut().find(|(other, _)| same(other, tag)) {
            Some((_, count)) => *count += 1,
            None => all.push((tag.clone(), 1)),
        }
    }
    all.sort_by_key(|(tag, _)| tag.to_lowercase());
    all
}

/// Tags to offer for what's been typed so far: those that start with it, then
/// those with it further in. Tags the scene already has are left out.
pub fn suggest(all: &[(String, usize)], typed: &str, scene: &[String]) -> Vec<(String, usize)> {
    let typed = typed.trim().to_lowercase();
    let mut found: Vec<_> = all
        .iter()
        .filter(|(tag, _)| !has(scene, tag) && tag.to_lowercase().contains(&typed))
        .cloned()
        .collect();
    // An exact match is first, as it's the shortest that starts this way.
    found.sort_by_key(|(tag, _)| {
        let tag = tag.to_lowercase();
        (tag != typed, !tag.starts_with(&typed))
    });
    found.truncate(5);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| tag.to_string()).collect()
    }

    #[test]
    fn splitting_tidies_tags() {
        assert_eq!(
            split(" needs  work, Анна,,anna, ANNA \r\n"),
            tags(&["needs work", "Анна", "anna"])
        );
        assert_eq!(split(" , "), tags(&[]));
    }

    #[test]
    fn tags_are_counted_across_scenes() {
        let scenes = [tags(&["draft", "Anna"]), tags(&["anna"]), tags(&[])];
        assert_eq!(
            count(scenes.iter().map(Vec::as_slice)),
            [("Anna".into(), 2), ("draft".into(), 1)]
        );
    }

    #[test]
    fn the_closest_tags_are_offered_first() {
        let all: Vec<_> = ["cliffhanger", "clocks", "needs clue", "clock"]
            .map(|tag| (tag.to_string(), 1))
            .into();
        let names = |typed: &str, scene: &[&str]| -> Vec<String> {
            let found = suggest(&all, typed, &tags(scene));
            found.into_iter().map(|(tag, _)| tag).collect()
        };
        assert_eq!(
            names("CL", &[]),
            ["cliffhanger", "clocks", "clock", "needs clue"]
        );
        assert_eq!(names("clock", &["Clocks"]), ["clock"]);
        assert_eq!(names("clock", &[])[0], "clock");
        assert!(names("zebra", &[]).is_empty());
    }
}
