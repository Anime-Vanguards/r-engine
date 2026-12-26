//! What the crate `engine` has of `gui::text`, which itself is in `kinds`

use super::*;
use crate::gui::num::in_kinds::clamp;
use crate::in_engine::Engine;

/// Lays a text object's text out for the layout (`LayoutText`).
pub trait TextLayouter {
    /// Lays out `object`'s text for a content box of (`width`, `height`) local px at the accumulated UIScale `scale` and
    /// device pixel scale `dpi`. `auto_width`: measuring an automatic width (no wrapping, no truncation against the box).
    /// Called while the layout holds the engine's state: an implementation reads none of it.
    #[allow(clippy::too_many_arguments)]
    fn layout_text(&self, engine: &Engine, object: &TextObject, width: f64, height: f64, scale: f64, dpi: f64, auto_width: bool) -> TextMeasure;
}

/// r-engine's [`TextLayouter`]: the text measured with the open font files' tables (crate::text_measure), as
/// TextService:GetTextSize measures it: laid out in device px at floor(size x DPI), so TextBounds are a client's for the faces it
/// has tables of. TextScaled takes the largest whole size whose text fits the box; a UITextSizeConstraint bounds the size;
/// LineHeight spaces the lines apart; rich text is measured as the text its markup shows. Truncation leaves TextBounds as they
/// are.
pub struct StudioText;

impl TextLayouter for StudioText {
    fn layout_text(&self, _engine: &Engine, object: &TextObject, width: f64, height: f64, scale: f64, dpi: f64, auto_width: bool) -> TextMeasure {
        let face = crate::text_measure::face_sized(object.family, object.weight, object.style);
        let raw = String::from_utf8_lossy(object.text);
        let text = if object.rich { rich_content(&raw) } else { raw.into_owned() };
        let wrapped = object.wrapped && !auto_width;
        // (logical px at the UIScale'd size, as a client measures: the box in float32)
        let box_w = if auto_width { f64::INFINITY } else { f32r(width * scale) };
        let box_h = f32r(height * scale);
        let limit = if wrapped { box_w } else { f64::INFINITY };
        let line_height = if object.line_height > 0.0 { object.line_height } else { 1.0 };
        // (LineHeight spaces the lines apart, the last one as tall as the text: three lines of 16 at 1.5 are 64, measured)
        let measure = |size: f64| {
            let (w, h, run) = crate::text_measure::measure_runs(face, &text, size, limit, dpi);
            if line_height == 1.0 {
                return (w, h, run);
            }
            let line = crate::text_measure::line_height(face, size, dpi);
            let lines = if line > 0.0 { (h / line).round() } else { 0.0 };
            (w, if lines > 0.0 { line + (lines - 1.0) * (line * line_height + 1e-6).floor() } else { h }, run)
        };
        let bounded = object.constraint.map(|constraint| (lmax(constraint.min_text_size.floor(), 1.0), lmax(constraint.max_text_size.floor(), 1.0)));
        // (the size in logical px the text is laid out at: floor(TextSize x UIScale), TextScaled's pick, or a constraint's bound)
        let effective = if object.scaled {
            let low = bounded.map_or_else(|| lmax((f32r(scale) + 1e-9).floor(), 1.0), |(low, _)| low);
            let high = bounded.map_or_else(|| lmax((f32r(100.0 * scale) + 1e-9).floor(), 1.0), |(low, high)| lmax(high, low));
            let fits = |size: f64| {
                let (w, h, _) = measure(size);
                w <= box_w + 1e-6 && h <= box_h + 1e-6
            };
            let picked = largest_fitting(low, lmax(high, low), fits);
            if picked < 3.0 && bounded.is_none() { 1.0 } else { picked }
        } else {
            let effective = lmax((f32r(clamp(object.text_size.floor(), 1.0, 100.0) * scale) + 1e-9).floor(), 1.0);
            match bounded {
                Some((low, high)) => clamp(effective, low, lmax(high, low)),
                None => effective,
            }
        };
        let (exact_x, exact_y, last_run) = measure(effective);
        // TextBounds of wrapped plain text count the lines the box holds: the first, then each whose bottom is within the
        // box; TextFits and an automatic size still take every line (`fit_y`, `bounds_y`). Studio 0.751: 16 px SourceSans
        // one word to a line in a 40 x 120 label reads 112 high, TextFits false (ui-text/wrap-align/2026-12-16-172530-45acc1);
        // 18 px Legacy in a 120 x 24 label one 27 px line (tools/parity/probes/gui_server.luau). Rich text keeps its lines.
        let shown_y = if wrapped && !object.rich && exact_y > box_h {
            let line = crate::text_measure::line_height(face, effective, dpi);
            let step = if line_height == 1.0 { line } else { (line * line_height + 1e-6).floor() };
            if line > 0.0 && step > 0.0 {
                let slack = lmax(1e-6, box_h * 4.0 * f64::from(f32::EPSILON));
                let lines = ((exact_y - line) / step).round() + 1.0;
                let held = clamp(((box_h + slack - line) / step).floor() + 1.0, 1.0, lmax(lines, 1.0));
                line + (held - 1.0) * step
            } else {
                exact_y
            }
        } else {
            exact_y
        };
        let (absolute_x, absolute_y) = (text_bounds(exact_x), text_bounds(shown_y));
        let full_y = text_bounds(exact_y);
        let text_size = if object.scaled || bounded.is_some() { effective / scale } else { object.text_size };
        TextMeasure {
            text_size,
            pixel_scale: dpi * scale,
            absolute_x,
            absolute_y,
            bounds_x: local_bounds(absolute_x, scale),
            bounds_y: local_bounds(full_y, scale),
            fit_x: local_bounds(exact_x, scale),
            fit_y: local_bounds(exact_y, scale),
            layout_fits: !wrapped || exact_x <= box_w + 1e-6,
            width: exact_x * dpi,
            rich: object.rich,
            last_run,
            key: 0,
            drawn: None,
        }
    }
}
