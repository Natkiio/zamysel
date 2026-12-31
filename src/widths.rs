//! How wide the panels beside the writing are.

// Let it be copied, compared, and printed when a test fails.
#[derive(Clone, Copy, Debug, PartialEq)]
/// One of the two panels.
pub enum Side {
    /// The list of scenes.
    Left,
    /// The panel about the open scene.
    Right,
}

/// The writing always gets at least this much.
pub const WRITING: f32 = 420.;

// What we know about each side.
impl Side {
    /// How wide it is until the writer changes it.
    pub fn usual(self) -> f32 {
        // Look at which one it is:
        match self {
            // the list of scenes,
            Side::Left => 240.,
            // or the panel about the open scene.
            Side::Right => 280.,
        }
    }

    /// The narrowest it can be.
    pub fn least(self) -> f32 {
        // Both can be 40 points narrower than usual.
        self.usual() - 40.
    }

    /// The widest it can be.
    pub fn most(self) -> f32 {
        // Both can be 160 points wider than usual.
        self.usual() + 160.
    }

    /// The nearest width that is allowed, in whole points.
    pub fn allowed(self, width: f32) -> f32 {
        // A settings file edited by hand can say anything, even “nan”.
        match width.is_nan() {
            // That is no width at all, so use the usual one.
            true => self.usual(),
            // Otherwise, keep it between the two ends.
            false => width.round().clamp(self.least(), self.most()),
        }
    }
}

/// Makes the open panels fit beside the writing. A closed one is `None`.
/// The right one gives way first, and then the left one.
pub fn fit(space: f32, left: Option<f32>, right: Option<f32>) -> (Option<f32>, Option<f32>) {
    // See how much room the panels can have together.
    let room = space - WRITING;
    // The right one gets what the left one leaves, but never less than its least.
    let right = right.map(|width| {
        // Take away what the left one wants,
        let left_over = room - left.unwrap_or(0.);
        // and keep to the limits.
        width.min(left_over).max(Side::Right.least())
    });
    // The left one gets what is left then.
    let left = left.map(|width| {
        // Take away what the right one has,
        let left_over = room - right.unwrap_or(0.);
        // and keep to the limits.
        width.min(left_over).max(Side::Left.least())
    });
    // Hand back both.
    (left, right)
}

/// The width a panel gets when its edge is dragged. It stops where the other
/// panel, if it is open, can't give way any more.
pub fn dragged(side: Side, wanted: f32, space: f32, other: Option<f32>) -> f32 {
    // See how little the other one can do with:
    let other = match side {
        // the right one gives way to the left one,
        Side::Left => other.map(|_| Side::Right.least()),
        // but not the other way around.
        Side::Right => other,
    };
    // This is the most that fits.
    let room = space - WRITING - other.unwrap_or(0.);
    // Keep to that, and to the panel's own limits.
    side.allowed(wanted.min(room))
}

// Only build this part when testing.
#[cfg(test)]
// The tests for this file.
mod tests {
    // Use everything from the code above.
    use super::*;

    // The next function is a test.
    #[test]
    // Checks that strange widths are put right.
    fn widths_stay_between_the_limits() {
        // A width in between stays as it is.
        assert_eq!(Side::Left.allowed(300.), 300.);
        // Too narrow becomes the least,
        assert_eq!(Side::Left.allowed(-5.), 200.);
        // and too wide becomes the most.
        assert_eq!(Side::Right.allowed(f32::INFINITY), 440.);
        // No number at all becomes the usual width.
        assert_eq!(Side::Right.allowed(f32::NAN), 280.);
    }

    // The next function is a test.
    #[test]
    // Checks that the panels make room for the writing.
    fn panels_give_way_to_the_writing() {
        // With enough room, both are as wide as they were made.
        assert_eq!(fit(1400., Some(400.), Some(440.)), (Some(400.), Some(440.)));
        // With less, the right one gets narrower,
        assert_eq!(fit(1176., Some(400.), Some(440.)), (Some(400.), Some(356.)));
        // and in the smallest window the left one does too.
        assert_eq!(fit(896., Some(400.), Some(440.)), (Some(236.), Some(240.)));
        // A closed panel takes no room.
        assert_eq!(fit(896., None, Some(440.)), (None, Some(440.)));
        // The other way around it is the same.
        assert_eq!(fit(896., Some(400.), None), (Some(400.), None));
        // In every window that is allowed, with any widths,
        for space in 896..1600 {
            // from narrow to wide,
            for wide in 0..=16 {
                // work out what the panels get.
                let (left, right) = fit(space as f32, Some(200. + wide as f32 * 10.), Some(400.));
                // The writing has enough.
                assert!(space as f32 - left.unwrap() - right.unwrap() >= WRITING);
            }
        }
    }

    // The next function is a test.
    #[test]
    // Checks that a dragged edge stays under the mouse.
    fn a_dragged_edge_is_where_it_was_put() {
        // In every window that is allowed,
        for space in (896..1600).map(|space| space as f32) {
            // and for every place the mouse can go:
            for wanted in (100..600).step_by(10).map(|wanted| wanted as f32) {
                // Drag the left one, with the right one open.
                let left = dragged(Side::Left, wanted, space, Some(440.));
                // It is drawn as wide as that.
                assert_eq!(fit(space, Some(left), Some(440.)).0, Some(left));
                // Drag the right one, next to a left one of the usual width.
                let shown = fit(space, Some(240.), Some(280.)).0;
                // This is how wide it gets.
                let right = dragged(Side::Right, wanted, space, shown);
                // It is drawn as wide as that too.
                assert_eq!(fit(space, Some(240.), Some(right)).1, Some(right));
            }
        }
    }
}
