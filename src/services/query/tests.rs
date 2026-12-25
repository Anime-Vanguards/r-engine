#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::services::query::ClassFilterInWorld as _;
use super::*;

fn parse(text: &str) -> Vec<Selector> {
    parse_list(text.as_bytes()).unwrap()
}

fn error(text: &str) -> String {
    parse_list(text.as_bytes()).err().unwrap()
}

/// The grammar and the messages Studio gave (an empty test place, 2026-10-23, a handler_order probe).
#[test]
fn parses_selectors_as_studio_does() {
    let list = parse("Frame#Main>.Tagged[Visible = true], TextLabel:not(#Skip)");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].steps.len(), 2);
    assert_eq!(list[0].steps[0].compound.classes.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Frame"]);
    assert_eq!(list[0].steps[0].compound.names, ["Main"]);
    assert!(list[0].steps[1].child_only);
    assert_eq!(list[0].steps[1].compound.tags, ["Tagged"]);
    assert_eq!(list[0].steps[1].compound.properties, vec![("Visible".to_string(), false, Some("true".to_string()))]);
    assert_eq!(list[1].steps[0].compound.not.len(), 1);
    // spaces never make a step: "Model > Part" is a child step, "Part Part" one step with two classes
    assert!(parse("A > B")[0].steps[1].child_only && parse("A  >  B")[0].steps[1].child_only && !parse("A >> B")[0].steps[1].child_only);
    assert_eq!(parse("Part Part")[0].steps.len(), 1);
    assert_eq!(parse("Model :has(> Part)")[0].steps[0].compound.has.len(), 1);
    assert!(parse("").is_empty() && parse("  ").is_empty());
    for (text, message) in [
        ("*", "Expected at least one filter"),
        (",Part", "Expected at least one filter"),
        ("Part,,Part", "Expected at least one filter"),
        ("Part >", "Expected at least one filter"),
        ("Part >> >> Part", "Expected at least one filter"),
        ("Part,", "Expected at least one combinator or a filter"),
        ("Part:not(", "Expected at least one combinator or a filter"),
        ("Part:not()", "Expected at least one filter"),
        ("#", "Expected identifier for a name"),
        (".", "Expected identifier for a tag name"),
        (":", "Expected identifier for a pseudo-class name"),
        ("Part:bad(1)", "Pseudo-class 'bad' filter is not supported"),
        ("Part[", "Expected identifier for a property name"),
        ("[Anchored]", "comparison operator expected after property name"),
        ("Part[Anchored ~= true]", "comparison operator expected after property name"),
        ("Part[Anchored == false]", "Expected a property value"),
        ("Part[Name='P']", "Expected a property value"),
        ("Part[Anchored = false", "Expected ']' to complete a property filter"),
        ("Part)", "Unexpected trailing character: ')'"),
    ] {
        assert_eq!(error(text), message, "{text}");
    }
}

/// `text` in `levels` lists, each in the next
fn nested(levels: usize, text: &str) -> String {
    format!("{}{text}{}", "Part:not(".repeat(levels), ")".repeat(levels))
}

/// A selector of `steps` steps
fn steps(steps: usize) -> String {
    format!("Part{}", " > Part".repeat(steps - 1))
}

#[test]
fn a_selector_nests_at_most_64_lists() {
    let refused = "A selector may nest at most 64 :not() and :has() lists";
    assert_eq!(parse(&nested(MAX_NESTED, "Part")).len(), 1);
    assert_eq!(parse(&format!("{}Part{}", ":has(> Part:not(".repeat(MAX_NESTED / 2), ")".repeat(MAX_NESTED))).len(), 1);
    for levels in [MAX_NESTED + 1, 300_000] {
        assert_eq!(error(&nested(levels, "Part")), refused);
        // (never closed, and of :has() lists)
        assert_eq!(error(&"Part:not(".repeat(levels)), refused);
        assert_eq!(error(&":has(>".repeat(levels)), refused);
        assert_eq!(parse_collection(nested(levels, "Part").as_bytes()).unwrap_err(), refused);
    }
    // (lists beside each other, and in the selectors of a list, are not nested)
    assert_eq!(parse(&"Part:not(#A)".repeat(300))[0].steps.len(), 1);
    assert_eq!(parse(&vec![nested(MAX_NESTED, "Part"); 3].join(", ")).len(), 3);
}

