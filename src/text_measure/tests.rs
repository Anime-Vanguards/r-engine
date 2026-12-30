use super::{CloudId, Sized, WEIGHTS, cloud_id, face_named, family_file, fonts, measure, slot};

fn family(name: &str) -> String {
    format!("rbxasset://fonts/families/{name}.json")
}

fn sized(name: &str, weight: &str, style: &str) -> Sized {
    face_named(&family(name), weight, style).sized.unwrap_or_else(|error| panic!("{name} {weight} {style}: {error}"))
}

/// TextService:GetTextSize's answer: the measure rounded up to whole GUI units
fn text_size(face: Sized, text: &str, size: f64, frame: f64, dpi: f64) -> (f64, f64) {
    let (x, y) = measure(face, text, size, if frame > 0.0 { frame } else { f64::INFINITY }, dpi);
    (crate::gui::text::text_bounds(x), crate::gui::text::text_bounds(y))
}

/// FredokaOne as an unmodified Studio 0.751 measures it with GetTextSize (recordings parity/text_fit/2026-12-16-183054-323ef2, a
/// play test's client at device scale 1.5, and parity-server/text_fit/2026-12-16-183314-c14da4, its server at 1): text at
/// sizes 1-3, ligatures, the kern into the first letter, words wider than the frame, trailing spaces and long random lines.
/// The client's answers are smaller than the server's at small sizes: it lays the text out at floor(size x 1.5) device px.
/// `(text, size, frame, width, height)`.
#[test]
fn fredoka_one_measures_as_a_studio_client_and_server_do() {
    let face = sized("FredokaOne", "Regular", "Normal");
    let client = [
        ("Hello", 1.0, 0.0, 3.0, 1.0),
        ("Hello", 3.0, 0.0, 7.0, 3.0),
        ("Sett", 3.0, 0.0, 6.0, 3.0),
        ("The quick brown fox jumps over the lazy dog", 1.0, 0.0, 24.0, 1.0),
        ("lll", 20.0, 12.0, 11.0, 40.0),
        ("fl", 48.0, 30.0, 32.0, 96.0),
        ("1.T", 20.0, 0.0, 24.0, 20.0),
        ("'J", 48.0, 0.0, 31.0, 48.0),
        ("Hello", 20.0, 11.0, 12.0, 100.0),
        ("Wa.", 20.0, 14.0, 16.0, 60.0),
        ("WWWWW", 20.0, 17.0, 18.0, 120.0),
        ("Hello ", 20.0, 25.0, 25.0, 40.0),
        ("The quick brown fox jumps over the lazy dog and keeps running", 14.0, 12.0, 12.0, 630.0),
        ("Ok lFe Eq&6Ty6aj   ", 13.0, 4.0, 10.0, 190.0),
        ("xKCRPX yAV pNEFr.LT/g!", 22.0, 23.0, 22.0, 330.0),
        ("IWaLTv(PsN xGPhff.T ,wIP.s'XToTe hh/qD.TWa BaAVAVToiNnLT ypu0llOYoF", 72.0, 431.0, 431.0, 432.0),
    ];
    for (text, size, frame, width, height) in client {
        assert_eq!(text_size(face, text, size, frame, 1.5), (width, height), "client {text:?} {size} {frame}");
    }
    let server = [
        ("Hello", 1.0, 0.0, 4.0, 1.0),
        ("Hello", 3.0, 0.0, 8.0, 3.0),
        ("The quick brown fox jumps over the lazy dog", 1.0, 0.0, 35.0, 1.0),
        ("lll", 20.0, 12.0, 11.0, 40.0),
        ("WWWWW", 20.0, 16.0, 18.0, 120.0),
        ("Hello ", 20.0, 10.0, 12.0, 100.0),
        ("  ", 14.0, 3.0, 6.0, 14.0),
    ];
    for (text, size, frame, width, height) in server {
        assert_eq!(text_size(face, text, size, frame, 1.0), (width, height), "server {text:?} {size} {frame}");
    }
}

