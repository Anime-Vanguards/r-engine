use super::*;

fn measure(width: f64, rich: bool, last_run: f64) -> TextMeasure {
    TextMeasure {
        text_size: 16.0,
        pixel_scale: 1.0,
        absolute_x: width,
        absolute_y: 16.0,
        bounds_x: width,
        bounds_y: 16.0,
        fit_x: width,
        fit_y: 16.0,
        layout_fits: true,
        width,
        rich,
        last_run,
        key: 0,
        drawn: None,
    }
}

/// The rule as measured, written out: plain text whose float32 TextBounds.X change is exactly the last run's advance
fn reference(old: Option<&TextMeasure>, info: &TextMeasure, dpi: f64) -> bool {
    if info.rich {
        return false;
    }
    let inverse = f32r(1.0 / dpi);
    let exact = |info: &TextMeasure| f32r(info.width * inverse);
    let change = f32r(exact(info) - old.map_or(0.0, exact)).abs();
    change != 0.0 && info.last_run > 0.0 && change == info.last_run
}

#[test]
fn held_text_bounds_follow_the_last_run_of_spaces() {
    let widths = [0.0, -0.0, 4.0, 6.0, 8.0, 12.0, 16.0, 18.0, 24.0, 1e12, f64::NAN, f64::INFINITY];
    for dpi in [1.0, 1.5, 2.0, 3.0] {
        for rich in [false, true] {
            for last_run in [0.0, 3.0, 4.0, 6.0, 16.0] {
                for &new_w in &widths {
                    let info = measure(new_w, rich, last_run);
                    assert_eq!(holds_text_bounds(None, &info, dpi), reference(None, &info, dpi), "dpi={dpi} rich={rich} new_w={new_w}");
                    for &old_w in &widths {
                        let old = measure(old_w, rich, 0.0);
                        assert_eq!(holds_text_bounds(Some(&old), &info, dpi), reference(Some(&old), &info, dpi), "dpi={dpi} rich={rich} old_w={old_w} new_w={new_w}");
                    }
                }
            }
        }
    }
    // ("Hello" -> "Hello " at 1x: a 4 px space)
    assert!(holds_text_bounds(Some(&measure(30.0, false, 0.0)), &measure(34.0, false, 4.0), 1.0));
    assert!(!holds_text_bounds(Some(&measure(30.0, false, 0.0)), &measure(34.0, true, 4.0), 1.0));
}
