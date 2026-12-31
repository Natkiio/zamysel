//! Word goals and the deadline: what the writer types, and what we show.

// Borrow a type for dates.
use jiff::civil::Date;

// Let goals be copied, compared, printed and started empty.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
// The goals for a whole project.
pub struct Goals {
    /// Words in the open scene.
    pub scene: Option<u32>,
    /// Words in the whole project.
    pub project: Option<u32>,
    // The day it should be finished, if one is set.
    pub deadline: Option<Date>,
}

/// What was typed isn't a number or a date, or isn't finished yet.
#[derive(Clone, Copy, Debug, PartialEq)]
// What we answer when we can't tell what was typed.
pub struct NotUnderstood;

// Finds today's date.
pub fn today() -> Date {
    // Ask the computer's clock, and keep only the date.
    jiff::ZonedDateTime::now().date()
}

/// Reads a goal such as `10,000`. Nothing, or zero, means no goal.
pub fn parse_goal(typed: &str) -> Result<Option<u32>, NotUnderstood> {
    // Keep only the digits of what was typed:
    let digits: String = typed
        // Look at each letter in turn,
        .chars()
        // and leave out commas, dots and spaces.
        .filter(|c| !matches!(c, ',' | '.') && !c.is_whitespace())
        // Gather the results into a list.
        .collect();
    // If nothing is left,
    if digits.is_empty() {
        // there is no goal, and that is fine.
        return Ok(None);
    }
    // Turn the digits into a number, or say we didn't understand.
    let goal: u32 = digits.parse().map_err(|_| NotUnderstood)?;
    // Give it back, but treat 0 as no goal.
    Ok((goal > 0).then_some(goal))
}

/// Reads a day such as `07/08/2027`: day, month, year.
pub fn parse_deadline(typed: &str) -> Result<Option<Date>, NotUnderstood> {
    // Drop spaces from both ends.
    let typed = typed.trim();
    // If nothing was typed,
    if typed.is_empty() {
        // there is no deadline, and that is fine.
        return Ok(None);
    }
    // Cut it into pieces at each slash, dash or dot.
    let parts: Vec<&str> = typed.split(['/', '-', '.']).collect();
    // There have to be three: a day, a month and a year.
    let [day, month, year] = parts[..] else {
        // If there aren't, say we didn't understand.
        return Err(NotUnderstood);
    };
    // The year has to have all four digits.
    if year.len() != 4 {
        // If it doesn't, say we didn't understand yet.
        return Err(NotUnderstood); // still typing
    }
    // Try to make a date from:
    let date = Date::new(
        // the year,
        year.parse().map_err(|_| NotUnderstood)?,
        // the month,
        month.parse().map_err(|_| NotUnderstood)?,
        // and the day.
        day.parse().map_err(|_| NotUnderstood)?,
    );
    // Give it back, or say there is no such day.
    date.map(Some).map_err(|_| NotUnderstood)
}

// Writes a date the way we show it, like 07/08/2027.
pub fn deadline_label(date: Date) -> String {
    // Two digits, two digits, then the year.
    format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
}

// Says how long is left until the deadline.
pub fn days_left_label(deadline: Date, today: Date) -> String {
    // Count the days between the two dates.
    match (deadline - today).get_days() {
        // None left means it is today.
        0 => "Today".into(),
        // One left means it is tomorrow.
        1 => "Tomorrow".into(),
        // More than that is written as a number.
        days if days > 1 => format!("{days} days left"),
        // Anything below 0 is in the past.
        _ => "This day has passed".into(),
    }
}

/// How full the bar is, from 0 to 1.
pub fn progress(words: u32, goal: Option<u32>) -> f32 {
    // With no goal the bar is empty. Otherwise fill it by words out of goal, up to full.
    goal.map_or(0., |goal| (words as f32 / goal as f32).min(1.))
}

// Only include this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Let the tests use everything in this file.
    use super::*;
    // Borrow a short way of writing dates.
    use jiff::civil::date;

    // The next function is a test.
    #[test]
    // Checks that goals can be typed in different ways.
    fn goals_are_read_the_way_people_write_them() {
        // A comma in the number is fine.
        assert_eq!(parse_goal("10,000"), Ok(Some(10_000)));
        // So are spaces around it.
        assert_eq!(parse_goal(" 800 "), Ok(Some(800)));
        // Nothing typed means no goal.
        assert_eq!(parse_goal(""), Ok(None));
        // So does 0.
        assert_eq!(parse_goal("0"), Ok(None));
        // Words aren't a goal.
        assert_eq!(parse_goal("lots"), Err(NotUnderstood));
        // A number too big to be true isn't either.
        assert_eq!(parse_goal("99999999999"), Err(NotUnderstood));
    }

    // The next function is a test.
    #[test]
    // Checks that the day comes before the month.
    fn deadlines_are_day_month_year() {
        // The 7th of August 2027.
        let deadline = date(2027, 8, 7);
        // It can be typed with slashes,
        assert_eq!(parse_deadline("07/08/2027"), Ok(Some(deadline)));
        // or with dots and no zeros.
        assert_eq!(parse_deadline("7.8.2027"), Ok(Some(deadline)));
        // It is always shown the same way.
        assert_eq!(deadline_label(deadline), "07/08/2027");
        // Nothing typed means no deadline.
        assert_eq!(parse_deadline(""), Ok(None));
        // Go through some that are wrong:
        for wrong in ["07/08/20", "31/02/2027", "soon", "1/2/3/2027"] {
            // none of them should be understood.
            assert_eq!(parse_deadline(wrong), Err(NotUnderstood), "{wrong}");
        }
    }

    // The next function is a test.
    #[test]
    // Checks the words for how long is left.
    fn days_left() {
        // Pretend today is the 30th of December 2026.
        let today = date(2026, 12, 30);
        // Far away, it counts the days.
        assert_eq!(days_left_label(date(2027, 8, 7), today), "220 days left");
        // The next day is “Tomorrow”.
        assert_eq!(days_left_label(date(2026, 12, 31), today), "Tomorrow");
        // The same day is “Today”.
        assert_eq!(days_left_label(today, today), "Today");
        // Check that these two are the same:
        assert_eq!(
            // For a day in the past,
            days_left_label(date(2026, 1, 1), today),
            // it says so.
            "This day has passed"
        );
    }

    // The next function is a test.
    #[test]
    // Checks that the goal bar never goes past full.
    fn the_bar_stops_at_full() {
        // Half the words fill half the bar.
        assert_eq!(progress(400, Some(800)), 0.5);
        // Too many words still only fill it.
        assert_eq!(progress(900, Some(800)), 1.);
        // With no goal it stays empty.
        assert_eq!(progress(900, None), 0.);
    }
}