/// Studio 0.751: GetTextBoundsAsync (parity-server/text_family_faces/2026-12-17-103609-ff0bdd and
/// parity/text_family_faces/2026-12-18-043846-a76a45). The pair spacing changes a server
/// width for both faces. On the client, the same Creepster string keeps its width.
#[test]
fn pair_adjustments_include_both_glyphs() {
    let family_text = "Hamburgevons 0123, AW To.ji!";
    let creepster = sized("Creepster", "Regular", "Normal");
    let marker = sized("PermanentMarker", "Regular", "Normal");
    assert_eq!(text_size(creepster, family_text, 20.0, 0.0, 1.0), (198.0, 20.0));
    assert_eq!(text_size(creepster, family_text, 20.0, 0.0, 1.5), (196.0, 20.0));
    assert_eq!(text_size(marker, family_text, 48.0, 0.0, 1.0), (499.0, 48.0));
    assert_eq!(text_size(marker, family_text, 48.0, 0.0, 1.5), (496.0, 48.0));
}

/// BuilderSans as a Studio 0.751 server measures it with GetTextSize, from the tables of data/builder-sans.json: each weight's
/// face at sizes 20 and 48 (recording parity-server/text_family_faces/2026-12-17-103609-ff0bdd), and Regular's ligatures, the kern
/// into the first letter and wrapping (parity-server/text_fit_faces/2026-12-17-142426-a9f251). `(text, size, frame, width, height)`.
#[test]
fn builder_sans_measures_as_a_studio_server_does() {
    let text = "Hamburgevons 0123, AW To.ji!";
    let faces = [
        ("Thin", 208.0, 486.0),
        ("Light", 213.0, 497.0),
        ("Regular", 222.0, 519.0),
        ("Medium", 227.0, 530.0),
        ("SemiBold", 232.0, 541.0),
        ("Bold", 237.0, 552.0),
        ("ExtraBold", 245.0, 573.0),
    ];
    for (weight, at20, at48) in faces {
        let face = sized("BuilderSans", weight, "Normal");
        assert_eq!(text_size(face, text, 20.0, 0.0, 1.0), (at20, 20.0), "{weight} 20");
        assert_eq!(text_size(face, text, 48.0, 0.0, 1.0), (at48, 48.0), "{weight} 48");
    }
    let face = sized("BuilderSans", "Regular", "Normal");
    let lines = [
        ("Hello", 3.0, 0.0, 7.0, 3.0),
        ("The quick brown fox jumps over the lazy dog", 3.0, 40.0, 38.0, 6.0),
        ("lll", 20.0, 12.0, 11.0, 20.0),
        ("fft", 48.0, 0.0, 41.0, 48.0),
        ("ttt", 20.0, 15.0, 12.0, 40.0),
        ("fl", 48.0, 30.0, 23.0, 48.0),
        (".T", 20.0, 0.0, 12.0, 20.0),
        ("a.T", 20.0, 0.0, 20.0, 20.0),
        ("a .T", 20.0, 0.0, 24.0, 20.0),
        (".T .T", 20.0, 0.0, 27.0, 20.0),
    ];
    for (text, size, frame, width, height) in lines {
        assert_eq!(text_size(face, text, size, frame, 1.0), (width, height), "{text:?} {size} {frame}");
    }
}

