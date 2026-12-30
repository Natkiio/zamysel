//! Word goals and the deadline: what the writer types, and what we show.

use jiff::civil::Date;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Goals {
    /// Words in the open scene.
    pub scene: Option<u32>,
    /// Words in the whole project.
    pub project: Option<u32>,
    pub deadline: Option<Date>,
}

/// What was typed isn't a number or a date, or isn't finished yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotUnderstood;

pub fn today() -> Date {
    jiff::ZonedDateTime::now().date()
}

/// Reads a goal such as `10,000`. Nothing, or zero, means no goal.
pub fn parse_goal(typed: &str) -> Result<Option<u32>, NotUnderstood> {
    let digits: String = typed
        .chars()
        .filter(|c| !matches!(c, ',' | '.') && !c.is_whitespace())
        .collect();
    if digits.is_empty() {
        return Ok(None);
    }
    let goal: u32 = digits.parse().map_err(|_| NotUnderstood)?;
    Ok((goal > 0).then_some(goal))
}

/// Reads a day such as `07/08/2027`: day, month, year.
pub fn parse_deadline(typed: &str) -> Result<Option<Date>, NotUnderstood> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let parts: Vec<&str> = typed.split(['/', '-', '.']).collect();
    let [day, month, year] = parts[..] else {
        return Err(NotUnderstood);
    };
    if year.len() != 4 {
        return Err(NotUnderstood); // still typing
    }
    let date = Date::new(
        year.parse().map_err(|_| NotUnderstood)?,
        month.parse().map_err(|_| NotUnderstood)?,
        day.parse().map_err(|_| NotUnderstood)?,
    );
    date.map(Some).map_err(|_| NotUnderstood)
}

pub fn deadline_label(date: Date) -> String {
    format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
}

pub fn days_left_label(deadline: Date, today: Date) -> String {
    match (deadline - today).get_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        days if days > 1 => format!("{days} days left"),
        _ => "This day has passed".into(),
    }
}

/// How full the bar is, from 0 to 1.
pub fn progress(words: u32, goal: Option<u32>) -> f32 {
    goal.map_or(0., |goal| (words as f32 / goal as f32).min(1.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn goals_are_read_the_way_people_write_them() {
        assert_eq!(parse_goal("10,000"), Ok(Some(10_000)));
        assert_eq!(parse_goal(" 800 "), Ok(Some(800)));
        assert_eq!(parse_goal(""), Ok(None));
        assert_eq!(parse_goal("0"), Ok(None));
        assert_eq!(parse_goal("lots"), Err(NotUnderstood));
        assert_eq!(parse_goal("99999999999"), Err(NotUnderstood));
    }

    #[test]
    fn deadlines_are_day_month_year() {
        let deadline = date(2027, 8, 7);
        assert_eq!(parse_deadline("07/08/2027"), Ok(Some(deadline)));
        assert_eq!(parse_deadline("7.8.2027"), Ok(Some(deadline)));
        assert_eq!(deadline_label(deadline), "07/08/2027");
        assert_eq!(parse_deadline(""), Ok(None));
        for wrong in ["07/08/20", "31/02/2027", "soon", "1/2/3/2027"] {
            assert_eq!(parse_deadline(wrong), Err(NotUnderstood), "{wrong}");
        }
    }

    #[test]
    fn days_left() {
        let today = date(2026, 12, 30);
        assert_eq!(days_left_label(date(2027, 8, 7), today), "220 days left");
        assert_eq!(days_left_label(date(2026, 12, 31), today), "Tomorrow");
        assert_eq!(days_left_label(today, today), "Today");
        assert_eq!(
            days_left_label(date(2026, 1, 1), today),
            "This day has passed"
        );
    }

    #[test]
    fn the_bar_stops_at_full() {
        assert_eq!(progress(400, Some(800)), 0.5);
        assert_eq!(progress(900, Some(800)), 1.);
        assert_eq!(progress(900, None), 0.);
    }
}
