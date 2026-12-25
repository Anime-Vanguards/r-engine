use glam::Mat3;

use super::*;

/// What a client answered (Studio 0.751, every number as float32): the caster and, for a turned one, its frame's rows; the part
/// and its centre ("turned": by CFrame.Angles(0.3, 0.5, 0.7)); where from; the size; the path; Position, Normal and Distance
const RECORDED: &str = "
        ball | box 300 90 300 | 294.999908 99 300.299988 | 1 | 0 -10 0 | 295 90.5 300.299988 | -2.00309714e-05 1 0 | 7.5
        ball | box 300 90 300 | 294.5 99 300.299988 | 1 | 0 -10 0 | 295 90.5 300.299988 | -0.499664247 0.866219163 0 | 7.63397455
        ball | box 300 90 300 | 294.01001 99 300.299988 | 1 | 0 -10 0 | 295 90.5 300.299988 | -0.989990234 0.141136169 0 | 8.35886478
        ball | wedge 320 90 350 | 308.150635 86.6692505 356.670746 | 0.5 | 14.1171074 1.08801413 -5.04266357 | 318 87.3898087 353.331116 | -1 0 0 | 9.95403862
        ball | wedge 320 90 350 | 331.645905 97.6150055 348.455841 | 1 | -21.0667534 -15.4268875 6.96747208 | 322 91.0909576 351.45462 | 0.975765944 0.175053403 -0.131290168 | 11.1222181
        ball | wedge 320 90 350 | 324.105499 79.97995 341.126251 | 2 | -9.81586647 14.0507812 12.6563931 | 320.57962 87 346 | 0 -0.98649621 -0.163784593 | 7.65325928
        ball | wedge 340 90 350 turned | 333.699646 97.9987869 340.391418 | 0.5 | 8.24342155 -15.8711386 16.188261 | 338.777008 88.6020432 349.678772 | -0.739938617 0.667133212 -0.0861630142 | 13.7752371
        ball | box 300 90 350 turned | 293.348602 94.222084 338.427063 | 2 | 13.5572891 -3.67484593 13.9278183 | 299.833405 92.0227661 345.949921 | -0.408727735 0.331561327 -0.850299239 | 8.26906204
        ball | corner 360 90 350 | 372.525391 87.2236557 344.395874 | 1 | -19.7845612 6.50666142 2.80298495 | 362 90.3667755 346 | 0.968218148 0 -0.250107437 | 10.1514597
        ball | wedge 320 90 350 | 314.756226 91.5108643 362.892639 | 0.5 | 4.30018806 -0.681660891 -18.6841698 | nil
        block | box 300 90 300 | 300.100006 96.5 296.25 | 1 1 1 | 0 -20 0 | 300.090912 90.5 296.590912 | 0 1 0 | 5.49999952
        block | box 300 90 300 | 289 90 298.5 | 1 1 1 | 20 0 0 | 295 90.5 298.636353 | -1 0 0 | 5.49999952
        block | box 300 90 300 | 300.299988 97.5 300.399994 0.916459501 -0.0919526666 0.389418334 0.174822375 0.967446685 -0.182986572 -0.359915376 0.235778823 0.90270108 | 1 1 1 | 1 -20 2 | 300.399323 90.5 301.54715 | 0 1 0 | 6.37685728
        block | truss 360 90 300 | 360.299988 98 300.399994 0.497651339 -0.775046051 0.389418334 -0.158856019 -0.522807479 -0.837518334 0.852706194 0.354930699 -0.383296609 | 1 1 1 | 0 -20 0 | 360.355988 91 300.812164 | 0 1 0 | 6.2404089
        block | wedge 320 90 300 | 320.100006 99 300 | 1 1 1 | 0 -20 0 | 320.080017 90.375 300.5 | 0 0.800000012 -0.599999964 | 8.125
        block | wedge 320 90 300 | 320.100006 91.5 290 | 1 1 1 | 0 0 20 | 320.080017 91 301.333344 | 0 0.800000012 -0.599999964 | 10.833333
        block | corner 340 90 300 | 332 90 298.799988 | 1 1 1 | 20 0 0 | 339.666656 89.5 298.933319 | -0.832050323 0.554700196 0 | 7.16666651
        block | corner 340 90 300 | 340.299988 100 300.399994 0.497651339 -0.775046051 0.389418334 -0.158856019 -0.522807479 -0.837518334 0.852706194 0.354930699 -0.383296609 | 1 1 1 | 1 -20 2 | 340.364777 89.2707672 300.972321 | 0 0.800000012 0.599999964 | 10.1916018
        block | box 400 90 300 turned | 400.100006 99 300 | 1 1 1 | 0 -20 0 | 399.600006 93.2445602 300.499969 | 0.671212196 0.723807454 -0.159928113 | 5.25542593
        block | wedge 380 90 300 turned | 380.299988 100 300.399994 0.497651339 -0.775046051 0.389418334 -0.158856019 -0.522807479 -0.837518334 0.852706194 0.354930699 -0.383296609 | 1 1 1 | 0 -20 0 | 381.131073 91.3135529 300.457275 | -0.739938736 0.667133272 -0.086163044 | 8.44965172
        wedge | box 300 90 300 | 300.100006 96.5 296.25 | 1 2 2 | 0 -20 0 | 300.090912 90.5 296.875 | 0 1 0 | 5
        wedge | box 300 90 300 | 300.299988 97.5 300.399994 0.916459501 -0.0919526666 0.389418334 0.174822375 0.967446685 -0.182986572 -0.359915376 0.235778823 0.90270108 | 1 2 2 | 1 -20 2 | 300.611237 90.5 301.82309 | 0 1 0 | 5.79805708
        wedge | wedge 320 90 300 | 320.100006 99 300 | 1 2 2 | 0 -20 0 | 320.080017 90.75 301 | 0 0.799999952 -0.600000024 | 7.25
        wedge | wedge 320 90 300 | 320.100006 88.5 290 | 1 2 2 | 0 0 20 | 320.080017 87.5 296.666656 | 0 0.800000012 -0.600000024 | 5.66666651
        wedge | wedge 320 90 300 | 312 90 298.799988 | 1 2 2 | 20 0 0 | 318 89.2799911 299.039978 | -1 0 0 | 5.5
        wedge | wedge 320 90 300 | 320.299988 100 300.399994 0.497651339 -0.775046051 0.389418334 -0.158856019 -0.522807479 -0.837518334 0.852706194 0.354930699 -0.383296609 | 1 2 2 | 1 -20 2 | 320.533508 91.1539612 301.538605 | 0 0.800000012 -0.600000024 | 7.45243359
        wedge | corner 340 90 300 | 332 90 298.799988 | 1 2 2 | 20 0 0 | 339.333344 89 298.506653 | -0.832050323 0.554700196 0 | 6.83333349
        wedge | corner 340 90 300 | 340.299988 100 300.399994 0.916459501 -0.0919526666 0.389418334 0.174822375 0.967446685 -0.182986572 -0.359915376 0.235778823 0.90270108 | 1 2 2 | 1 -20 2 | 340.926392 89.990387 300.012817 | 0 0.799999952 0.599999964 | 9.37058258
        wedge | wedge 380 90 300 turned | 380.299988 100 300.399994 0.497651339 -0.775046051 0.389418334 -0.158856019 -0.522807479 -0.837518334 0.852706194 0.354930699 -0.383296609 | 1 2 2 | 0 -20 0 | 381.36795 91.5490417 300.246307 | -0.591472387 0.797896564 -0.116281986 | 7.82385349
        wedge | wedge 380 90 300 turned | 380.100006 91.5 290 | 1 2 2 | 0 0 25 | 380.600006 90.4999771 298.718384 | -0.739938736 0.667133272 -0.086163044 | 7.71838665";