#[test]
fn a_selector_has_at_most_256_steps() {
    let refused = "A selector may have at most 256 steps";
    assert_eq!(parse(&steps(MAX_STEPS))[0].steps.len(), MAX_STEPS);
    for count in [MAX_STEPS + 1, 300_000] {
        assert_eq!(error(&steps(count)), refused);
        assert_eq!(parse_collection(steps(count).as_bytes()).unwrap_err(), refused);
    }
    // a nested list's steps count from the step it is in to the last, the longest of a list's selectors alone
    let inner = steps(200);
    let reach = |text: &str| parse(text)[0].reach;
    assert_eq!(reach(&format!("Part:has({inner}, {inner})")), 201);
    assert_eq!(reach(&format!("Part:not({inner}) > {}", steps(55))), 256);
    assert_eq!(reach(&format!("{} > Part:not({inner})", steps(255))), 256);
    assert_eq!(error(&format!("Part:not({inner}) > {}", steps(56))), refused);
    assert_eq!(error(&nested(2, &steps(255))), refused);
    // (the selectors of a list each have their own)
    assert_eq!(parse(&vec![steps(MAX_STEPS); 3].join(", ")).len(), 3);
}

fn add(engine: &Engine, class: &str, parent: Option<InstanceId>) -> InstanceId {
    let (hooks, mut state) = (engine.hooks.borrow(), engine.state.borrow_mut());
    let id = crate::instance::create_named(&mut state, &engine.reflection, engine.reflection.class_id(class).unwrap(), class);
    if parent.is_some() {
        crate::instance::set_parent(&mut state, &engine.reflection, &hooks, id, parent).unwrap();
    }
    id
}

fn take_lookups() -> u64 {
    CLASS_LOOKUPS.with(|n| n.replace(0))
}

/// Class filters cache once per reflection (including misses) across queries, `may_match`, `matches`, and reentrancy,
/// while the work clock reuses selector 0's walk count unless a property/attribute filter can mutate the tree.
#[test]
fn caches_class_lookups_reentrancy_and_work_clock() {
    let lua = Lua::new();
    let engine = Engine::new(crate::Options { mode: "play".into(), ..crate::Options::default() }).expect("engine");
    crate::lua::start(&lua, &engine).expect("start");
    crate::lua::modules::interpret_all(&lua, &engine);
    crate::scheduler::step(&lua, &engine, Some(1.0 / 60.0)).unwrap();

    let root_id = add(&engine, "Folder", None);
    let (mut part, mut decal) = (root_id, root_id);
    for _ in 0..10 {
        let model = add(&engine, "Model", Some(root_id));
        part = add(&engine, "Part", Some(model));
        add(&engine, "Folder", Some(model));
        decal = add(&engine, "Decal", Some(model));
    }
    let root = instance_value(&lua, &engine, root_id).unwrap();
    let run_q: LuaFunction = lua.load("return function(r, s) return #r:QueryDescendants(s) end").eval().unwrap();
    let count = |s: &str| run_q.call::<usize>((root.clone(), s)).unwrap();

    take_lookups();
    assert_eq!((count("Part, Model"), take_lookups()), (20, 2));
    assert_eq!((count("Part, Model"), take_lookups()), (20, 0));
    assert_eq!((count("NotAClass"), take_lookups()), (0, 1));
    assert_eq!((count("NotAClass"), take_lookups()), (0, 0));

    let list = parse_collection(b"Part, NotAClass").unwrap();
    assert_eq!((may_match(&engine.state.borrow(), &engine.reflection, decal, &list), take_lookups()), (false, 2));
    assert!(may_match(&engine.state.borrow(), &engine.reflection, part, &list));
    assert!(matches(&lua, &engine, part, &list, root_id).unwrap());
    assert!(!matches(&lua, &engine, decal, &list, root_id).unwrap());
    assert_eq!(take_lookups(), 0);

    let clock_root = add(&engine, "Folder", None);
    let before = add(&engine, "Part", Some(clock_root));
    let outer = add(&engine, "Model", Some(clock_root));
    let host = add(&engine, "Folder", Some(outer));
    let reentered = Rc::new(std::cell::Cell::new(false));
    let mutate = Rc::new(std::cell::Cell::new(false));
    let (re_cb, mut_cb, root_cb, run_cb) = (reentered.clone(), mutate.clone(), root.clone(), run_q.clone());
    let folder = engine.reflection.class_id("Folder").unwrap();
    engine.behaviors.borrow_mut().add_getter(folder, crate::K::Archivable as crate::NameId, crate::services::getter(move |_, engine, id| {
        if id == host {
            if mut_cb.replace(false) {
                let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
                for _ in 0..50 {
                    add(engine, "Part", Some(before));
                }
            }
        } else if !re_cb.replace(true) {
            assert_eq!(run_cb.call::<usize>((root_cb.clone(), "Folder[Archivable = true]")).unwrap(), 10);
        }
        Ok(LuaValue::Boolean(true))
    }));
    engine.clear_member_cache();
    assert_eq!((count("Folder[Archivable = true]"), reentered.get(), take_lookups()), (10, true, 1));

    let _keep = (lua.create_string("Archivable").unwrap(), instance_value(&lua, &engine, outer).unwrap());
    let clock = instance_value(&lua, &engine, clock_root).unwrap();
    let measure = |sel: &LuaString, expected: usize| -> f64 {
        let t0 = engine.state.borrow().sched.work_total();
        assert_eq!(run_q.call::<usize>((clock.clone(), sel.clone())).unwrap(), expected);
        engine.state.borrow().sched.work_total() - t0
    };
    assert!(Query::parse("[$Flag]").unwrap().has_properties && !Query::parse("Part").unwrap().has_properties);
    let sel = lua.create_string("Model:not(:has(> Folder[Archivable = false]))").unwrap();
    measure(&sel, 1);
    let work_before = measure(&sel, 1);
    mutate.set(true);
    let work_lazy = measure(&sel, 1);
    let work_after = measure(&sel, 1);
    assert!(!mutate.get() && engine.state.borrow().dom.at(before).children.len() == 50);
    assert!(((work_lazy - work_before) - 50.0 * crate::cost::QUERIED).abs() < 1e-9);
    assert!((work_lazy - work_after).abs() < 1e-9);

    let (empty, unknown) = (lua.create_string("").unwrap(), lua.create_string("NotAClass").unwrap());
    measure(&empty, 0);
    measure(&unknown, 0);
    let (c_empty, c_unknown) = (measure(&empty, 0), measure(&unknown, 0));
    assert!(c_unknown >= 53.0 * crate::cost::QUERIED && (c_unknown - c_empty).abs() < 1e-9);
}