/// TextBounds of "Mg" and of a space in TextLabels of a Studio 0.751 play test's client at device scale 1.5, at the sizes of
/// [`SWEEP_SIZES`] (recording ui-text/size-sweep/2026-12-16-172529-b70639; the fonts-sizes board's labels, in twelve more faces,
/// are scored on the board itself). GothamMedium measures as Montserrat at weight 500. Pairs kern in
/// fredoka_one_measures_as_a_studio_client_and_server_do. `(Enum.Font, family file, weight, "Mg" bounds, " " bounds)`.
#[test]
fn labels_measure_as_a_studio_client_measures_them() {
    let labels: [Label; 3] = [
        ("SourceSans", "SourceSansPro", "Regular", [
            (2, 1), (3, 2), (6, 5), (7, 6), (8, 7), (9, 8), (10, 9), (11, 10), (12, 11), (13, 12), (14, 13), (15, 14), (16, 15),
            (16, 16), (17, 17), (18, 18), (19, 19), (20, 20), (22, 22), (24, 24), (26, 26), (28, 28), (30, 30), (32, 32),
            (36, 36), (40, 40), (44, 44), (48, 48), (56, 56), (64, 64), (72, 72), (80, 80), (89, 90), (99, 100),
        ], [
            (0, 1), (1, 2), (1, 5), (2, 6), (2, 7), (2, 8), (2, 9), (2, 10), (2, 11), (2, 12), (2, 13), (3, 14), (3, 15),
            (3, 16), (3, 17), (3, 18), (4, 19), (4, 20), (4, 22), (4, 24), (4, 26), (5, 28), (5, 30), (6, 32), (6, 36), (7, 40),
            (8, 44), (8, 48), (10, 56), (10, 64), (12, 72), (13, 80), (15, 90), (16, 100),
        ]),
        ("GothamMedium", "GothamSSm", "Medium", [
            (2, 1), (4, 2), (8, 5), (9, 6), (10, 7), (12, 8), (13, 9), (15, 10), (16, 11), (18, 12), (18, 13), (20, 14),
            (21, 15), (23, 16), (24, 17), (26, 18), (26, 19), (28, 20), (31, 22), (34, 24), (36, 26), (39, 28), (42, 30),
            (44, 32), (50, 36), (55, 40), (60, 44), (66, 48), (77, 56), (88, 64), (98, 72), (109, 80), (123, 90), (136, 100),
        ], [
            (0, 1), (1, 2), (2, 5), (2, 6), (2, 7), (2, 8), (2, 9), (3, 10), (3, 11), (3, 12), (3, 13), (4, 14), (4, 15),
            (4, 16), (4, 17), (4, 18), (4, 19), (5, 20), (6, 22), (6, 24), (6, 26), (6, 28), (7, 30), (8, 32), (8, 36), (9, 40),
            (10, 44), (11, 48), (13, 56), (14, 64), (16, 72), (18, 80), (20, 90), (22, 100),
        ]),
        ("RobotoMono", "RobotoMono", "Regular", [
            (2, 1), (3, 2), (5, 5), (6, 6), (7, 7), (8, 8), (9, 9), (10, 10), (10, 11), (12, 12), (12, 13), (14, 14), (14, 15),
            (16, 16), (16, 17), (17, 18), (18, 19), (19, 20), (21, 22), (23, 24), (24, 26), (26, 28), (28, 30), (30, 32),
            (34, 36), (38, 40), (41, 44), (44, 48), (52, 56), (59, 64), (66, 72), (74, 80), (83, 90), (92, 100),
        ], [
            (1, 1), (2, 2), (3, 5), (4, 6), (4, 7), (4, 8), (4, 9), (5, 10), (6, 11), (6, 12), (6, 13), (7, 14), (7, 15),
            (8, 16), (8, 17), (9, 18), (9, 19), (10, 20), (10, 22), (12, 24), (12, 26), (14, 28), (14, 30), (15, 32), (17, 36),
            (19, 40), (20, 44), (22, 48), (26, 56), (30, 64), (34, 72), (37, 80), (42, 90), (46, 100),
        ]),
    ];
    for (name, file, weight, mg, space) in labels {
        let face = sized(file, weight, "Normal");
        for ((size, mg), space) in SWEEP_SIZES.into_iter().zip(mg).zip(space) {
            let want = |(x, y): (i32, i32)| (f64::from(x), f64::from(y));
            assert_eq!(text_size(face, "Mg", size, 0.0, 1.5), want(mg), "{name} Mg at {size}");
            assert_eq!(text_size(face, " ", size, 0.0, 1.5), want(space), "{name} space at {size}");
        }
    }
}