fn numbers(text: &str) -> Vec<f32> {
    text.split_whitespace().filter_map(|word| word.parse().ok()).collect()
}

fn vector(text: &str) -> Vec3 {
    Vec3::from_slice(&numbers(text))
}

/// A hull's or a box's corners by its name, half extents `half`
fn corners(name: &str, half: Vec3) -> Corners {
    match name {
        "wedge" => Corners::of_hull(&Hull::new(Kind::Wedge, half)),
        "corner" => Corners::of_hull(&Hull::new(Kind::CornerWedge, half)),
        _ => Corners::of_box(half),
    }
}

#[test]
fn casts_answer_what_a_client_does() {
    let turned = Mat3::from_cols_slice(&numbers("0.671212196 0.723807454 -0.159928113 -0.565354168 0.639409006 0.521086216 0.47942555 -0.259343386 0.838386655"));
    let mut seen = 0;
    for line in RECORDED.lines().filter(|line| !line.trim().is_empty()) {
        seen += 1;
        let fields: Vec<&str> = line.trim().split(" | ").collect();
        let (centre, size) = (vector(fields[1]), numbers(fields[3]));
        let name = fields[1].split(' ').next().unwrap();
        let half = match name {
            "truss" => Vec3::new(1.0, 1.0, 4.0),
            "box" if !line.contains("turned") => Vec3::new(5.0, 0.5, 5.0),
            _ => Vec3::new(2.0, 3.0, 4.0),
        };
        let frame = Affine3A::from_mat3_translation(if line.contains("turned") { turned } else { Mat3::IDENTITY }, centre);
        let from = numbers(fields[2]);
        let caster = if fields[0] == "ball" { Caster::ball(Vec3::from_slice(&from), size[0]) } else {
            let turn = if from.len() > 3 { Mat3::from_cols_slice(&from[3..]).transpose() } else { Mat3::IDENTITY };
            Caster::shape(&Affine3A::from_mat3_translation(turn, Vec3::from_slice(&from)), &corners(fields[0], Vec3::from_slice(&size) * 0.5))
        };
        let touch = caster.meets(&frame, &corners(name, half), &Path::of(vector(fields[4])));
        if fields[5] == "nil" {
            assert!(touch.is_none(), "{line}: {touch:?}");
            continue;
        }
        let touch = touch.unwrap_or_else(|| panic!("{line}: nothing"));
        // (a turned part's frame is only known to nine digits; on a slant a Position can be a last bit off, 7.7e-6 at 90 studs)
        let way = vector(fields[4]);
        let slanted = way.abs().max_element() < way.length();
        let near = if line.contains("turned") { 5e-5 } else if slanted { 1e-5 } else { 3e-6 };
        assert!((touch.position - vector(fields[5])).abs().max_element() < near, "{line}: {touch:?}");
        assert!((touch.normal - vector(fields[6])).abs().max_element() < 3e-6, "{line}: {touch:?}");
        assert!((touch.distance - numbers(fields[7])[0]).abs() < near, "{line}: {touch:?}");
    }
    assert_eq!(seen, 30);
}

