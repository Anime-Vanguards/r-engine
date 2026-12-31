#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::globals::CallInSync as _;
use r_engine::services::query::ClassFilterInWorld as _;
use super::*;
use r_engine::services::query::watched::TEST_COUNTS;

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
    let lua = Lua::new().expect("VM");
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
    let run_q: LuaFunction = lua.load("=Test", "return function(r, s) return #r:QueryDescendants(s) end").and_then(|f| f.call_one(&[])).and_then(|v| v.read()).unwrap();
    let count = |s: &str| run_q.call_one(&[root.clone(), lua.create_string(s).unwrap().into()]).and_then(|v| v.read::<usize>()).unwrap();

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
    engine.behaviors.borrow_mut().add_getter(folder, crate::K::Archivable as crate::NameId, crate::services::getter(move |lua, engine, id| {
        if id == host {
            if mut_cb.replace(false) {
                let _muted = crate::scheduler::Muted::raise(&engine.state.borrow().sched.muted);
                for _ in 0..50 {
                    add(engine, "Part", Some(before));
                }
            }
        } else if !re_cb.replace(true) {
            assert_eq!(run_cb.call_one(&[root_cb.clone(), lua.create_string("Folder[Archivable = true]").unwrap().into()]).and_then(|v| v.read::<usize>()).unwrap(), 10);
        }
        Ok(LuaValue::Boolean(true))
    }));
    engine.clear_member_cache();
    assert_eq!((count("Folder[Archivable = true]"), reentered.get(), take_lookups()), (10, true, 1));

    let _keep = (lua.create_string("Archivable").unwrap(), instance_value(&lua, &engine, outer).unwrap());
    let clock = instance_value(&lua, &engine, clock_root).unwrap();
    let measure = |sel: &LuaString, expected: usize| -> f64 {
        let t0 = engine.state.borrow().sched.work_total();
        assert_eq!(run_q.call_one(&[clock.clone(), (sel.clone()).into()]).and_then(|v| v.read::<usize>()).unwrap(), expected);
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

    let lua = Lua::new().expect("VM");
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

fn emulator() -> crate::Emulator { crate::Emulator::start(Engine::new(crate::Options { mode: "play".into(), ..Default::default() }).unwrap(), &crate::mount::ProjectSpec::default()).unwrap() }
fn counts<T>(mode: u8, f: impl FnOnce() -> T) -> (T, u64, usize, usize) {
    let prev = TEST_COUNTS.with(|c| c.replace((0, 0, 0, mode)));
    let (out, (v, m, l, _)) = (f(), TEST_COUNTS.with(|c| c.replace(prev)));
    (out, v, m, l)
}
fn child(e: &Engine, class: &str, name: &str, parent: InstanceId) -> InstanceId {
    let mut s = e.state.borrow_mut();
    let id = crate::instance::create_named(&mut s, &e.reflection, e.reflection.class_id(class).unwrap(), name);
    s.dom.attach(id, parent);
    id
}
fn chain(e: &Engine, parent: InstanceId, depth: usize) -> InstanceId { (0..depth).fold(parent, |p, i| child(e, "Folder", &format!("F{i}"), p)) }
fn check_diff(emu: &crate::Emulator, root: InstanceId, nodes: &[InstanceId], text: &str, label: &str) {
    let q = Query::parse(text).unwrap_or_else(|e| panic!("bad {text:?}: {e}"));
    let run = |mode| counts(mode, || q.descendants(&emu.lua, &emu.engine, root)).0;
    let (adaptive, reference) = (run(0), run(1));
    assert!(adaptive == reference && run(2) == reference, "{label}: adaptive/forced mismatch");
    if let Ok(found) = &adaptive {
        assert!(!found.contains(&root) && !q.matches(&emu.lua, &emu.engine, root, root).unwrap(), "{label}: root");
        for &id in nodes { assert_eq!(q.matches(&emu.lua, &emu.engine, root, id).unwrap(), found.contains(&id), "{label}: matches"); }
    }
}

/// Deep/nested `:has()` promotes organically to O(N) sparse marks; ordinary wide, mixed, and early-exit walks stay direct.
#[test]
fn has_credit_promotes_deep_nested_and_keeps_ordinary_direct() {
    let emu = emulator();
    let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
    let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());
    // Deep 2,000-node chain: organic promotion on miss/hit, direct-child climb, and 5-step `>>` backtrack.
    let deep = child(eng, "Folder", "Deep", ws);
    let tip = chain(eng, deep, 2000);
    let (miss, mv, mm, ml) = run("Folder:has(Part)", deep, 0);
    child(eng, "Part", "Bottom", tip);
    let (hit, hv, hm, hl) = run("Folder:has(Part)", deep, 0);
    let (dh, dv, _, dl) = run("Folder:has(> Folder >> Part)", deep, 0);
    let (bt, bt_v, bt_m, bt_l) = run("Folder:has(TextLabel >> Folder >> Folder >> Folder >> Folder >> Part)", deep, 0);
    assert!(miss.is_empty() && ml == 1 && mm == 0 && mv <= 6_000 && hit.len() == 2000 && hl == 1 && hm == 2001 && hv <= 10_000);
    assert!(dh.len() == 1999 && dl == 1 && dv <= 10_000 && bt.is_empty() && bt_m == 0 && bt_l == 1 && bt_v <= 8_000);
    // Nested-3 organic promotion + sparse mark count (40x25 Folders + 5-deep branch + 1 Part -> 6 + 5 + 4 = 15 marks).
    let sparse = child(eng, "Folder", "Sparse", ws);
    for _ in 0..40 { chain(eng, sparse, 25); }
    let b1 = child(eng, "Folder", "B1", sparse);
    let b2 = child(eng, "Folder", "B2", b1);
    let b3 = child(eng, "Folder", "B3", b2);
    let q3 = "Folder:has(Folder:has(Folder:has(Part)))";
    let (em, ev, em_m, em_l) = run(q3, sparse, 0);
    child(eng, "Part", "Leaf", chain(eng, b3, 2));
    let ((sp, sp_v, sp_m, sp_l), (sp_r, sp_rv, _, _)) = (run(q3, sparse, 0), run(q3, sparse, 1));
    assert!(em.is_empty() && em_l == 3 && em_m == 0 && ev <= 6_000 && sp == [b1, b2, b3] && sp == sp_r && sp_l == 3 && sp_m == 15 && sp_v <= 6_000 && sp_rv > 100_000);
    // Ordinary wide early-hit stays direct with zero marks and exact stock visit count.
    let wide = child(eng, "Folder", "Wide", ws);
    for i in 0..40 {
        let m = child(eng, "Model", &format!("M{i}"), wide);
        child(eng, "Part", "First", m);
        for j in 0..30 { child(eng, "Frame", &format!("F{j}"), m); }
    }
    let ((wf, wv, wm, wl), (wr, wrv, _, _)) = (run("Model:has(Part)", wide, 0), run("Model:has(Part)", wide, 1));
    assert!(wf.len() == 40 && wf == wr && wm == 0 && wl == 0 && wv == wrv);
    // Mixed `>`/`>>` arm isolation (direct walk + forced marks): `> Part` never cuts off `Folder > TextLabel`.
    let arm = child(eng, "Folder", "Arm", ws);
    let (g1, g2) = (child(eng, "Folder", "G1", arm), child(eng, "Folder", "G2", arm));
    let (m1, m2) = (child(eng, "Folder", "M1", g1), child(eng, "Folder", "M2", g2));
    for (p, n) in [(m1, "P1"), (m2, "P2")] { child(eng, "Part", n, p); }
    child(eng, "TextLabel", "L1", child(eng, "Folder", "Sub", m1));
    for text in ["Folder:has(> Part, Folder > TextLabel)", "Folder:has(Folder > TextLabel, > Part)"] {
        for mode in [0, 1, 2] { assert_eq!(run(text, arm, mode).0, [g1, m1, m2], "{text} mode={mode}"); }
    }
    // Pure and property early exits + single-node `Query::matches` keep the short-circuit walk.
    let prop = child(eng, "Folder", "PropEarly", ws);
    let first = child(eng, "Folder", "PF0", prop);
    child(eng, "Part", "PP0", first);
    (1..2500).fold(first, |p, i| { let f = child(eng, "Folder", &format!("PF{i}"), p); child(eng, "Part", &format!("PP{i}"), f); f });
    let ((pf, pv, pm, pl), (pr, prv, _, _)) = (run("Folder[Archivable = true]:has(Folder > Part)", prop, 0), run("Folder[Archivable = true]:has(Folder > Part)", prop, 1));
    let (pure, pure_v, pure_m, pure_l) = run("Folder:has(Folder > Part)", prop, 0);
    let m = |s| counts(0, || Query::parse(s).unwrap().matches(lua, eng, prop, first).unwrap());
    let ((m_ok, m_v, m_m, _), (d_ok, d_v, _, _)) = (m("Folder:has(Folder > Part)"), m("Folder:has(> Part)"));
    assert!(pf.len() == 2499 && pf == pr && pm == 0 && pl == 0 && pv == prv && pv <= 15_000 && pure == pr && pure_m == 0 && pure_l == 0 && pure_v == prv && m_ok && m_m == 0 && m_v <= 5 && d_ok && d_v <= 2);
}