/// A label row of [`labels_measure_as_a_studio_client_measures_them`]: Enum.Font, family file, weight, and the "Mg" and " "
/// bounds at each of [`SWEEP_SIZES`]
type Label = (&'static str, &'static str, &'static str, [(i32, i32); 34], [(i32, i32); 34]);

/// The TextSizes the ui-text size-sweep board measures at
const SWEEP_SIZES: [f64; 34] = [1.0, 2.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 32.0, 36.0, 40.0, 44.0, 48.0, 56.0, 64.0, 72.0, 80.0, 90.0, 100.0];

/// Every family file the Font datatype's reference lists is one a client has; a face its family lacks measures as the one a client
/// picks (SourceSansPro ExtraBold is its Bold though the family has Black). Recorded tables work without a Studio install.
/// An unknown family still raises "Temp read failed.".
#[test]
fn family_files_measure_with_the_faces_they_have() {
    for name in ["AccanthisADFStd", "BuilderSans", "FredokaOne", "Montserrat", "SourceSansPro", "Zekton", "Arial", "GothamSSm", "LegacyArial"] {
        assert!(family_file(&family(name)).is_some(), "{name}");
    }
    let bold = sized("SourceSansPro", "Bold", "Normal");
    assert_eq!(sized("SourceSansPro", "ExtraBold", "Normal"), bold);
    assert_ne!(sized("SourceSansPro", "Heavy", "Normal"), bold);
    assert_eq!(sized("FredokaOne", "Bold", "Italic"), sized("FredokaOne", "Regular", "Normal"));
    assert!(face_named(&family("BuilderSans"), "Regular", "Normal").exact);
    // the sample tools/parity/probes/text_family_faces.luau measures, at a scale of 1 (expected/server)
    for (name, weight, narrow, wide) in [
        ("AccanthisADFStd", "Regular", 224.0, 522.0),
        ("ComicNeueAngular", "Bold", 243.0, 567.0),
        ("Nunito", "Bold", 222.0, 519.0),
        ("PressStart2P", "Regular", 321.0, 748.0),
        ("RobotoCondensed", "Regular", 215.0, 502.0),
    ] {
        let face = face_named(&family(name), weight, "Normal");
        assert!(face.exact, "{name}");
        let table = face.sized.expect("a table");
        for (size, width) in [(20.0, narrow), (48.0, wide)] {
            assert_eq!(measure(table, "Hamburgevons 0123, AW To.ji!", size, f64::INFINITY, 1.0).0, width, "{name} {size}");
        }
    }
    for name in ["BuilderExtended", "Zekton", "Guru"] {
        let face = face_named(&family(name), "Regular", "Normal");
        assert!(face.exact, "{name}");
        assert_ne!(face.sized.unwrap().table, fonts().source_sans, "{name}");
    }
    assert_eq!(face_named(&family("NoSuchFamily"), "Regular", "Normal").sized.err(), Some("Temp read failed."));
    for weight in WEIGHTS {
        for style in ["Normal", "Italic"] {
            assert!(slot(weight, style).is_some());
            assert!(face_named(&family("Montserrat"), weight, style).exact, "Montserrat {weight} {style}");
            let mono = face_named(&family("BuilderMono"), weight, style);
            assert!(mono.exact, "BuilderMono {weight} {style}");
            assert_eq!(mono.sized.ok(), Some(sized("BuilderMono", "Regular", "Normal")));
            assert_eq!(mono.load, format!("{} {weight} {style}", family("BuilderMono")));
        }
    }
}

/// Checks every line `text_family_faces` recorded of `families` on each side, a client at a device scale of 1.5 and a server
/// ("Guru Thin Normal 20: <width> <height> | 48: <width> <height>"): the face it loads, which `load` gives by family, weight and
/// style, and its width at both sizes.
fn measures_as_recorded(families: &[&str], load: impl Fn(&str, &str, &str) -> &'static str) {
    for (recording, dpi) in [
        (include_str!("../../tools/parity/expected/text_family_faces.txt"), 1.5),
        (include_str!("../../tools/parity/expected/server/text_family_faces.txt"), 1.0),
    ] {
        let mut checked = 0;
        for line in recording.lines() {
            let words: Vec<&str> = line.split([' ', ':', '|']).filter(|word| !word.is_empty()).collect();
            let [name, weight, style, _, narrow, _, _, wide, _] = words[..] else { continue };
            if !families.contains(&name) {
                continue;
            }
            let face = face_named(&family(name), weight, style);
            assert!(face.exact, "{name}");
            assert_eq!(face.load, format!("{} {}", family(name), load(name, weight, style)));
            let table = face.sized.expect("a table");
            for (size, width) in [(20.0, narrow), (48.0, wide)] {
                let (measured, _) = text_size(table, "Hamburgevons 0123, AW To.ji!", size, 0.0, dpi);
                assert_eq!(measured.to_string(), width, "{name} {weight} {style} {size} at a device scale of {dpi}");
            }
            checked += 1;
        }
        assert_eq!(checked, families.len() * 18);
    }
}

/// Oswald and Indie Flower measure in every weight and style as Studio 0.751 measures them: Oswald's version 4.100 has the pair
/// adjustments Studio's widths show and later ones do not, and Indie Flower's version 1.001 is up to a pixel narrower than 2.000.
/// Neither has an Italic: one measures as the family's Regular, or its Bold from SemiBold up.
#[test]
fn oswald_and_indie_flower_measure_with_the_releases_roblox_uses() {
    measures_as_recorded(&["Oswald", "IndieFlower"], |name, weight, style| match (name, weight, style) {
        ("Oswald", "ExtraLight", "Normal") => "ExtraLight Normal",
        ("Oswald", "Light", "Normal") => "Light Normal",
        ("Oswald", "Medium", "Normal") => "Medium Normal",
        ("Oswald", "SemiBold", "Normal") => "SemiBold Normal",
        ("Oswald", "SemiBold" | "Bold" | "ExtraBold" | "Heavy", _) => "Bold Normal",
        _ => "Regular Normal",
    });
}

/// All 18 weight/style combinations per family, without local files or a network.
#[test]
fn recorded_faces_measure_without_an_install() {
    crate::player_scripts::tests::with_install(None, || {
        measures_as_recorded(&["BuilderExtended", "Guru", "HighwayGothic", "RomanAntique", "Zekton"], |family, weight, style| match (family, weight, style) {
            ("BuilderExtended", "Light", "Normal") => "Light Normal",
            ("BuilderExtended", "SemiBold", "Normal") => "SemiBold Normal",
            ("BuilderExtended", "ExtraBold", "Normal") => "ExtraBold Normal",
            ("BuilderExtended", "SemiBold" | "Bold" | "ExtraBold" | "Heavy", _) => "Bold Normal",
            _ => "Regular Normal",
        });
    });
}

/// Studio 0.751 at device scale 1.5 (family-widths/guru.txt and layout_verify_phrases).
/// Initial punctuation shapes apart from the first letter. The ii pair forms before fi and ffi.
#[test]
fn recorded_ligatures_respect_run_boundaries_and_order() {
    crate::player_scripts::tests::with_install(None, || {
        let face = sized("Guru", "Regular", "Normal");
        for (text, size, width) in [(".T", 51.0, 36.0), (".rr", 51.0, 44.0), ("~N", 51.0, 46.0), ("fiiii", 51.0, 37.0), ("ffiiii", 51.0, 48.0), ("fluffy file", 36.0, 104.0)] {
            assert_eq!(text_size(face, text, size, 0.0, 1.5).0, width, "{text}");
        }
    });
}

/// The families only a Studio install has font files of, read from this machine's install: the four with one old font file each
/// measure as the recordings have them, on a client at a device scale of 1.5 and on a server, and Builder Extended measures with
/// its files. Without an install there is nothing to read, and the test says so.
#[test]
fn a_studio_installs_own_files_measure_its_families() {
    let Some(root) = crate::player_scripts::install_with(&|name| std::env::var_os(name), std::env::consts::OS) else {
        eprintln!("skipped: no Roblox Studio install to read font files from");
        return;
    };
    crate::player_scripts::tests::with_install(Some(root), || {
        measures_as_recorded(&["Guru", "HighwayGothic", "RomanAntique", "Zekton"], |_, _, _| "Regular Normal");
        // The recorded fallback can give the same width. Verify which table won.
        for name in ["BuilderExtended", "Guru", "HighwayGothic", "RomanAntique", "Zekton"] {
            if let Some((_, super::installed::Source::File(_, table))) = super::installed::face(&family(name), "Regular", "Normal") {
                let chosen = sized(name, "Regular", "Normal");
                if let Some(local) = table.get().expect("tried the local file") {
                    assert_eq!(&chosen, local, "{name}");
                }
            }
        }
        for (weight, style, load) in [("Medium", "Normal", "Regular Normal"), ("SemiBold", "Normal", "SemiBold Normal"), ("Heavy", "Italic", "Bold Normal")] {
            let face = face_named(&family("BuilderExtended"), weight, style);
            assert!(face.exact, "{weight} {style}");
            assert_eq!(face.load, format!("{} {load}", family("BuilderExtended")));
        }
    });
}

/// What an install does not hold measures as without one: a font file that is not there or is no font, one outside the `content`
/// folder, an asset that did not download, and a family file that is missing.
#[test]
fn a_font_file_an_install_lacks_measures_as_without_an_install() {
    use super::installed::{Source, face};
    let recorded = crate::player_scripts::tests::with_install(None, || {
        ["Zekton", "Guru", "RomanAntique", "BuilderExtended", "HighwayGothic"].map(|name| (name, sized(name, "Regular", "Normal")))
    });
    let recorded = std::collections::HashMap::from(recorded);
    let root = crate::test_temp::Temp::new("font-install");
    let families = root.join("content/fonts/families");
    std::fs::create_dir_all(&families).unwrap();
    std::fs::write(root.join("content/fonts/Guru-Regular.otf"), "no font").unwrap();
    for (name, asset) in [
        ("Zekton", "rbxasset://fonts/zekton_rg.ttf"),
        ("Guru", "rbxasset://fonts/Guru-Regular.otf"),
        ("RomanAntique", "rbxasset://../fonts/RomanAntique.otf"),
        ("BuilderExtended", "rbxassetid://16658206024"),
    ] {
        std::fs::write(families.join(format!("{name}.json")), format!(r#"{{"name":"{name}","faces":[{{"name":"A","weight":400,"style":"normal","assetId":"{asset}"}}]}}"#)).unwrap();
    }
    crate::player_scripts::tests::with_install(Some(root.clone()), || {
        assert!(matches!(face(&family("Zekton"), "Bold", "Italic"), Some(("Regular Normal", Source::File(..)))));
        assert!(matches!(face(&family("Guru"), "Regular", "Normal"), Some(("Regular Normal", Source::File(..)))));
        assert!(matches!(face(&family("RomanAntique"), "Regular", "Normal"), Some(("Regular Normal", Source::Other))));
        assert!(matches!(face(&family("BuilderExtended"), "Regular", "Normal"), Some(("Regular Normal", Source::Asset(16658206024)))));
        assert!(face(&family("HighwayGothic"), "Regular", "Normal").is_none());
        assert!(face(&family("Roboto"), "Regular", "Normal").is_none());
        for name in ["Zekton", "Guru", "RomanAntique", "BuilderExtended", "HighwayGothic"] {
            let face = face_named(&family(name), "Regular", "Normal");
            assert!(face.exact, "{name}");
            assert_eq!(face.sized.ok(), Some(recorded[name]), "{name}");
        }
    });
}

/// A family file is found as a client reads the path on Windows (Studio 0.747): any case, `\` and `//` as `/`, `..` and the
/// spaces at the end; not with another scheme's case or without the scheme.
#[test]
fn family_files_are_read_as_a_client_reads_their_paths() {
    let roboto = family("Roboto");
    for named in [
        "rbxasset://fonts/families/roboto.json",
        "rbxasset://fonts/families/Roboto.json ",
        "rbxasset://fonts/families/../families/Roboto.json",
        "rbxasset://fonts//families/Roboto.json",
        "rbxasset://fonts\\families\\Roboto.json",
    ] {
        assert_eq!(family_file(named).map(|(path, _)| path), Some(roboto.as_str()), "{named}");
    }
    for named in ["RBXASSET://fonts/families/Roboto.json", "Roboto", "fonts/families/Roboto.json"] {
        assert!(family_file(named).is_none(), "{named}");
    }
}

/// A family's content id read as a client reads it (Studio 0.747, 2026-12-03): the family an asset's loads are of, an id
/// that is no asset (its load fails), a cloud id r-engine does not read as a family, and a text read as a family file's path.
#[test]
fn cloud_family_ids_are_read_as_a_client_reads_them() {
    let asset = |named: &str| match cloud_id(named) {
        Some(CloudId::Asset(load)) => Some(load),
        _ => None,
    };
    assert_eq!(asset("rbxassetid://12187607287"), Some("rbxassetid://12187607287".into()));
    assert_eq!(asset("rbxassetid:// +12187607287 "), Some("rbxassetid://+12187607287".into()));
    assert_eq!(asset("https://www.roblox.com/asset/?id=12187607287"), Some("rbxassetid://12187607287".into()));
    assert!(matches!(cloud_id("rbxassetid://0"), Some(CloudId::NotFound(_))));
    assert!(matches!(cloud_id("rbxassetid://abc"), Some(CloudId::NotFound(_))));
    assert!(matches!(cloud_id("rbxthumb://type=Asset&id=1"), Some(CloudId::Unread)));
    assert!(cloud_id("rbxasset://fonts/families/Roboto.json").is_none());
    assert!(cloud_id("RBXASSETID://12187607287").is_none());
    // (a cloud family has no font file here: SourceSans, not exact)
    let face = face_named("rbxassetid://12187607287", "Bold", "Normal");
    assert!(!face.exact);
    assert_eq!(face.load, "rbxassetid://12187607287 Bold Normal");
    // (a cloud family whose faces a recording lists loads the face it picks for one it lacks: PT Serif's)
    let load = |weight: &str, style: &str| face_named("rbxassetid://12187606624", weight, style).load;
    assert_eq!(load("Thin", "Normal"), "rbxassetid://12187606624 Regular Normal");
    assert_eq!(load("Medium", "Normal"), "rbxassetid://12187606624 Regular Normal");
    assert_eq!(load("SemiBold", "Normal"), "rbxassetid://12187606624 Bold Normal");
    assert_eq!(load("ExtraBold", "Normal"), "rbxassetid://12187606624 Bold Normal");
    assert_eq!(load("SemiBold", "Italic"), "rbxassetid://12187606624 Bold Italic");
    assert_eq!(load("Light", "Italic"), "rbxassetid://12187606624 Regular Italic");
}

/// A cloud family's FontFamily file (the shape Roblox's font catalogue serves: Poppins, asset 11702779409, read 2026-12-18) gives
/// each face's weight and style as a client names them and its asset id, and a family's load text its asset id.
#[test]
fn cloud_family_files_name_their_faces() {
    let json = br#"{"name": "Poppins", "faces": [
        {"name": "Thin", "weight": 100, "style": "normal", "assetId": "rbxassetid://11598354471"},
        {"name": "Semi Bold Italic", "weight": 600, "style": "italic", "assetId": "rbxassetid://11598355070"},
        {"name": "Bold", "weight": 700, "style": "normal", "assetId": "rbxassetid://11598353394"},
        {"name": "No id", "weight": 400, "style": "normal"}
    ]}"#;
    let faces = super::cloud::family_faces(json).unwrap();
    assert_eq!(faces, vec![("Thin Normal".to_string(), 11598354471), ("SemiBold Italic".to_string(), 11598355070), ("Bold Normal".to_string(), 11598353394)]);
    assert!(super::cloud::family_faces(b"{}").is_err());
    assert!(super::cloud::family_faces(b"not json").is_err());
    assert_eq!(super::cloud::family_id("rbxassetid://11702779409"), Some(11702779409));
    assert_eq!(super::cloud::family_id("rbxassetid://+11702779409&version=1"), Some(11702779409));
    assert_eq!(super::cloud::family_id("rbxassetid://0"), None);
    assert_eq!(super::cloud::family_id("rbxasset://fonts/families/Roboto.json"), None);
}