/// What a hit at `length` leaves of a path
fn cut(mut path: Path, length: f32) -> Path {
    path.length = length;
    path
}

#[test]
fn a_second_part_with_the_same_top_stops_a_cast_a_rounding_earlier() {
    // two cubes of 4 studs at (100, 50, 100), a 1-stud block down 50 from some studs above them: a client hits the second from 9,
    // at 8.99999905, where the first alone reads 9; from 8.5 studs the first
    let (cube, corners) = (Affine3A::from_translation(Vec3::new(100.0, 50.0, 100.0)), Corners::of_box(Vec3::splat(2.0)));
    let falls = [(8.5f32, 8.5f32, None), (9.0, 9.0, Some(8.999999f32)), (15.0, 15.000001, Some(14.999999)), (18.5, 18.499998, None),
        (33.0, 33.0, Some(32.999996)), (35.0, 35.000004, Some(35.0))];
    for (above, alone, second) in falls {
        let block = Caster::shape(&Affine3A::from_translation(Vec3::new(100.3, 52.5 + above, 100.2)), &Corners::of_box(Vec3::splat(0.5)));
        let path = Path::of(Vec3::new(0.0, -50.0, 0.0));
        let first = block.meets(&cube, &corners, &path).unwrap();
        assert_eq!(first.distance, alone, "{above}");
        assert_eq!(block.meets(&cube, &corners, &cut(path, first.distance)).map(|touch| touch.distance), second, "{above}");
    }
}

