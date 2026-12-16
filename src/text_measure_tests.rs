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
/// sizes 1-3, ligatures, the marks before the first letter, words wider than the frame, trailing spaces and long random lines.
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

/// The ui-text board's sample text (its A and V a kerned pair)
const SAMPLE: &str = "Hamburgevons 0123, A\u{56}.ji!";

/// TextBounds of [`SAMPLE`] in TextLabels of a Studio 0.751 play test's client at device scale 1.5, sizes 8, 14,
/// 20, 32 and 48 (recording ui-text/fonts-sizes/2026-12-16-172527-9cb7a9). Gotham measures as Montserrat, Arial as Arimo, and
/// Legacy as Arimo at 1.5 times the size. `(Enum.Font, family file, weight, bounds by size)`.
#[test]
fn labels_measure_as_a_studio_client_measures_them() {
    let labels = [
        ("SourceSans", "SourceSansPro", "Regular", [(76.0, 8.0), (129.0, 14.0), (182.0, 20.0), (288.0, 32.0), (428.0, 48.0)]),
        ("SourceSansBold", "SourceSansPro", "Bold", [(82.0, 8.0), (138.0, 14.0), (194.0, 20.0), (306.0, 32.0), (456.0, 48.0)]),
        ("SourceSansLight", "SourceSansPro", "Light", [(74.0, 8.0), (124.0, 14.0), (175.0, 20.0), (277.0, 32.0), (412.0, 48.0)]),
        ("Gotham", "GothamSSm", "Regular", [(93.0, 8.0), (158.0, 14.0), (222.0, 20.0), (350.0, 32.0), (522.0, 48.0)]),
        ("GothamBlack", "GothamSSm", "Heavy", [(102.0, 8.0), (172.0, 14.0), (242.0, 20.0), (383.0, 32.0), (570.0, 48.0)]),
        ("Arial", "Arial", "Regular", [(90.0, 8.0), (153.0, 14.0), (215.0, 20.0), (340.0, 32.0), (506.0, 48.0)]),
        ("Legacy", "LegacyArial", "Regular", [(132.0, 12.0), (222.0, 21.0), (319.0, 30.0), (506.0, 48.0), (756.0, 72.0)]),
        ("FredokaOne", "FredokaOne", "Regular", [(90.0, 8.0), (151.0, 14.0), (213.0, 20.0), (336.0, 32.0), (501.0, 48.0)]),
        ("RobotoMono", "RobotoMono", "Regular", [(99.0, 8.0), (167.0, 14.0), (236.0, 20.0), (372.0, 32.0), (554.0, 48.0)]),
        ("Roboto", "Roboto", "Regular", [(88.0, 8.0), (148.0, 14.0), (209.0, 20.0), (330.0, 32.0), (492.0, 48.0)]),
        ("Oswald", "Oswald", "Regular", [(57.0, 8.0), (96.0, 14.0), (136.0, 20.0), (214.0, 32.0), (318.0, 48.0)]),
        ("Nunito", "Nunito", "Regular", [(78.0, 8.0), (132.0, 14.0), (186.0, 20.0), (293.0, 32.0), (437.0, 48.0)]),
    ];
    for (name, file, weight, bounds) in labels {
        let face = sized(file, weight, "Normal");
        for (size, expected) in [8.0, 14.0, 20.0, 32.0, 48.0].into_iter().zip(bounds) {
            assert_eq!(text_size(face, SAMPLE, size, 0.0, 1.5), expected, "{name} at {size}");
        }
    }
}

/// Every family file the Font datatype's reference lists is one a client has; a face its family lacks measures as the one a client
/// picks (SourceSansPro ExtraBold is its Bold though the family has Black); a family with no open font file to read measures as
/// SourceSans and says so (not exact); a family that is no file raises "Temp read failed.".
#[test]
fn family_files_measure_with_the_faces_they_have() {
    for name in ["AccanthisADFStd", "BuilderSans", "FredokaOne", "Montserrat", "SourceSansPro", "Zekton", "Arial", "GothamSSm", "LegacyArial"] {
        assert!(family_file(&family(name)).is_some(), "{name}");
    }
    let bold = sized("SourceSansPro", "Bold", "Normal");
    assert_eq!(sized("SourceSansPro", "ExtraBold", "Normal"), bold);
    assert_ne!(sized("SourceSansPro", "Heavy", "Normal"), bold);
    assert_eq!(sized("FredokaOne", "Bold", "Italic"), sized("FredokaOne", "Regular", "Normal"));
    for name in ["BuilderSans", "Zekton", "Guru"] {
        let face = face_named(&family(name), "Regular", "Normal");
        assert!(!face.exact, "{name}");
        assert_eq!(face.sized.ok(), Some(Sized { table: fonts().source_sans, size: 1.0 }), "{name}");
    }
    assert_eq!(face_named(&family("NoSuchFamily"), "Regular", "Normal").sized.err(), Some("Temp read failed."));
    for weight in WEIGHTS {
        for style in ["Normal", "Italic"] {
            assert!(slot(weight, style).is_some());
            assert!(face_named(&family("Montserrat"), weight, style).exact, "Montserrat {weight} {style}");
        }
    }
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
}
