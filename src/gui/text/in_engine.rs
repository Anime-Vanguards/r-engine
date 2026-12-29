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
/// has tables of. TextScaled takes the largest whole size whose text fits the box with every word whole, no more than 100 px on
/// screen; a UITextSizeConstraint bounds the size; LineHeight spaces the lines apart; rich text is measured as the text its markup
/// shows. Truncation leaves TextBounds as they are.
pub struct StudioText;

impl TextLayouter for StudioText {
    fn layout_text(&self, engine: &Engine, object: &TextObject, width: f64, height: f64, scale: f64, dpi: f64, auto_width: bool) -> TextMeasure {
        let face = crate::text_measure::face_sized(object.family, object.weight, object.style);
        ResolvedText(face).layout_text(engine, object, width, height, scale, dpi, auto_width)
    }
}

/// The built-in layouter with the face chosen by a playing client's font cache.
#[doc(hidden)]
pub struct ResolvedText(pub crate::text_measure::Sized);

impl TextLayouter for ResolvedText {
    fn layout_text(&self, engine: &Engine, object: &TextObject, width: f64, height: f64, scale: f64, dpi: f64, auto_width: bool) -> TextMeasure {
        let face = self.0;
        let text = String::from_utf8_lossy(&crate::gui::rich_text::in_kinds::shown(&engine.reflection, object.text, object.rich)).into_owned();
        let wrapped = object.wrapped && !auto_width;
        // (logical px at the UIScale'd size, as a client measures: the box in float32)
        let box_w = if auto_width { f64::INFINITY } else { f32r(width * scale) };
        let box_h = f32r(height * scale);
        let limit = if wrapped { box_w } else { f64::INFINITY };
        let line_height = if object.line_height > 0.0 { object.line_height } else { 1.0 };
        // (LineHeight spaces the lines apart, the last one as tall as the text, in float32: three lines of 16 at 1.5 are 64, and three of
        // 15 at 1.08 are 47.4 at 1x, recordings automation/client/rui_layout_spaced/2026-12-28-130558-82d0cd and rui_screens_all_10)
        let pitch = |line: f64| if line_height == 1.0 { line } else { f32r(line * line_height) };
        let measure = |size: f64| {
            let (w, h, run) = crate::text_measure::measure_runs(face, &text, size, limit, dpi);
            if line_height == 1.0 {
                return (w, h, run);
            }
            let line = crate::text_measure::line_height(face, size, dpi);
            let lines = if line > 0.0 { (h / line).round() } else { 0.0 };
            (w, if lines > 0.0 { f32r(line + (lines - 1.0) * pitch(line)) } else { h }, run)
        };
        let bounded = object.constraint.map(|constraint| (lmax(constraint.min_text_size.floor(), 1.0), lmax(constraint.max_text_size.floor(), 1.0)));
        // (the size in logical px the text is laid out at: floor(TextSize x UIScale), TextScaled's pick, or a constraint's bound)
        let effective = if object.scaled {
            let low = bounded.map_or_else(|| lmax((f32r(scale) + 1e-9).floor(), 1.0), |(low, _)| low);
            // (no more than 100 px on screen under any UIScale: "Secret" in one of 1.5 in a frame without a size is 100 px high and not
            // 150, recordings automation/client/rui_layout_odd2/2026-12-28-104245-9c7683 and ui-text/text-scaled-legacy-max)
            let most = (100.0 / face.size + 1e-9).floor();
            let high = lmax(bounded.map_or(most, |(_, high)| high.min(most)), low);
            // (and breaks no word: "Secret" in a label 100 px wide that is automatic on Y is one line 46 px high, "Two words here" three
            // of 48, recording automation/client/rui_layout_odd/2026-12-28-103713-94bb81)
            let words_fit = |size: f64| {
                !wrapped || text.split([' ', '\t', '\n']).all(|word| crate::text_measure::measure_runs(face, word, size, f64::INFINITY, dpi).0 <= box_w + 1e-6)
            };
            let fits = |size: f64| {
                let (w, h, _) = measure(size);
                w <= box_w + 1e-6 && h <= box_h + 1e-6 && words_fit(size)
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
        // box, and an automatic height those of its room; TextFits takes every line (`fit_y`). Studio 0.751: 16 px SourceSans
        // one word to a line in a 40 x 120 label reads 112 high, TextFits false (ui-text/wrap-align/2026-12-16-172530-45acc1);
        // 18 px Legacy in a 120 x 24 label one 27 px line (tools/parity/probes/gui_server.luau). Rich text keeps its lines.
        let shown_y = if wrapped && !object.rich && exact_y > box_h {
            let line = crate::text_measure::line_height(face, effective, dpi);
            let step = pitch(line);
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
        // (at device scale 1 a fraction stays, as in a BillboardGui below)
        let whole = |px: f64| if dpi == 1.0 { f32r(px) } else { text_bounds(px) };
        let (absolute_x, absolute_y) = (whole(exact_x), whole(shown_y));
        let text_size = if object.scaled || bounded.is_some() { effective / scale } else { object.text_size };
        let measured = TextMeasure {
            text_size,
            pixel_scale: dpi * scale,
            absolute_x,
            absolute_y,
            bounds_x: local_bounds(absolute_x, scale),
            bounds_y: local_bounds(absolute_y, scale),
            fit_x: local_bounds(exact_x, scale),
            fit_y: local_bounds(exact_y, scale),
            layout_fits: !wrapped || exact_x <= box_w + 1e-6,
            width: exact_x * dpi,
            rich: object.rich,
            last_run,
            key: 0,
            drawn: None,
        };
        // (TextScaled text in a BillboardGui; its TextFits stays the ScreenGui rule's)
        if object.scaled && object.billboard && !auto_width && !text.is_empty() && box_w > 0.0 && box_h > 0.0 {
            // (in device px at TextSize 100, its lines `line_height` apart)
            let at = |limit: f64| {
                let (w, h, _) = crate::text_measure::measure_runs(face, &text, 100.0 * dpi, limit, 1.0);
                let line = crate::text_measure::line_height(face, 100.0 * dpi, 1.0);
                (w, if line > 0.0 { line * (1.0 + ((h / line).round() - 1.0) * line_height) } else { h })
            };
            if let Some((w, h, k)) = billboard_scaled(box_w * dpi, box_h * dpi, at) {
                // (a last digit over a whole px is that px: two lines of 24.75 px in a box 50 px high, 33.000004 here, read 33)
                let bounds = |px: f64| if dpi == 1.0 { f32r(px * k) } else { text_bounds(f32r(px * k / dpi) - 1e-5) };
                let (x, y) = (bounds(w), bounds(h));
                return TextMeasure {
                    text_size: 100.0 * k / scale,
                    absolute_x: x,
                    absolute_y: y,
                    bounds_x: local_bounds(x, scale),
                    bounds_y: local_bounds(y, scale),
                    width: w * k,
                    ..measured
                };
            }
        }
        measured
    }
}