/// Two cubes of 4 studs at (100, 50, 100), `p1` in the world first: where a cast on a slant starts, its path, the one a client
/// hits and the Distance, as it writes them (Studio 0.751, two takes of a client and a server alike)
const SLANTED: &str = "
        ball | 102.695526 41.9095459 91.5573273 | -3.71508789 15.3042603 15.8496399 | p1 | 8.49237061
        ball | 102.718628 60.3914604 105.350388 | -3.88916016 -21.088707 -11.4562073 | p2 | 9.09786034
        ball | 102.853874 60.4215012 105.219933 | -5.23600769 -22.1208954 -8.84849548 | p1 | 8.73813629
        ball | 104.673668 58.1127396 107.506012 | -7.44047546 -14.2273102 -16.2114868 | p1 | 9.00118637
        ball | 104.815834 56.5227356 91.1534424 | -8.74848938 -14.0993652 19.3561401 | p2 | 8.35934448
        ball | 105.942513 59.854187 96.5968323 | -12.5982819 -19.5646973 8.31311035 | p2 | 9.28839302
        ball | 111.103607 45.7344627 101.585907 | -22.869812 8.02869415 -4.93347168 | p2 | 9.30534458
        ball | 111.613922 52.3454132 101.901543 | -23.7062378 -4.61502075 -5.38951111 | p1 | 9.51340008
        ball | 93.5874863 40.3709679 96.8123016 | 13.8530426 20.0443192 7.92453003 | p1 | 9.11275959
        ball | 94.5564957 59.1209335 94.4163742 | 12.0773773 -19.0618134 9.94490051 | p2 | 8.58481693
        block | 102.695526 41.9095459 91.5573273 | -3.71508789 15.3042603 15.8496399 | p1 | 8.37749577
        block | 102.718628 60.3914604 105.350388 | -3.88916016 -21.088707 -11.4562073 | p2 | 9.09786034
        block | 102.853874 60.4215012 105.219933 | -5.23600769 -22.1208954 -8.84849548 | p1 | 8.73534298
        block | 104.815834 56.5227356 91.1534424 | -8.74848938 -14.0993652 19.3561401 | p2 | 8.35934544
        block | 105.942513 59.854187 96.5968323 | -12.5982819 -19.5646973 8.31311035 | p2 | 9.28839302
        block | 111.103607 45.7344627 101.585907 | -22.869812 8.02869415 -4.93347168 | p1 | 9.30534458
        block | 111.613922 52.3454132 101.901543 | -23.7062378 -4.61502075 -5.38951111 | p1 | 9.51340008
        block | 93.5874863 40.3709679 96.8123016 | 13.8530426 20.0443192 7.92453003 | p1 | 9.11275959
        block | 94.5564957 59.1209335 94.4163742 | 12.0773773 -19.0618134 9.94490051 | p2 | 8.56541634
        block | 97.635437 43.9672623 89.8997574 | 5.74511719 10.2628632 19.9932709 | p2 | 8.81780338";

#[test]
fn a_cast_on_a_slant_picks_the_cube_a_client_does() {
    let (cube, corners) = (Affine3A::from_translation(Vec3::new(100.0, 50.0, 100.0)), Corners::of_box(Vec3::splat(2.0)));
    for line in SLANTED.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.trim().split(" | ").collect();
        let caster = match fields[0] {
            "ball" => Caster::ball(vector(fields[1]), 0.5),
            _ => Caster::shape(&Affine3A::from_translation(vector(fields[1])), &Corners::of_box(Vec3::splat(0.5))),
        };
        let path = Path::of(vector(fields[2]));
        let first = caster.meets(&cube, &corners, &path).unwrap();
        let second = caster.meets(&cube, &corners, &cut(path, first.distance));
        let hit = second.map_or(("p1", first.distance), |touch| ("p2", touch.distance));
        assert_eq!(hit, (fields[3], numbers(fields[4])[0]), "{line}");
    }
}

#[test]
fn a_block_that_passes_an_edge_by_a_hair_misses() {
    // a 1-stud block falling 0.002 studs in front of a cube of 4 studs at (100, 50, 100) meets the 6-stud one behind it 3 studs
    // lower (Studio 0.751): four corners of the difference lie in one plane on the way, which is no touch
    let block = Caster::shape(&Affine3A::from_translation(vector("98.9281769 79.9755859 102.059059")), &Corners::of_box(Vec3::splat(0.5)));
    let path = Path::of(vector("-0.407104492 -60 0.967926025"));
    let cube = |at: Vec3, half: f32| block.meets(&Affine3A::from_translation(at), &Corners::of_box(Vec3::splat(half)), &path);
    assert!(cube(Vec3::new(100.0, 50.0, 100.0), 2.0).is_none());
    assert_eq!(cube(Vec3::new(100.0, 47.0, 100.0), 3.0).map(|touch| touch.distance), Some(29.480099));
}

#[test]
fn a_path_that_clears_a_part_never_touches_it() {
    let (frame, corners) = (Affine3A::from_translation(Vec3::new(300.0, 90.0, 300.0)), Corners::of_box(Vec3::new(5.0, 0.5, 5.0)));
    let reach = Vec3::new(5.0, 0.5, 5.0).length();
    for step in 0..200 {
        let caster = Caster::ball(Vec3::new(280.0 + 0.2 * step as f32, 99.0, 300.0), 1.0);
        let path = Path::of(Vec3::new(1.0, -20.0, 0.0));
        assert!(caster.meets(&frame, &corners, &path).is_none() || !caster.clears(Vec3::new(300.0, 90.0, 300.0), reach, &path), "{step}");
    }
    assert!(Caster::ball(Vec3::new(280.0, 99.0, 300.0), 1.0).clears(Vec3::new(300.0, 90.0, 300.0), reach, &Path::of(Vec3::new(0.0, -20.0, 0.0))));
}