/// Reusing one `Query` across distinct `Reflection`s pins the first reflection and falls back cleanly for others.
#[test]
fn reusing_query_across_reflections_preserves_custom_and_shifted_classes() {
    let dump = br#"{"version":"custom","enums":[],"classes":[
            {"name":"CustomWidget","superclass":"Instance","serialized":true,"properties":[]},
            {"name":"CustomChild","superclass":"CustomWidget","serialized":true,"properties":[]},
            {"name":"BasePart","superclass":"Instance","serialized":false,"properties":[]},
            {"name":"Part","superclass":"BasePart","serialized":true,"properties":[]}
        ]}"#;
    let stock = Engine::new(crate::Options::default()).unwrap();
    let mut custom = Engine::new(crate::Options::default()).unwrap();
    Rc::get_mut(&mut custom).unwrap().reflection = std::sync::Arc::new(Reflection::from_dump(dump, None).unwrap());
    assert_ne!(stock.reflection.class_id("BasePart"), custom.reflection.class_id("BasePart"));

    let (sr, cr) = (add(&stock, "Folder", None), add(&custom, "Folder", None));
    let (sp, cp) = (add(&stock, "Part", Some(sr)), add(&custom, "Part", Some(cr)));
    let widget = add(&custom, "CustomWidget", Some(cr));
    let child = add(&custom, "CustomChild", Some(widget));

    let lua = Lua::new();
    let find = |q: &Query, e: &Rc<Engine>, r: InstanceId| q.descendants(&lua, e, r).unwrap();
    let (widget_q, base_q) = (Query::parse("CustomWidget").unwrap(), Query::parse("BasePart").unwrap());
    take_lookups();
    assert!(find(&widget_q, &stock, sr).is_empty() && find(&base_q, &stock, sr) == [sp]);
    assert_eq!(take_lookups(), 2);
    // Second reflection misses the pinned first-reflection OnceLock and falls back cleanly.
    assert_eq!(find(&widget_q, &custom, cr), [widget, child]);
    assert!(widget_q.matches(&lua, &custom, cr, child).unwrap());
    assert_eq!(take_lookups(), 4);
    assert_eq!(find(&base_q, &custom, cr), [cp]);
    assert_eq!(take_lookups(), 3);
    // Returning to the first reflection still hits the pinned OnceLock with zero lookups.
    assert!(find(&widget_q, &stock, sr).is_empty() && find(&base_q, &stock, sr) == [sp]);
    assert_eq!(take_lookups(), 0);
}
