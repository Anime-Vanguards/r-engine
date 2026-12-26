use super::*;

#[test]
fn nested_scopes_record_depth_and_order() {
    let _recording = recording();
    register_thread("test-lane");
    let start = now();
    {
        let _outer = scope("outer");
        let _inner = scope_detail("inner", 7);
    }
    let lane = window(start, now() + 1).into_iter().find(|lane| lane.name == "test-lane").unwrap();
    let names: Vec<_> = lane.events.iter().map(|e| (e.name, e.depth, e.detail)).collect();
    assert_eq!(names, [("inner", 1, 7), ("outer", 0, 0)]);
    assert!(lane.events[1].start <= lane.events[0].start && lane.events[0].end <= lane.events[1].end);
    assert_eq!(intern("Script x"), intern(&String::from("Script x")));
}

/// The logs of threads that have ended are kept for the last few alone, a running thread's whatever its age, and clearing keeps
/// none of the ended ones.
#[test]
fn ended_threads_keep_the_last_logs() {
    let _recording = recording();
    register_thread("kept while it runs");
    drop(scope("early"));
    let lanes = || window(0, now() + 1).into_iter().filter(|lane| !lane.events.is_empty()).map(|lane| lane.name).filter(|name| name.starts_with("kept while") || name.starts_with("ended ")).collect::<Vec<_>>();
    for index in 0..3 * ENDED_THREADS {
        let log = std::thread::spawn(move || {
            register_thread(&format!("ended {index}"));
            drop(scope("late"));
        });
        log.join().unwrap();
    }
    let kept = lanes();
    // (tests beside this one may register threads of theirs meanwhile, which end too)
    assert!(kept[0] == "kept while it runs" && kept.len() <= 2 + ENDED_THREADS, "{kept:?}");
    assert!(kept.len() == 1 || kept.last().unwrap() == &format!("ended {}", 3 * ENDED_THREADS - 1), "{kept:?}");
    clear();
    assert!(lanes().is_empty(), "{:?}", lanes());
    drop(scope("again"));
    assert_eq!(lanes(), ["kept while it runs"]);
}