/// Differential parity for above-root `:not` (including organic promotion), properties/errors, mutations, and collections.
#[test]
fn has_queries_match_reference_on_edge_cases_and_collections() {
    let emu = emulator();
    emu.run("Setup", r##"
        local CS = game:GetService("CollectionService")
        local function M(C, N, P, T) local I = Instance.new(C); I.Name, I.Parent = N, P; if T then for _, x in T do CS:AddTag(I, x) end end; return I end
        local Outer = M("Model", "Outer", workspace, { "Outer" }); local Root = M("Model", "Root", M("Folder", "Mid", Outer, { "Mid" }), { "T1" })
        M("Part", "OutsidePart", Outer); M("Attachment", "OutsideAtt", M("Folder", "OutsideFolder", Outer))
        local M1 = M("Model", "M1", M("Folder", "F1", Root, { "T1" }), { "T1", "T2" }); local F2 = M("Folder", "F2", M1)
        local P1 = M("Part", "Target", F2, { "T1" }); P1.Anchored = true; P1:SetAttribute("Flag", 2); M("Part", "Skip", M1, { "T2" }):SetAttribute("Flag", true); M("Frame", "Card", M1)
        local M2 = M("Model", "M2", Root); M("MeshPart", "Mesh", M2, { "T1" }); M("WedgePart", "Wedge", M("Folder", "F3", M2, { "T3" })); M("Part", "RootPart", Root)
        _G.Root, _G.M2, _G.F2, _G.P1, _G.Col = Root, M2, F2, P1, CS:CreateCollection("Model:has(> Part)", Root); assert(_G.Col:GetCount() == 1)
    "##).unwrap().finish(&emu.lua, &emu.engine).unwrap();
    let root = { let s = emu.engine.state.borrow(); let o = s.dom.find_child(emu.engine.world().workspace, b"Outer").unwrap(); s.dom.find_child(s.dom.find_child(o, b"Mid").unwrap(), b"Root").unwrap() };
    let queries = ["Model:has(> BasePart)", "Folder:has(Model:has(> Frame) > Folder > Part)", "Folder:has(Model:has(Part) >> Folder > Part)",
        "Model:not(:not(:has(Part)))", "Part:not(:not(Model:has(Frame) >> Part))", "Part:not(Model:has(Part) > Part)", "Part:not(Model:has(> Part) > Part)",
        "Part:not(Model:has(Folder:has(Attachment)) >> Part)", "Part:not(Model:not(#Outer:has(#OutsidePart) > #Mid > Model) >> Part)",
        "Part:not(Folder:not(Model > Folder) > Model > Part)", "Folder:not(Folder:not(Model >> Folder) >> Folder):has(Part)", "Folder:has(Folder:not(Folder:not(Model >> Folder) >> Folder))",
        "Model:has(> Part, Folder > WedgePart, .T2)", "Model:has(Part), Folder:has(Part), Model:has(Part)",
        "Model:has(Part[Anchored = true])", "Model:has(Part[$Flag = 2])", "Model:has(Part[Size = 1])", "Model:has(Part), Part[Size = 1]"];
    for (phase, script) in [("init", ""), ("mutate", r#"local M4 = Instance.new("Model"); M4.Name = "M4"; Instance.new("Part").Parent = M4; M4.Parent = _G.Root; _G.F2.Parent = _G.M2; _G.P1:Destroy()"#)] {
        if !script.is_empty() { emu.run(phase, script).unwrap().finish(&emu.lua, &emu.engine).unwrap(); emu.step(1.0 / 60.0).unwrap(); }
        let desc = emu.engine.state.borrow().dom.descendants(root);
        for text in queries { check_diff(&emu, root, &desc, text, &format!("{phase} {text:?}")); }
    }
    emu.run("ColCheck", r#"assert(_G.Col:GetCount() == 2 and #_G.Root:QueryDescendants("Model:has(> Part)") == 2)"#).unwrap().finish(&emu.lua, &emu.engine).unwrap();
    // Organic promotion inside `root` still falls back to walking ancestors above `root`.
    child(&emu.engine, "Part", "Leaf", chain(&emu.engine, root, 200));
    let (res, _, _, lists) = counts(0, || Query::parse("Folder:not(#Outer:has(#OutsidePart) >> Folder) >> Folder:has(Part)").unwrap().descendants(&emu.lua, &emu.engine, root).unwrap());
    assert!(res.is_empty() && lists == 1);
    let unp = child(&emu.engine, "Model", "Unp", emu.engine.world().workspace);
    emu.engine.state.borrow_mut().dom.detach(unp);
    check_diff(&emu, unp, &[child(&emu.engine, "Part", "Only", unp)], "Part:not(Model:has(Part) > Part)", "unparented");
}

/// Generated selectors and random trees using high LCG bits (`seed >> 33`) across adaptive and forced-mark modes.
#[test]
fn has_queries_match_reference_on_generated_selectors_and_trees() {
    const CLASSES: [&str; 7] = ["Folder", "Model", "Part", "MeshPart", "Frame", "TextLabel", "BasePart"];
    const NAMES: [&str; 5] = ["Alpha", "Beta", "Gamma", "Target", "Skip"];
    const TAGS: [&str; 3] = ["T1", "T2", "T3"];
    struct Gen { seed: u64, saw: [bool; 4] }
    impl Gen {
        fn next(&mut self) -> usize { self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.seed >> 33) as usize }
        fn compound(&mut self, d: usize, force_has: bool, has_earlier: bool, not_earlier: bool) -> String {
            let mut out = String::new();
            if !self.next().is_multiple_of(4) { out.push_str(CLASSES[self.next() % 7]); }
            if self.next().is_multiple_of(5) { out.push_str(&format!("#{}", NAMES[self.next() % 5])); }
            if self.next().is_multiple_of(4) { out.push_str(&format!(".{}", TAGS[self.next() % 3])); }
            if d > 0 && self.next().is_multiple_of(3) {
                if d >= 2 && self.next().is_multiple_of(4) {
                    self.saw[0] = true;
                    out.push_str(&format!(":not(:not({}))", self.list(d - 2, false, false, true, false).0));
                } else {
                    let fm = not_earlier && self.next().is_multiple_of(2);
                    let (s, multi) = self.list(d - 1, false, false, true, fm);
                    self.saw[2] |= not_earlier && multi;
                    out.push_str(&format!(":not({s})"));
                }
            }
            if d > 0 && (force_has || self.next().is_multiple_of(3)) {
                self.saw[1] |= has_earlier;
                out.push_str(&format!(":has({})", self.list(d - 1, false, true, false, false).0));
            }
            if out.is_empty() { CLASSES[self.next() % 7].into() } else { out }
        }
        fn list(&mut self, d: usize, force_has: bool, in_has: bool, in_not: bool, force_multi: bool) -> (String, bool) {
            let arms = if self.next().is_multiple_of(3) { 2 } else { 1 };
            let (mut parts, mut child_arm, mut desc_arm, mut any_multi) = (Vec::with_capacity(arms), false, false, false);
            for arm in 0..arms {
                let steps = if force_multi { 2 + (self.next() % 2) } else { 1 + (self.next() % 3) };
                any_multi |= steps >= 2;
                let mut s = match self.next() % 3 { 1 => { child_arm = true; "> " } 2 => { desc_arm = true; ">> " } _ => { desc_arm = true; "" } }.to_string();
                for i in 0..steps {
                    if i > 0 { s.push_str(if self.next().is_multiple_of(2) { " > " } else { " >> " }); }
                    let earlier = i + 1 < steps;
                    s.push_str(&self.compound(d, force_has && arm == 0 && !earlier, in_has && earlier, in_not && earlier));
                }
                parts.push(s);
            }
            self.saw[3] |= in_has && child_arm && desc_arm;
            (parts.join(", "), any_multi)
        }
    }
    let emu = emulator();
    let mut rng = Gen { seed: 0x5EED_CAFE_1234_5678, saw: [false; 4] };
    let spawn = |g: &mut Gen, parent: InstanceId| {
        let id = child(&emu.engine, CLASSES[g.next() % 6], NAMES[g.next() % 5], parent);
        if g.next().is_multiple_of(3) { crate::instance::add_tag(&mut emu.engine.state.borrow_mut(), id, crate::value::Str::from(TAGS[g.next() % 3])); }
        id
    };
    for trial in 0usize..10 {
        let outer = spawn(&mut rng, emu.engine.world().workspace);
        let mid = spawn(&mut rng, outer);
        let mut sibs = vec![spawn(&mut rng, outer)];
        for _ in 0..6 { let p = sibs[rng.next() % sibs.len()]; sibs.push(spawn(&mut rng, p)); }
        let root = spawn(&mut rng, mid);
        let mut nodes = vec![root];
        for _ in 0..(16 + (rng.next() % 24)) {
            let p = if trial.is_multiple_of(3) && nodes.len() > 1 && !rng.next().is_multiple_of(4) { *nodes.last().unwrap() } else { nodes[rng.next() % nodes.len()] };
            nodes.push(spawn(&mut rng, p));
        }
        for _ in 0..25 { let text = rng.list(2, true, false, false, false).0; check_diff(&emu, root, &nodes[1..], &text, &format!("t{trial} {text:?}")); }
        emu.engine.state.borrow_mut().dom.detach(outer);
    }
    assert_eq!(rng.saw, [true; 4], "missing generated shapes");
}

/// Multi-tail `>>` climbs (including failing ancestors), isolated early hosts in an unrelated sea, and single-arm
/// branching `:has(> .A > .B >> Part)` stay linear and exact across adaptive, reference, and forced-mark modes.
#[test]
fn has_climb_stop_and_isolated_host_bound_visits_and_match_reference() {
    let emu = emulator();
    let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
    let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());

    // 1. Multi-tail `>` + `>>` climbs and pure failing ancestors promote organically and stay O(D) (not O(D^2)).
    let multi = child(eng, "Folder", "MultiTail", ws);
    chain(eng, multi, 1000);
    for (text, want_len) in [
        ("Folder:has(> Folder >> Folder >> Folder >> Folder >> Folder)", 995),
        ("Folder:has(> Folder > Folder > Folder > Folder >> Folder)", 995),
        ("Folder:has(Model >> Folder)", 0),
    ] {
        let ((a, av, _, al), (f, fv, _, fl)) = (run(text, multi, 0), run(text, multi, 2));
        assert!(a.len() == want_len && a == f && al == 1 && fl == 1 && av <= 15_000 && fv <= 15_000, "{text}: av={av} fv={fv} al={al}");
    }
    // Failing spine ancestors alongside early `Model > Folder` side branches stay O(D) under forced marks too.
    let spine = child(eng, "Folder", "FailingSpine", ws);
    let mut cur = spine;
    for i in 0..1000 {
        let f = child(eng, "Folder", &format!("S{i}"), cur);
        let m = child(eng, "Model", &format!("M{i}"), f);
        child(eng, "Folder", &format!("L{i}"), m);
        cur = f;
    }
    let ((sa, sav, _, _), (sf, sfv, _, sfl)) = (run("Folder:has(Model >> Folder)", spine, 0), run("Folder:has(Model >> Folder)", spine, 2));
    assert!(sa.len() == 1000 && sa == sf && sfl == 1 && sav <= 20_000 && sfv <= 20_000, "spine: sav={sav} sfv={sfv}");

    // 2. Isolated first Model (200 Frames) before an unrelated 1,000-Folder sea stays direct (0 marks, stock visits).
    let sea_root = child(eng, "Folder", "SeaRoot", ws);
    let host = child(eng, "Model", "Host1", sea_root);
    for i in 0..200 { child(eng, "Frame", &format!("HF{i}"), host); }
    chain(eng, child(eng, "Folder", "Sea", sea_root), 1000);
    for text in ["Model:has(Part)", "Model:has(Folder:has(Part))", "Model:has(> Folder >> Folder)"] {
        let ((out, v, m, l), (r_out, r_v, _, _)) = (run(text, sea_root, 0), run(text, sea_root, 1));
        assert!(out.is_empty() && out == r_out && m == 0 && l == 0 && v == r_v && v <= 1_500, "{text}: v={v} r_v={r_v} l={l}");
    }
    // Nested `:has` and `>>` climbs inside an isolated Model still consume credit and promote in O(D).
    let deep_m = child(eng, "Folder", "DeepModelRoot", ws);
    chain(eng, child(eng, "Model", "DeepModel", deep_m), 500);
    for text in ["Model:has(Folder:has(Part))", "Model:has(TextLabel >> Folder >> Folder)"] {
        let (out, v, m, l) = run(text, deep_m, 0);
        assert!(out.is_empty() && m == 0 && l >= 1 && v <= 6_000, "{text}: v={v} l={l}");
    }

    // 3. Single-arm branching `:has(> .A > .B >> Part)` across two sibling branches: P1 marks `mid`,
    // P2 hits `mid` again at `b2` and must keep climbing to `a2` (which also has `.B`) to mark `outer`.
    let br = child(eng, "Folder", "BranchRoot", ws);
    let outer = child(eng, "Folder", "Outer", br);
    let mid = child(eng, "Folder", "Mid", outer);
    child(eng, "Frame", "EarlyDirect", mid);
    let a1 = child(eng, "Folder", "A1", mid);
    let b1 = child(eng, "Folder", "B1", a1);
    child(eng, "Part", "P1", b1);
    let a2 = child(eng, "Folder", "A2", mid);
    let b2 = child(eng, "Folder", "B2", a2);
    child(eng, "Part", "P2", b2);
    for (id, tag) in [(mid, "A"), (a1, "A"), (b1, "B"), (a2, "A"), (a2, "B"), (b2, "B")] {
        crate::instance::add_tag(&mut eng.state.borrow_mut(), id, crate::value::Str::from(tag));
    }
    for text in ["Folder:has(> .A > .B >> Part)", "Folder:has(> Frame, > .A > .B >> Part)", "Folder:has(> .A > .B >> Part, > Frame)"] {
        for mode in [0, 1, 2] {
            assert_eq!(run(text, br, mode).0, [outer, mid], "{text} mode={mode}");
        }
    }
}

/// Early nested host groups (4 nested Models with variable Frame leaf counts) before an unrelated sea stay direct
/// via the deferred tree-size lower bound, while dominant host nesting with no unrelated sea promotes in O(N).
#[test]
fn has_deferred_budget_keeps_early_nested_hosts_direct_and_promotes_dominant_nesting() {
    let emu = emulator();
    let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
    let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());
    let q = "Model:has(Folder:has(Part))";

    // 4 nested early Models with variable Frame counts before a 2k unrelated sea (500 Folders x 3 Parts): stays direct.
    let root = child(eng, "Folder", "Nested4Sea", ws);
    let host_leaf = (0..4).fold(root, |p, i| child(eng, "Model", &format!("Host{i}"), p));
    let sea = child(eng, "Folder", "UnrelatedSea", root);
    for g in 0..500 {
        let sub = child(eng, "Folder", &format!("Sub{g}"), sea);
        for p in ["A", "B", "C"] { child(eng, "Part", p, sub); }
    }
    let mut frames = 0usize;
    for (target, max_v) in [(50, 2_500), (100, 2_800), (200, 3_300)] {
        while frames < target { child(eng, "Frame", &format!("HF{frames}"), host_leaf); frames += 1; }
        let ((out, v, m, l), (r_out, r_v, _, _)) = (run(q, root, 0), run(q, root, 1));
        assert!(out.is_empty() && out == r_out && m == 0 && l == 0 && v == r_v && v <= max_v, "frames={target}: v={v} r_v={r_v} l={l}");
    }
    assert!(run(q, root, 2).0.is_empty());

    // Scaling past any fixed small constant threshold: 500 Frames (2,006 direct visits) before a larger sea stays direct.
    for g in 0..2000 { child(eng, "Folder", &format!("Extra{g}"), sea); }
    while frames < 500 { child(eng, "Frame", &format!("HF{frames}"), host_leaf); frames += 1; }
    let ((out, v, m, l), (r_out, r_v, _, _)) = (run(q, root, 0), run(q, root, 1));
    assert!(out.is_empty() && out == r_out && m == 0 && l == 0 && v == r_v && v <= 7_000, "frames=500: v={v} r_v={r_v} l={l}");

    // Dominant nesting without an unrelated sea (60 nested Models + 50 Frames) still promotes cleanly in O(N).
    let dom_root = child(eng, "Folder", "DominantModels", ws);
    let deep_host = (0..60).fold(dom_root, |p, i| child(eng, "Model", &format!("DM{i}"), p));
    for i in 0..50 { child(eng, "Frame", &format!("DF{i}"), deep_host); }
    let ((out, v, m, l), (r_out, r_v, _, _)) = (run(q, dom_root, 0), run(q, dom_root, 1));
    assert!(out.is_empty() && out == r_out && m == 0 && l >= 1 && v <= 1_000 && r_v > 4_000, "dominant: v={v} r_v={r_v} l={l}");
}

