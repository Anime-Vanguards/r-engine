//! What the crate `kinds` has of `path2d`, which itself is in `gui`



pub type Point = [f32; 2];

/// What a path resolves against: its parent's rectangle on the screen (in GUI pixels, the top bar's inset included)
/// and how the parent is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The rectangle's top left corner, before `transform`
    pub origin: Point,
    pub size: Point,
    /// Where a point of the unturned rectangle shows: `[a, b, c, d, x, y]` maps `(px, py)` to
    /// `(a px + c py + x, b px + d py + y)` (a rotated parent, and its rotated ancestors). None: where it is.
    pub transform: Option<[f32; 6]>,
}

impl Frame {
    /// The rectangle at `position` of `size`; a negative size (a GuiObject's AbsoluteSize can be) is the same
    /// rectangle from its least corner.
    pub fn new(position: Point, size: Point) -> Frame {
        let mut frame = Frame { origin: position, size, transform: None };
        for axis in 0..2 {
            if size[axis] < 0.0 {
                frame.origin[axis] = position[axis] + size[axis];
                frame.size[axis] = -size[axis];
            }
        }
        frame
    }

    pub fn turned(self, transform: [f32; 6]) -> Frame {
        Frame { transform: Some(transform), ..self }
    }

    #[doc(hidden)]
    pub fn show(&self, point: Point) -> Point {
        match self.transform {
            Some([a, b, c, d, x, y]) => [a * point[0] + c * point[1] + x, b * point[0] + d * point[1] + y],
            None => point,
        }
    }

    /// [`Self::show`] undone: where in the unturned rectangle a point of the screen is.
    #[doc(hidden)]
    pub fn place(&self, point: Point) -> Point {
        match self.transform {
            Some([a, b, c, d, x, y]) => {
                let determinant = a * d - b * c;
                if determinant == 0.0 {
                    return point;
                }
                let (px, py) = (point[0] - x, point[1] - y);
                [(d * px - c * py) / determinant, (a * py - b * px) / determinant]
            }
            None => point,
        }
    }
}
