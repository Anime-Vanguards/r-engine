//! What the keys do beyond the paths the snapshots draw: where a pick lands, what a view keeps, what a search says.

use crate::common::Temp;
use crate::fixture::*;
use crate::issues::{cost_profile, edit_json};
use crate::views::edited;
use r_engine_profile_view::{
    app::{App, Focus, View},
    cli,
    metric::Metric,
    ui::timeline,
};

const COLS: u16 = 120;
const ROWS: u16 = 40;

/// The line of a screen that shows the selected row
fn selected(text: &str) -> &str {
    text.lines().find(|line| line.starts_with("│ ▌")).unwrap_or_else(|| panic!("nothing selected:\n{text}"))
}

/// The full cells of the bar in the first row that names `site`
fn bar(text: &str, site: &str) -> usize {
    text.lines().find(|line| line.contains(site)).unwrap_or_else(|| panic!("no {site}:\n{text}")).matches('█').count()
}

fn named(app: &App, name: &str) -> u32 {
    app.profile().funcs.iter().position(|f| f.name == name).unwrap() as u32
}

/// Whatever a table is sorted by, its bars are shares of the largest one
#[test]
fn bars_are_shares_of_the_largest_in_every_order() {
    let temp = Temp::new("keys-bars");
    let dir = edited(&temp, "run", Shape::BEFORE, |json| {
        // rank: 100 misses in 100 lookups, against layout's 5,000 in 6,000
        let site = json["luau_caches"]["sites"].as_array_mut().unwrap().iter_mut().find(|site| site["line"] == 21).unwrap();
        site["hits"] = 0.into();
        site["misses"] = 100.into();
        site["other"] = 0.into();
    });
    // by object size the engine's three thread stacks come first, with 0.1% of the bytes rank allocated
    let text = screen(&mut open(&[&dir]), "5 s s s", COLS, ROWS);
    assert!(selected(&text).contains("(engine)"), "{text}");
    assert_eq!((bar(&text, "(engine)"), bar(&text, "rank  Main:21 ")), (0, 14), "{text}");
    // by miss rate rank comes first, with 2% of layout's misses
    let text = screen(&mut open(&[&dir]), "8 s", COLS, ROWS);
    assert!(selected(&text).contains("rank  Main:21"), "{text}");
    assert!(bar(&text, "rank  Main:21") == 0 && bar(&text, "layout  Main:31") > 0, "{text}");
}