#[test]
fn has_marks_are_bounded_per_outer_selector() {
    let emu = emulator();
    let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
    let root = child(eng, "Folder", "Bound", ws);
    child(eng, "Part", "Tip", chain(eng, root, 150));
    let check = |s: &str, expected_lists: usize| {
        let query = Query::parse(s).unwrap();
        let run = |mode| counts(mode, || query.descendants(lua, eng, root).unwrap());
        let (actual, visits, marks, lists) = run(0);
        let (direct, direct_visits, _, _) = run(1);
        assert_eq!(actual, direct, "{s}");
        assert_eq!(lists, expected_lists, "{s}");
        if expected_lists == 0 {
            assert_eq!((visits, marks), (direct_visits, 0), "{s}");
        }
    };
    let at_limit = format!("Folder{}", ":has(#Tip)".repeat(32));
    let over = format!("{at_limit}:has(#Tip)");
    check(&at_limit, 32);
    check(&over, 0);
    check(&format!("{over}, Folder:has(#Tip)"), 1);
    check(&format!("{at_limit}:not(:has(#Miss))"), 0);
    for (n, lists) in [(32, 1), (33, 0)] {
        check(&format!("Folder:has({})", vec!["Folder"; n].join(" > ")), lists);
        check(&format!("Folder:has({}#Tip)", "#Nope, ".repeat(n - 1)), lists);
        check(&format!("Folder:has(#Tip:not({}))", vec!["TextLabel"; n - 1].join(" > ")), lists);
        check(&format!("Folder:has(Folder:has({}#Tip))", "#Nope, ".repeat(n - 2)), lists * 2);
    }
}

