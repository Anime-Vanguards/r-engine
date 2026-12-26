use super::*;

fn turned(centre: [f64; 3], size: [f64; 3], degrees: f64) -> CastBox {
    let (s, c) = degrees.to_radians().sin_cos();
    CastBox { centre: DVec3::from(centre), axes: [DVec3::new(c, 0.0, -s), DVec3::Y, DVec3::new(s, 0.0, c)], half: DVec3::from(size) / 2.0 }
}

#[test]
fn a_turned_box_lands_where_a_client_reports_it() {
    // query_edges.luau "turned box 30": a 2 x 1 x 1 box turned 30 degrees about Y, cast down 20 from (302, 100, 301) onto a
    // 10 x 1 x 10 wall at y 90; the client reports 301.1091 90.5000 301.3576 (the centre ratio put it at 301.6350, 300.8427)
    let wall = turned([300.0, 90.0, 300.0], [10.0, 1.0, 10.0], 0.0);
    let at = witness(&turned([302.0, 100.0, 301.0], [2.0, 1.0, 1.0], 30.0), DVec3::new(0.0, -20.0, 0.0), &wall).unwrap();
    assert!((at - DVec3::new(301.1091, 90.5, 301.3576)).abs().max_element() < 5e-5, "{at}");
}

#[test]
fn subsets_come_by_size_then_in_order() {
    assert_eq!(combinations(4, 2), [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]]);
    assert_eq!(combinations(3, 3), [[0, 1, 2]]);
}