/// A site whose line the profile did not keep opens its function's first line, and a stack names it without a line
#[test]
fn a_site_without_a_line_opens_its_function() {
    let temp = Temp::new("keys-no-line");
    let dir = edited(&temp, "run", Shape::BEFORE, |json| {
        json["alloc"]["by_stack"].as_array_mut().unwrap().push(parse_json(r#"{"frames": [[4, -1], [1, 10]], "type": "table", "bytes": 8.0, "count": 1.0}"#));
    });
    let mut app = open(&[&dir]);
    let text = screen(&mut app, "5 end", COLS, ROWS);
    assert!(selected(&text).contains("(no line)") && !text.contains(":-1"), "{text}");
    let text = screen(&mut app, "enter", COLS, ROWS);
    assert_eq!((app.view, app.source.line), (View::Source, 30), "{text}");
    assert!(selected(&text).contains("local function layout(records)"), "{text}");
}

/// Enter on a site shows its line though Source was left listing the lines that ran, by heat
#[test]
fn a_pick_shows_its_line_after_source_was_left_by_heat() {
    let temp = Temp::new("keys-by-heat");
    let dir = edited(&temp, "run", Shape::BEFORE, |json| {
        // line 33 has a site and no work: not among the lines by heat
        json["alloc"]["by_stack"].as_array_mut().unwrap().push(parse_json(r#"{"frames": [[4, 33], [1, 10]], "type": "table", "bytes": 8.0, "count": 1.0}"#));
    });
    let text = screen(&mut open(&[&dir]), "4 s 5 end enter", COLS, ROWS);
    assert!(selected(&text).contains("item.Position = position"), "{text}");
}

/// Source goes to the function picked in another view, on its hottest line
#[test]
fn source_follows_a_function_picked_elsewhere() {
    let temp = Temp::new("keys-follow");
    let dir = write_profile(&temp.path().join("run"), Shape::BEFORE);
    let mut app = open(&[&dir]);
    screen(&mut app, "4 end", COLS, ROWS);
    let text = screen(&mut app, "3 /rank 4", COLS, ROWS);
    assert_eq!(app.focus.map(|focus| focus.func), Some(named(&app, "rank")));
    assert!(selected(&text).contains("for _, item in items"), "{text}");
}

/// Without the source file the listing is the lines that ran with gaps between: it opens on the hottest one, and the keys
/// pass the gaps
#[test]
fn a_listing_with_gaps_selects_only_lines() {
    let temp = Temp::new("keys-gaps");
    let dir = write_profile(&temp.path().join("run"), Shape::BEFORE);
    std::fs::remove_file(dir.join("Main.luau")).unwrap();
    let mut app = open(&[&dir]);
    let text = screen(&mut app, "4", COLS, ROWS);
    assert!(selected(&text).contains(" 22 "), "{text}");
    screen(&mut app, "home", COLS, ROWS);
    let mut lines = vec![app.source.line];
    while lines.len() < 60 {
        screen(&mut app, "down", COLS, ROWS);
        if lines.last() == Some(&app.source.line) {
            break;
        }
        lines.push(app.source.line);
    }
    assert!(lines.windows(2).all(|pair| pair[0] < pair[1]) && lines[0] > 0 && [5, 11, 12, 21, 22, 31, 32].iter().all(|line| lines.contains(line)), "{lines:?}");
    for &line in lines.iter().rev().skip(1) {
        screen(&mut app, "up", COLS, ROWS);
        assert_eq!(app.source.line, line, "{lines:?}");
    }
}

/// A search in Calls goes through the functions that match, hottest first; `n` on the only one stays, with nothing added
/// for esc to go back through
#[test]
fn a_search_in_calls_goes_through_every_match() {
    let temp = Temp::new("keys-calls-find");
    let dir = write_profile(&temp.path().join("run"), Shape::BEFORE);
    let mut app = open(&[&dir]);
    let mut visited = Vec::new();
    for keys in ["3 /main:", "n", "n", "N"] {
        screen(&mut app, keys, COLS, ROWS);
        visited.push(app.focus.unwrap().func);
    }
    assert!(visited[0] != visited[1] && visited[1] != visited[2] && visited[0] != visited[2], "{visited:?}");
    assert_eq!(visited[3], visited[1]);

    let mut app = open(&[&dir]);
    screen(&mut app, "3 /rank", COLS, ROWS);
    let before = app.calls.history.clone();
    screen(&mut app, "n n", COLS, ROWS);
    assert_eq!(app.focus.map(|focus| focus.func), Some(named(&app, "rank")));
    assert_eq!(app.calls.history, before);
}

/// A phase picked in the Flame stays picked, and a narrow function picked again elsewhere zooms no further
#[test]
fn the_flame_keeps_the_phase_and_the_zoom_it_shows() {
    let temp = Temp::new("keys-flame");
    let dir = write_profile(&temp.path().join("run"), Shape::BEFORE);
    let mut app = open(&[&dir]);
    screen(&mut app, "2", COLS, ROWS);
    let phase = app.flame.selected;
    screen(&mut app, "down", COLS, ROWS);
    assert_ne!(app.flame.selected, phase);
    screen(&mut app, "up", COLS, ROWS);
    assert_eq!(app.flame.selected, phase);

    let mut app = open(&[&dir]);
    app.view = View::Flame;
    let mut zooms = Vec::new();
    for name in ["helper", "rank", "helper", "rank", "helper"] {
        app.focus = Some(Focus { func: named(&app, name), line: None });
        screen(&mut app, "", COLS, ROWS);
        zooms.push(app.flame.zoom.len());
    }
    assert!(zooms[0] > 0 && zooms.iter().all(|&depth| depth == zooms[0]), "{zooms:?}");
}

/// `y` in the Timeline copies the frame it shows selected: the worst one before a key moves it
#[test]
fn the_timeline_copies_the_frame_it_shows() {
    let temp = Temp::new("keys-copy");
    let dir = write_profile(&temp.path().join("run"), Shape::BEFORE);
    let mut app = open(&[&dir]);
    screen(&mut app, "7", COLS, ROWS);
    assert_eq!(timeline::copy(&app).as_deref(), Some("frame 60"));
    screen(&mut app, "left", COLS, ROWS);
    assert_eq!(timeline::copy(&app).as_deref(), Some("frame 59"));
}

/// A view with nothing to search says so, not that nothing matched
#[test]
fn a_view_without_a_search_says_so() {
    let temp = Temp::new("keys-no-find");
    let dir = write_profile(&temp.path().join("run"), Shape::BEFORE);
    let mut app = open(&[&dir]);
    screen(&mut app, "6 /Items", COLS, ROWS);
    assert_eq!(app.status, "no search in Heap");
}

/// `render --metric` takes a comparison's own metrics; views the input lacks are refused before the first is written
#[test]
fn render_takes_a_comparisons_metrics_and_checks_every_view_first() {
    let temp = Temp::new("keys-render");
    let compare = write_comparison(&temp.path().join("compare"));
    let render = |args: &[&str]| {
        let args: Vec<String> = [compare.to_str().unwrap()].iter().chain(args).map(|arg| arg.to_string()).collect();
        cli::render("r-engine profile", &args)
    };
    let out = temp.path().join("rehashes.txt");
    assert_eq!(render(&["--metric", "rehashes", "--out", out.to_str().unwrap()]), 0);
    assert!(out.exists());
    assert_eq!(render(&["--metric", "nope", "--out", temp.path().join("nope.txt").to_str().unwrap()]), 2);

    // the comparison without its runs' profiles has no Overview
    edit_json(&compare.join("compare.json"), |json| {
        for run in json["runs"].as_array_mut().unwrap() {
            run["profile"] = serde_json::Value::Null;
        }
    });
    let folder = temp.path().join("views");
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(render(&["--view", "compare,overview", "--out", folder.to_str().unwrap()]), 2);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}

/// Two functions of one name in a module are one row of a diff, with both's opcodes whichever the profile lists first: the
/// same path with other cold charges is a change of price only
#[test]
fn functions_of_one_name_add_up_their_opcodes_in_any_order() {
    let temp = Temp::new("keys-same-name");
    let write = |name: &str, first: f64, swapped: bool| {
        let dir = cost_profile(&temp.path().join(name), &[("Build", vec![first / 10.0; 10]), ("Build", vec![0.2; 10])]);
        edit_json(&dir.join("profile.json"), |json| {
            let functions = json["functions"].as_array_mut().unwrap();
            for (function, cold) in functions.iter_mut().zip([first - 1.0, 0.0]) {
                function["self"]["cold_work_ms"] = cold.into();
                function["phases"]["steady"]["cold_work_ms"] = cold.into();
            }
            if swapped {
                functions.reverse();
            }
            json["lines"] = parse_json(
                r#"[
                    {"function": 0, "line": 1, "insns": 100, "work_ms": 1.0, "ops": {"ADD": 100}},
                    {"function": 1, "line": 2, "insns": 200, "work_ms": 2.0, "ops": {"MUL": 200}}
                ]"#,
            );
        });
        dir
    };
    let pairs = r_engine_profile_view::diff::functions(&open(&[&write("before", 1.0, false), &write("after", 3.0, true)]), Metric::Work);
    assert_eq!(pairs.len(), 1, "{pairs:#?}");
    assert!((pairs[0].after - pairs[0].before - 2.0).abs() < 1e-9 && pairs[0].price_only, "{pairs:#?}");
}