/// DFS prefix watermarks avoid re-probing exhausted ancestors across deep chains and multi-arm sibling brooms,
/// preserve exact results on multi-tail/sibling-diverging branches, keep 32-step/32-list bounds, and keep Luau
/// work accounting unchanged.
#[test]
fn has_climb_watermark_avoids_reprobes_and_preserves_branching_bounds_and_work() {
    let emu = emulator();
    let (lua, eng, ws) = (&*emu.lua, &emu.engine, emu.engine.world().workspace);
    let run = |s: &str, root, mode| counts(mode, || Query::parse(s).unwrap().descendants(lua, eng, root).unwrap());

    // 1. Deep 2,000-node chain: fast exit at depth 1 and pre-parent stop avoid re-probing the prior ancestor
    // (2,000 collect + 2,000 mark walk + 1,999 climbs = 5,999; visited-set re-probes hit 7,999).
    let deep = child(eng, "Folder", "WmDeep", ws);
    chain(eng, deep, 2000);
    let (out, v, m, l) = run("Folder:has(Model >> Folder)", deep, 2);
    assert!(out.is_empty() && m == 0 && l == 1 && v <= 6_000, "deep chain: v={v} m={m} l={l}");

    // 2. 1,000-deep spine + 1,000 sibling Part leaves with 10 `>>` arms (20 steps <= 32): shared boundary step +
    // 0-visit fast exit across all 10 arms (14,999 visits; visited-set re-probes every arm for 24,000 visits).
    let broom = child(eng, "Folder", "WmBroom", ws);
    let tip = chain(eng, broom, 1000);
    for j in 0..1000 { child(eng, "Part", &format!("P{j}"), tip); }
    let arms10 = format!("Folder:has({})", (0..10).map(|i| format!("TextLabel#T{i} >> Part")).collect::<Vec<_>>().join(", "));
    let (b_out, bv, bm, bl) = run(&arms10, broom, 2);
    assert!(b_out.is_empty() && bm == 0 && bl == 1 && bv <= 16_000, "10-arm broom: bv={bv} bm={bm} bl={bl}");

    // 3. Multi-tail + sibling divergence after early `Match::Dead` inside `>` (`> .A >> .B > .C >> .D`,
    // `.A > .B >> .C > .D >> .E`, and mixed `>`/`>>` multi-tail arms) across every divergence depth 0..=4.
    let tag = |id, t: &str| crate::instance::add_tag(&mut eng.state.borrow_mut(), id, crate::value::Str::from(t));
    for div in 0usize..=4 {
        let br = child(eng, "Folder", &format!("WmDiv{div}"), ws);
        let mut spine = vec![br];
        for d in 1usize..=5 {
            let n = child(eng, "Folder", &format!("S{d}"), *spine.last().unwrap());
            if d == 1 || d == 3 { tag(n, "A"); }
            if d.is_multiple_of(2) || d == 3 { tag(n, "B"); }
            if d >= 2 { tag(n, "C"); }
            if d >= 4 { tag(n, "D"); }
            spine.push(n);
        }
        let l1 = child(eng, "Folder", "L1", *spine.last().unwrap());
        for t in ["D", "E"] { tag(l1, t); }
        let sb1 = child(eng, "Folder", "SB1", spine[div]);
        for t in ["A", "B", "C"] { tag(sb1, t); }
        let sb2 = child(eng, "Folder", "SB2", sb1);
        for t in ["B", "C", "D"] { tag(sb2, t); }
        let l2 = child(eng, "Folder", "L2", sb2);
        for t in ["D", "E"] { tag(l2, t); }
        let nodes = eng.state.borrow().dom.descendants(br);
        for q in [
            "Folder:has(> .A >> .B > .C >> .D)",
            "Folder:has(.A > .B >> .C > .D >> .E)",
            "Folder:has(> .A >> .B >> .C, .A >> .B >> .C)",
            "Folder:has(.A >> .B > .C, > .A > .B >> .C)",
        ] {
            check_diff(&emu, br, &nodes, q, &format!("div={div} {q}"));
        }
    }

    // 4. Exact 32-step / 33-step `>>` bound preserved (31 climbs allowed, 32 climbs falls back to direct walk).
    let b32 = child(eng, "Folder", "WmBound32", ws);
    chain(eng, b32, 40);
    let q32_all = format!("Folder:has({})", vec!["Folder"; 32].join(" >> "));
    let (a32, _, _, l32) = run(&q32_all, b32, 2);
    assert_eq!((a32.len(), l32), (8, 1), "32-step all-Folder >>");
    let q32_named = format!("Folder:has({})", (1..=32).map(|i| format!("#F{i}")).collect::<Vec<_>>().join(" >> "));
    let q33_named = format!("Folder:has({})", (1..=33).map(|i| format!("#F{i}")).collect::<Vec<_>>().join(" >> "));
    let ((o32, _, _, ls32), (r32, _, _, _)) = (run(&q32_named, b32, 2), run(&q32_named, b32, 1));
    let ((o33, v33, m33, ls33), (r33, rv33, _, _)) = (run(&q33_named, b32, 0), run(&q33_named, b32, 1));
    assert!(o32 == r32 && o32.len() == 1 && ls32 == 1);
    assert!(o33 == r33 && o33.len() == 1 && ls33 == 0 && m33 == 0 && v33 == rv33);

    // 5. Luau `QueryDescendants` work accounting is identical across adaptive, direct, and forced-watermark modes.
    let luau_work = |mode: u8, expected_lists: usize| {
        let e = emulator();
        let r = child(&e.engine, "Folder", "WRoot", e.engine.world().workspace);
        chain(&e.engine, r, 400);
        let before = e.engine.state.borrow().sched.work_total();
        let (_, _, _, lists) = counts(mode, || e.run("W", r#"assert(#workspace.WRoot:QueryDescendants("Folder:has(Model >> Folder)") == 0)"#).unwrap().finish(&e.lua, &e.engine).unwrap());
        assert_eq!(lists, expected_lists, "mode={mode}");
        e.engine.state.borrow().sched.work_total() - before
    };
    let direct_work = luau_work(1, 0);
    assert_eq!(luau_work(0, 1), direct_work);
    assert_eq!(luau_work(2, 1), direct_work);
}
