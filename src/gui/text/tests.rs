#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use super::*;

#[test]
fn rich_content_drops_tags_and_reads_escapes() {
    assert_eq!(rich_content("<b>Bold</b> and <font color=\"#ff0000\">red</font>"), "Bold and red");
    assert_eq!(rich_content("a &lt; b &amp;&amp; c &gt; d"), "a < b && c > d");
    assert_eq!(rich_content("1 < 2"), "1 < 2");
    assert_eq!(rich_content("&nbsp;"), "&nbsp;");
}

/// The two boxes of the recordings [`billboard_scaled`] names: "iiiiii nnn" in SourceSans is 267 x 100 at TextSize 100
#[test]
fn a_billboards_scaled_text_block_is_99_hundredths_of_its_fit() {
    let read = |w: f64, h: f64| billboard_scaled(w, h, |_| (267.0, 100.0)).map(|(w, h, k)| (f32r(w * k), f32r(h * k)));
    assert_eq!(read(120.0, 27.0), Some((f32r(71.3691025), f32r(26.7300014))));
    assert_eq!(read(90.0, 34.0), Some((f32r(89.0999985), f32r(33.3707886))));
    assert_eq!(read(130.0, 60.0), Some((f32r(128.700012), f32r(48.2022476))));
    // (past TextSize 100 the text stays at 100)
    assert_eq!(read(900.0, 400.0), Some((267.0, 100.0)));
}

/// Words of these widths broken greedily at whole px in 300 boxes: the size and factor of the search that lays the text out at
/// each of its 48 steps, from at most 15 layouts (12 on average)
#[test]
fn a_billboards_search_lays_text_out_a_few_times() {
    let words = [267.0, 31.0, 88.0, 140.0, 12.0, 301.0, 77.0, 45.0, 190.0, 63.0, 8.0, 222.0];
    let wrapped = |limit: f64| {
        let limit = crate::text_measure::wrap_width(limit, 1.0) as f64;
        let (mut widest, mut line, mut lines) = (0.0f64, 0.0, 1.0);
        for word in words {
            if line > 0.0 && line + 25.0 + word > limit {
                (line, lines) = (0.0, lines + 1.0);
            }
            line += if line > 0.0 { 25.0 + word } else { word };
            widest = widest.max(line);
        }
        (widest, 100.0 * lines)
    };
    let plain = |box_w: f64, box_h: f64| {
        let fits = |(w, h): (f64, f64), k: f64| w * k <= box_w * (1.0 + 1e-12) && h * k <= box_h * (1.0 + 1e-12);
        let mut fitting = wrapped(f64::INFINITY);
        let (mut low, mut high) = (0.0, box_h / fitting.1);
        if fits(wrapped(box_w / high), high) {
            fitting = wrapped(box_w / high);
        } else {
            for _ in 0..48 {
                let middle = (low + high) / 2.0;
                let size = wrapped(box_w / middle);
                if fits(size, middle) { (low, fitting) = (middle, size) } else { high = middle }
            }
        }
        let fit = (box_h / fitting.1).min(box_w / fitting.0);
        (fitting.0, fitting.1, f32r(f32r(0.99) * f32r(fit)).min(1.0))
    };
    for step in 0..300 {
        let (box_w, box_h) = (40.0 + 3.7 * f64::from(step), 20.0 + f64::from(step * 7 % 180));
        let layouts = std::cell::Cell::new(0);
        let found = billboard_scaled(box_w, box_h, |limit| {
            layouts.set(layouts.get() + 1);
            wrapped(limit)
        });
        assert_eq!(found, Some(plain(box_w, box_h)), "{box_w} x {box_h}");
        assert!(layouts.get() <= 15, "{box_w} x {box_h}: {} layouts", layouts.get());
    }
}

#[test]
fn local_bounds_never_come_back_below_the_bounds() {
    assert_eq!(local_bounds(15.0, 1.0), 15.0);
    for (bounds, scale) in [(15.0, 0.885), (31.0, 1.3), (7.0, 0.625)] {
        let local = local_bounds(bounds, scale);
        assert!(f32r(local * scale) >= bounds, "{bounds} at {scale}: {local}");
    }
}

#[test]
fn largest_fitting_finds_the_prefixs_end() {
    assert_eq!(largest_fitting(1.0, 100.0, |size| size <= 37.0), 37.0);
    assert_eq!(largest_fitting(1.0, 100.0, |_| false), 1.0);
    assert_eq!(largest_fitting(1.0, 100.0, |_| true), 100.0);
    assert_eq!(largest_fitting(5.0, f64::INFINITY, |size| size <= 9.0), 5.0);
}
