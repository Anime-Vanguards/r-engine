use super::*;

#[test]
fn rich_content_drops_tags_and_reads_escapes() {
    assert_eq!(rich_content("<b>Bold</b> and <font color=\"#ff0000\">red</font>"), "Bold and red");
    assert_eq!(rich_content("a &lt; b &amp;&amp; c &gt; d"), "a < b && c > d");
    assert_eq!(rich_content("1 < 2"), "1 < 2");
    assert_eq!(rich_content("&nbsp;"), "&nbsp;");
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
