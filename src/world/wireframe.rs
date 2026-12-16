//! What a WireframeHandleAdornment holds: the lines and texts its methods draw, which no property keeps (docs
//! https://create.roblox.com/docs/reference/engine/classes/WireframeHandleAdornment). It "begins empty"; `AddLine`, `AddLines`
//! and `AddPath` add lines and `AddText` a text, each "relative to the center of the Adornee" and in the Color3 (and
//! Transparency and Thickness) the adornment has at the call: those "only affect subsequent draws and do not update lines already
//! drawn"; `Clear` "instantly clears all lines and text". The recorder writes the lines ([`encoded`]) as `WireframeLines`, which
//! r-object draws (its scene/adornments.rs).

use rustc_hash::FxHashMap;

use crate::{InstanceId, State};

/// One line, as drawn
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub color: [f32; 3],
    pub transparency: f32,
    pub thickness: f32,
}

/// One text, as drawn (`size`: AddText's, 12 by default)
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub at: [f32; 3],
    pub text: String,
    pub size: i32,
    pub color: [f32; 3],
    pub transparency: f32,
}

/// An adornment's lines and texts, first drawn first
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wireframe {
    pub lines: Vec<Line>,
    pub texts: Vec<Text>,
}

/// The adornments' wireframes, by instance ([`State::wireframes`])
#[derive(Debug, Default)]
pub struct Wireframes {
    by_instance: FxHashMap<InstanceId, Wireframe>,
}

/// How the points of an add make lines: each two a line (`AddLine`, `AddLines`: "Each pair of Vector3 points in the array acts as a
/// starting point and ending point for a line", a last point without its pair drawing nothing), one after another (`AddPath`: "in a
/// sequence from point to point"), or that closed (`AddPath` with `loop`: "ending point connected to starting point")
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joined {
    Pairs,
    Path,
    Loop,
}

impl Wireframes {
    /// Whether no adornment holds anything
    pub fn is_empty(&self) -> bool {
        self.by_instance.is_empty()
    }

    /// What `id` holds (None: nothing was drawn, or it was cleared)
    pub fn of(&self, id: InstanceId) -> Option<&Wireframe> {
        self.by_instance.get(&id).filter(|held| !held.lines.is_empty() || !held.texts.is_empty())
    }

    /// Every adornment that holds something, with what it holds
    pub fn iter(&self) -> impl Iterator<Item = (InstanceId, &Wireframe)> {
        self.by_instance.iter().map(|(&id, held)| (id, held))
    }

    /// Adds the lines `points` make, `joined` so, in `look` (colour, transparency, thickness)
    pub fn add_lines(&mut self, id: InstanceId, points: &[[f32; 3]], joined: Joined, color: [f32; 3], transparency: f32, thickness: f32) {
        let line = |from: [f32; 3], to: [f32; 3]| Line { from, to, color, transparency, thickness };
        let lines: Vec<Line> = match joined {
            Joined::Pairs => points.chunks_exact(2).map(|pair| line(pair[0], pair[1])).collect(),
            Joined::Path | Joined::Loop => {
                let closing = (joined == Joined::Loop && points.len() > 2).then(|| line(points[points.len() - 1], points[0]));
                points.windows(2).map(|pair| line(pair[0], pair[1])).chain(closing).collect()
            }
        };
        if !lines.is_empty() {
            self.by_instance.entry(id).or_default().lines.extend(lines);
        }
    }

    pub fn add_text(&mut self, id: InstanceId, text: Text) {
        self.by_instance.entry(id).or_default().texts.push(text);
    }

    /// `Clear`
    pub fn clear(&mut self, id: InstanceId) {
        self.by_instance.remove(&id);
    }
}

/// `id`'s lines as the recorder writes them (`WireframeLines`): one line of text per line, eleven numbers apart by spaces: its
/// start and end (x y z twice), its colour (r g b, 0 to 1), its transparency and its thickness, each rounded to 1e-5
pub fn encoded(state: &State, id: InstanceId) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for line in state.wireframes.of(id).map_or(&[][..], |held| &held.lines[..]) {
        let numbers = line.from.iter().chain(&line.to).chain(&line.color).chain([&line.transparency, &line.thickness]);
        for (index, &number) in numbers.enumerate() {
            let rounded = ((f64::from(number) * 1e5).round() / 1e5) as f32;
            let _ = write!(text, "{}{}", if index == 0 { "" } else { " " }, if rounded == 0.0 { 0.0 } else { rounded });
        }
        text.push('\n');
    }
    text
}
