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
