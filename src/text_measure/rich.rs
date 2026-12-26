//! Styled text in GetTextBoundsAsync. Studio 0.751, text_bounds_text (client and server): measure
//! the decoded text, carry the pen across <br/>, and use the larger size on a mixed line.
//! Tag meanings: https://create.roblox.com/docs/ui/rich-text

use super::{Sized, WEIGHTS, f32r, face_named, fonts, pixels, shape, table, wrap};
use crate::{Reflection, gui::rich_text::{self, Tag}};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Style<'a> {
    pub family: &'a str,
    pub weight: &'a str,
    pub style: &'a str,
    pub size: f64,
    pub uppercase: bool,
}

impl<'a> Style<'a> {
    fn enter(mut self, reflection: &'a Reflection, tag: &Tag<'a>, missing: &mut bool) -> Self {
        match tag.name {
            b"b" => self.weight = "Bold",
            b"i" => self.style = "Italic",
            b"uc" | b"uppercase" => self.uppercase = true,
            b"sc" | b"smallcaps" => *missing = true,
            b"font" => {
                if let Some(name) = tag.value(b"face")
                    && let Some((family, weight, style)) = rich_text::face_family(reflection, name)
                {
                    self.family = family;
                    self.weight = weight;
                    self.style = style;
                }
                if let Some(family) = tag.value(b"family") {
                    self.family = family;
                }
                if let Some(weight) = tag.value(b"weight") {
                    let numeric = weight.trim().parse::<usize>().ok();
                    if let Some(index) = WEIGHTS.iter().enumerate().position(|(i, name)| name.eq_ignore_ascii_case(weight) || numeric == Some((i + 1) * 100)) {
                        self.weight = WEIGHTS[index];
                    } else {
                        *missing = true;
                    }
                }
                if let Some(size) = tag.value(b"size") {
                    match size.trim().parse::<u16>() {
                        Ok(size) if size > 0 => self.size = f64::from(size),
                        _ => *missing = true,
                    }
                }
            }
            _ => {}
        }
        self
    }
}

pub(super) fn measure<'a>(
    reflection: &'a Reflection, text: &'a str, base: Style<'a>, sized: Sized, limit: f64, dpi: f64,
) -> Option<((f64, f64), bool)> {
    let mut missing = false;
    let mut runs: Vec<(usize, Style<'a>)> = Vec::new();
    let shown = rich_text::parse(
        text.as_bytes(), &|name| rich_text::face_family(reflection, name).is_some(), base,
        |style, tag| style.enter(reflection, tag, &mut missing),
        |end, style| {
            if let Some((last, previous)) = runs.last_mut() {
                if *last == end {
                    return;
                }
                if *previous == style {
                    *last = end;
                    return;
                }
            }
            if end > 0 {
                runs.push((end, style));
            }
        },
    )?;
    if runs.is_empty() || (runs.len() == 1 && runs[0].1 == base) {
        return Some((super::measure(sized, &String::from_utf8_lossy(&shown), base.size, limit, dpi), missing));
    }
    let limit = if limit.is_finite() { f32r(limit * dpi).floor() as i64 } else { i64::MAX };
    let fallback = &fonts().tables[fonts().source_sans];
    let (mut width, mut height) = (0_i64, 0.0);
    let (mut chars, mut pens, mut spaces, mut heights) = (Vec::new(), Vec::new(), Vec::new(), Vec::<f64>::new());
    let mut finish = |pens: &[i64], spaces: &[bool], heights: &[f64], empty: f64| {
        wrap(pens, spaces, limit, |range, advance| {
            width = width.max(advance);
            height += heights[range].iter().copied().reduce(f64::max).unwrap_or(empty);
        });
    };
    let (mut pen, mut lettered) = (0, false);
    let mut start = 0;
    let mut px = pixels(sized, base.size, dpi);
    for (end, style) in runs {
        let face = if (style.family, style.weight, style.style) == (base.family, base.weight, base.style) {
            sized
        } else {
            let face = face_named(style.family, style.weight, style.style);
            missing |= !face.exact || face.sized.is_err();
            face.sized.unwrap_or(sized)
        };
        px = pixels(face, style.size, dpi);
        let table = table(face.table);
        let scales = table.scales(px as i64);
        let source = (fallback, fallback.scales(px as i64).0);
        let run = String::from_utf8_lossy(&shown[start..end]);
        for (index, part) in run.split('\n').enumerate() {
            if index != 0 {
                finish(&pens, &spaces, &heights, px);
                pens.clear();
                spaces.clear();
                heights.clear();
            }
            chars.clear();
            if style.uppercase {
                chars.extend(part.chars().flat_map(char::to_uppercase));
            } else {
                chars.extend(part.chars());
            }
            shape(table, scales, source, &chars, &mut pen, &mut lettered, &mut pens, &mut spaces);
            heights.resize(spaces.len(), px);
        }
        start = end;
    }
    finish(&pens, &spaces, &heights, px);
    Some(((width as f64 / dpi, height / dpi), missing))
}
