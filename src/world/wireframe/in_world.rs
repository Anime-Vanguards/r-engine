//! What the crate `world` has of `world::wireframe`, which itself is in `kinds`

use super::*;
use crate::in_engine::State;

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
