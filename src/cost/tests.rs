use super::*;

#[test]
fn a_clear_prices_only_a_fresh_part_and_play_only_the_first_touch() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let mesh = reflection.class_id("MeshPart").unwrap();
    let tween = reflection.class_id("Tween").unwrap();
    let mut touched = Touched::new(Default::default());
    touched.set_prices(&reflection);
    touched.begin_frame(1);
    touched.set_entered(9, true);
    touched.begin_step();
    assert!(touched.fresh_clear_part(9, part));
    assert!(!touched.fresh_clear_part(9, mesh));
    touched.crossing(&reflection, 9, part, Some(false));
    assert!(!touched.fresh_clear_part(9, part));
    touched.set_entered(9, true);
    touched.begin_frame(2);
    assert!(!touched.fresh_clear_part(9, part));
    touched.touch(1, tween, 40);
    assert!((touched.method_touch(2, tween, 41, true) - 10.163e-9).abs() < 1e-15);
    assert_eq!(touched.method_touch(2, tween, 41, true), 0.0);
    assert_eq!(touched.touch(3, tween, 42), COLD_TOUCH);
}

#[test]
fn a_members_extra_charge_runs_once_per_frame_with_or_without_a_profile() {
    for profile in [false, true] {
        let mut touched = Touched::new(Default::default());
        let totals = std::rc::Rc::new(WorkKinds::default());
        if profile {
            touched.profile_work(Some(totals.clone()));
        }
        let mut expected = 0.0_f64;
        for frame in 1..=3 {
            touched.begin_frame(frame);
            for (kind, base) in [(MemberUse::Read, FIRST_READ), (MemberUse::Call, FIRST_CALL)] {
                let again = AGAIN[kind as usize];
                for name in [7, 139] {
                    let first = touched.first_use_with(kind, name, || 1e-6);
                    let second = touched.first_use_with(kind, name, || panic!("extra on the second use"));
                    let third = touched.first_use_with(kind, name, || panic!("extra on a hot use"));
                    assert_eq!(first.to_bits(), (base + again + 1e-6).to_bits());
                    assert_eq!(second.to_bits(), again.to_bits());
                    assert_eq!(third.to_bits(), 0.0_f64.to_bits());
                    if profile {
                        expected += first;
                        expected += second;
                    }
                }
            }
            let booked = totals.totals()[kind::COLD.trailing_zeros() as usize];
            assert_eq!(booked.to_bits(), expected.to_bits());
        }
    }
}

#[test]
fn loose_and_placed_destroys_share_the_class_stamp_even_at_zero_price() {
    let reflection = Reflection::shared().unwrap();
    let beam = reflection.class_id("Beam").unwrap();
    let mut touched = Touched::new(Default::default());
    touched.set_prices(&reflection);
    touched.begin_frame(1);
    assert_eq!(touched.destroyed_with_leaf(1, beam, Some(&reflection)), 0.0);
    assert_eq!(touched.destroyed(2, beam), 0.0);
    touched.begin_step();
    assert_eq!(touched.destroyed(3, beam), first_destroyed(&reflection, beam));
    assert_eq!(touched.destroyed_with_leaf(4, beam, Some(&reflection)), 0.0);
    touched.begin_frame(2);
    assert_eq!(touched.destroyed_with_leaf(5, beam, Some(&reflection)), 0.0);
}

#[test]
fn paired_entry_requires_the_same_generation_step_and_leaf() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let id = crate::InstanceId { index: 7, generation: 1 };
    for case in 0..5 {
        let mut t = Touched::new(Default::default());
        t.set_prices(&reflection);
        t.begin_frame(1);
        t.cloned_source(1, part, None, &mut 0);
        t.workspace_entry(id, true, true);
        t.begin_frame(2);
        t.first_leaf_copy(id, part);
        if case == 1 { t.begin_step(); }
        if case == 2 { t.begin_frame(3); }
        let entering = if case == 3 { crate::InstanceId { generation: 2, ..id } } else { id };
        let price = t.workspace_entry(entering, true, case != 4);
        let expected = if case == 0 { 9050e-9 } else { 26e-6 };
        assert!((price - expected).abs() < 1e-15);
        assert_eq!(t.first_path(Path::Enter), 0.0);
        assert_eq!(t.first_path(Path::EnterPart), 0.0);
    }
}

#[test]
fn workspace_cold_prices_share_stamps_and_age_only_at_the_frame_boundary() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let mut touched = Touched::new(Default::default());
    touched.set_prices(&reflection);
    touched.begin_frame(1);
    touched.set_entered(1, true);
    touched.set_entered(2, true);
    touched.begin_step();
    let fresh = touched.destroy_scope(1, &reflection, true);
    assert_eq!(touched.first_destroy_path(fresh), 1950e-9);
    assert_eq!(touched.first_path(Path::Destroy), 0.0);
    assert_eq!(touched.destroyed_in(1, part, fresh), 5050e-9);
    assert_eq!(touched.destroyed(3, part), 0.0);
    touched.begin_frame(2);
    let aged = touched.destroy_scope(2, &reflection, false);
    assert_eq!(touched.first_destroy_path(aged), PATH_FIRST[Path::Destroy as usize]);
    assert_eq!(touched.destroyed_in(2, part, aged), 16300e-9 + destroy_live(&reflection, part));
    assert_eq!(touched.destroyed(2, part), 0.0);
    assert!(matches!(touched.destroy_scope(2, &reflection, false), DestroyScope::Ordinary));
}

#[test]
fn workspace_lifetime_is_paid_once_at_the_first_exit() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let mut touched = Touched::new(Default::default());
    touched.set_prices(&reflection);
    let base = touched.moved(&reflection, part);
    let live = destroy_live(&reflection, part);
    touched.begin_frame(1);
    for id in 1..=4 {
        assert_eq!(touched.crossing(&reflection, id, part, Some(true)), base);
    }
    touched.begin_step();
    // The render and simulation steps of one frame share the age boundary.
    assert_eq!(touched.crossing(&reflection, 1, part, Some(false)), base);
    touched.begin_frame(2);
    touched.destroyed(0, part); // Warm this class's first destroy.
    assert_eq!(touched.destroyed(2, part), live);
    assert_eq!(touched.crossing(&reflection, 2, part, Some(false)), base);
    assert_eq!(touched.crossing(&reflection, 3, part, Some(false)), base + live);
    assert_eq!(touched.destroyed(3, part), 0.0);
    // Re-entry starts a new lifetime. A same-frame return to the pool is free of the age price.
    touched.crossing(&reflection, 3, part, Some(true));
    assert_eq!(touched.crossing(&reflection, 3, part, Some(false)), base);
    touched.crossing(&reflection, 3, part, Some(true));
    assert_eq!(touched.crossing(&reflection, 4, part, Some(false)), base + live);
    touched.begin_frame(3);
    touched.destroyed(0, part);
    assert_eq!(touched.destroyed(4, part), 0.0);
    assert_eq!(touched.crossing(&reflection, 3, part, Some(false)), base + live);
    assert_eq!(touched.crossing(&reflection, 5, part, None), base);
    assert_eq!(touched.crossing(&reflection, 5, part, Some(false)), base);
}

#[test]
fn part_decals_price_only_mature_siblings_and_keep_one_frame_of_intact_groups() {
    let reflection = Reflection::shared().unwrap();
    let part = reflection.class_id("Part").unwrap();
    let decal = reflection.class_id("Decal").unwrap();
    let texture = reflection.class_id("Texture").unwrap();
    let folder = reflection.class_id("Folder").unwrap();
    let host = crate::InstanceId { index: 1, generation: 3 };
    let kids = [(2, decal), (3, decal), (4, decal), (5, texture), (6, decal)];
    let mut t = Touched::new(Default::default());
    t.set_prices(&reflection);
    let enter = |t: &mut Touched| {
        for slot in 1..=5 {
            t.set_entered(slot, true);
        }
    };
    let detach = |t: &mut Touched| {
        enter(t);
        t.begin_frame(2);
        t.set_entered(6, true);
        let adjustment = t.part_decals(host, part, 9, kids.into_iter(), false);
        assert!((adjustment + 2.8e-6).abs() < 1e-14);
        for (index, class) in kids {
            t.crossing(&reflection, index, class, Some(false));
        }
    };
    enter(&mut t);
    assert_eq!(t.part_decals(host, part, 9, kids.into_iter(), true), 0.0);
    t.begin_frame(2);
    t.set_entered(6, true);
    assert_eq!(t.part_decals(host, folder, 9, kids.into_iter(), true), 0.0);
    assert_eq!(t.part_decals(host, part, 9, kids.into_iter().take(1), true), 0.0);
    let direct = t.part_decals(host, part, 9, kids.into_iter(), true);
    assert!((direct - (3.0 * 16e-9 - 2.8e-6)).abs() < 1e-14);
    t.begin_frame(1);
    detach(&mut t);
    t.begin_step();
    assert!((t.part_decals(host, part, 9, kids.into_iter(), true) - 48e-9).abs() < 1e-14);
    assert_eq!(t.part_decals(host, part, 9, kids.into_iter(), true), 0.0);
    // If a replication walk defers one child, at least two of the three mature Decals remain.
    t.begin_frame(1);
    detach(&mut t);
    assert!((t.part_decals(host, part, 9, kids.into_iter().skip(1), true) - 16e-9).abs() < 1e-14);
    for case in 0..5 {
        t.begin_frame(1);
        detach(&mut t);
        let mut target = host;
        let mut version = 9;
        match case {
            0 => t.begin_frame(3),
            1 => t.set_entered(host.index, true),
            2 => target.generation += 1,
            3 => version += 1,
            _ => { t.crossing(&reflection, host.index, part, None); }
        }
        assert_eq!(t.part_decals(target, part, version, kids.into_iter(), true), 0.0, "case {case}");
    }
}

#[test]
fn class_prices_table_matches_scalar_functions_bit_for_bit() {
    let reflection = Reflection::shared().unwrap();
    let table = ClassPrices::build(&reflection);
    const HANGS: [&str; 8] = ["Attachment", "ParticleEmitter", "Beam", "Trail", "Light", "Decal", "Texture", "DataModelMesh"];
    for class in 0..reflection.class_count() as ClassId {
        let i = class as usize;
        assert_eq!(table.kinds[i], ColdKind::of(&reflection, class), "kind mismatch for class {class}");
        assert_eq!(table.prices[i].to_bits(), cold_touch(&reflection, class).to_bits(), "cold_touch mismatch for class {class}");
        assert_eq!(table.class_prices[i][0].to_bits(), first_cloned(&reflection, class).to_bits());
        assert_eq!(table.class_prices[i][1].to_bits(), first_destroyed(&reflection, class).to_bits());
        assert_eq!(table.class_prices[i][2].to_bits(), clone_cold(&reflection, class).to_bits());
        assert_eq!(table.class_prices[i][3].to_bits(), destroy_live(&reflection, class).to_bits());
        assert_eq!(table.hangs[i], HANGS.iter().any(|k| reflection.is_a(class, k)));
        assert_eq!(table.emitters[i], reflection.is_a(class, "ParticleEmitter"));
        assert_eq!(table.reparented[i].to_bits(), reparented(&reflection, class).to_bits());
        assert_eq!(table.moved[i].to_bits(), moved(&reflection, class).to_bits());
        assert_eq!(table.cloned[i].to_bits(), cloned(&reflection, class).to_bits());
    }
}

/// Up to 1,500 instances a place is a small one, from 5,000 it is a game, and between the two a frame's first uses cost a mix.
#[test]
fn a_places_size_sets_what_a_frames_first_uses_cost() {
    assert_eq!([0, 1_017, 1_500, 3_250, 5_000, 70_000].map(place_weight), [0, 0, 0, 500, 1_000, 1_000]);
    assert_eq!([(1_500, true), (3_250, false), (3_250, true), (5_000, true)].map(|(instances, client)| place_of(instances, client)), [0, 500, 500 | 1 << 16, 1_000 | 1 << 16]);
    assert_eq!((FirstUses::at(0), FirstUses::at(1_000)), (SMALL_PLACE, GAME));
    let half = FirstUses::at(500);
    let prices = |uses: FirstUses| {
        let tables = [uses.table, uses.line, uses.few, uses.moved];
        let vm = [uses.closure, uses.proto, uses.code, uses.cfunc, uses.hostfunc, uses.rare_cfunc, uses.rare_hostfunc, uses.rare_proto, uses.data];
        let engine = [uses.engine.together, uses.engine.alone, uses.engine.more, uses.engine.apart, uses.engine.again, uses.engine.label, uses.engine.first];
        tables.into_iter().chain(vm).chain(engine).chain(uses.engine.emptied).collect::<Vec<f64>>()
    };
    let client = prices(FirstUses::at(1_000 | 1 << 16));
    for (((small, game), at), client) in prices(SMALL_PLACE).into_iter().zip(prices(GAME)).zip(prices(half)).zip(client) {
        assert!((at - (small + game) / 2.0).abs() < 1e-9, "{at} between {small} and {game}");
        assert!((client - game * GAME_CLIENT).abs() < 1e-9, "{client} on a client, {game} on its server");
    }
    // (the counters carry their place, and price what they counted by it)
    let mut counters: VmCounters = unsafe { std::mem::zeroed() };
    counters.coldcode = 1_000;
    for (weight, price) in [(0, SMALL_PLACE.code), (500, half.code), (1_000, GAME.code)] {
        counters.hostops[PLACE_SLOT] = weight;
        // (none of them ran: no data new to them)
        assert!((luau(&counters) * 1e6 - price).abs() < 1e-9, "a thousand first instructions, {} us at {price} ns", luau(&counters) * 1e6);
        assert!((cold_seconds(&counters) * 1e6 - price).abs() < 1e-9);
    }
}

/// A thousand joins of interned strings, with no new strings or conversions, against a thousand
/// other instructions of the allocation class. Each joins its operands once in either execution mode.
#[test]
fn joining_existing_strings_costs_work_even_without_an_allocation() {
    let mut c: Box<VmCounters> = Box::new(unsafe { std::mem::zeroed() });
    for (interpreted, native) in [(1000, 0), (0, 1000), (500, 500)] {
        c.ops[49] = interpreted;
        c.nativeops[49] = native;
        let join = counted(&c);
        c.ops.swap(49, 53);
        c.nativeops.swap(49, 53);
        let extra_us = (join - counted(&c)) * 1e6;
        assert!((27.86 + extra_us - 34.91).abs() < 0.01, "extra work for 1,000 joins: {extra_us} us");
        c.ops[53] = 0;
        c.nativeops[53] = 0;
    }
}

/// In a game an instruction whose data is new to the frame costs more: every one it runs, up to as many as it runs for the first time and
/// 32 for each table it touches first, frame by frame. A loop over the same data pays that once.
#[test]
fn new_data_makes_a_games_instructions_dearer_and_a_hot_loops_none() {
    let mut counters: Box<VmCounters> = Box::new(unsafe { std::mem::zeroed() });
    counters.hostops[PLACE_SLOT] = 1_000;
    let frame = |counters: &mut VmCounters, ran: u64, code: u64, tables: u64| {
        let (before, base) = (new_data(counters), luau(counters) - counted(counters));
        unsafe { settle_new_data(counters) };
        assert_eq!((new_data(counters), luau(counters) - counted(counters)), (before, base), "a frame's start moves nothing");
        counters.ops[6] += ran / 2;
        counters.nativeops[6] += ran - ran / 2;
        counters.coldcode += code;
        counters.coldtables += tables;
        let new = new_data(counters) - before;
        let priced = (luau(counters) - counted(counters) - base) * 1e9;
        assert!((priced - new as f64 * GAME.data).abs() < 1e-3, "{priced} ns for {new}");
        new
    };
    // (new code, a loop's first pass and the rest of it, a loop over new tables, nothing)
    let counted = [(100, 100, 0), (50_000, 100, 2), (50_000, 100, 2_000), (0, 0, 5)].map(|(ran, code, tables)| frame(&mut counters, ran, code, tables));
    assert_eq!(counted, [100, 164, 50_000, 0]);
    counters.hostops[PLACE_SLOT] = 0;
    assert_eq!(luau(&counters), super::counted(&counters), "a small place's instructions cost what they do");
}

/// In a game an instance's first touch costs the place's multiples, a member's first use a share of what it takes with emptied caches and a
/// path's first use the same as elsewhere; a profile books what was charged.
#[test]
fn a_games_first_uses_of_the_engine_cost_more() {
    let reflection = Reflection::shared().unwrap();
    let table = std::sync::Arc::new(ClassPrices::build(&reflection));
    let name = |name: &str| reflection.name_id(name).unwrap();
    let uses = |place: u64| {
        let mut touched = Touched::new(Default::default());
        touched.table = table.clone();
        let totals = std::rc::Rc::new(WorkKinds::default());
        touched.profile_work(Some(totals.clone()));
        touched.set_place(place);
        touched.begin_frame(3);
        let charged = [
            touched.first_use(MemberUse::Read, name("CFrame")),
            touched.first_use(MemberUse::Read, name("CFrame")),
            touched.first_use(MemberUse::Call, name("GetAttribute")),
            touched.first_write(name("Transparency"), false),
            touched.first_write(name("CFrame"), true),
            // (a part by itself, then the one made after it)
            touched.touch(5, 0, 100),
            touched.touch(6, 0, 101),
            touched.first_path(Path::Clone),
        ];
        let booked = totals.totals()[kind::COLD.trailing_zeros() as usize];
        assert!((booked - charged.iter().sum::<f64>()).abs() < 1e-12, "booked {booked} of {charged:?}");
        charged.map(|charge| charge * 1e6)
    };
    let [read, write, call] = AGAIN.map(|again| again * 1e6);
    let changed = AGAIN_CHANGED * 1e6 - write;
    let close = |found: [f64; 8], expected: [f64; 8]| assert!(found.iter().zip(expected).all(|(found, expected)| (found - expected).abs() < 1e-6), "{found:?} and {expected:?}");
    close(uses(0), [0.5 + read, read, 0.8 + call, 0.55 + write, 1.4 + write + changed, COLD_TOUCH_ALONE * 1e6, COLD_TOUCH * 1e6, 25.0]);
    let EngineUses { together, alone, again, emptied, .. } = GAME.engine;
    close(
        uses(1_000),
        [
            10.8 * emptied[0],
            read * again,
            14.6 * emptied[2],
            10.4 * emptied[1],
            45.0 * emptied[1],
            COLD_TOUCH_ALONE * 1e6 * alone,
            COLD_TOUCH * 1e6 * together,
            25.0,
        ],
    );
}

/// In a game an instance's attributes, children and place are misses of their own, each the first time a frame reads it; a small place
/// charges one only with the touch that found the instance alone.
#[test]
fn a_games_instance_pays_for_each_of_its_sides_once_a_frame() {
    let charged = |place: u64| {
        let mut touched = Touched::new(Default::default());
        touched.set_place(place);
        touched.begin_frame(3);
        let mut sides = Vec::new();
        let (alone, beside) = ((5, 100), (6, 101));
        for (index, serial) in [alone, beside] {
            touched.touch(index, 0, serial);
            let read = [Side::Attributes, Side::Attributes, Side::Place, Side::Children, Side::Place];
            sides.push(read.map(|side| touched.alone_more(1e-6, index, 0, side) * 1e6));
        }
        touched.begin_frame(4);
        sides.push([touched.alone_more(1e-6, 6, 0, Side::Attributes) * 1e6; 5]);
        sides
    };
    assert_eq!(charged(0), [[1.0, 0.0, 0.0, 0.0, 0.0], [0.0; 5], [0.0; 5]]);
    let EngineUses { more, apart, .. } = GAME.engine;
    let expected = [[more, 0.0, apart, apart, 0.0], [apart, 0.0, apart, apart, 0.0], [apart; 5]];
    for (found, expected) in charged(1_000).iter().zip(expected) {
        assert!(found.iter().zip(expected).all(|(found, expected)| (found - expected).abs() < 1e-9), "{found:?} and {expected:?}");
    }
}

#[test]
fn inserting_a_first_entry_warms_only_that_collection() {
    let mut touched = Touched::new(Default::default());
    touched.set_place(1_000);
    touched.begin_frame(5);
    touched.mark(3);
    touched.populated(3, Side::Attributes);
    assert_eq!(touched.alone_more(1e-6, 3, 0, Side::Attributes), 0.0);
    assert!(touched.alone_more(1e-6, 3, 0, Side::Children) > 0.0);
    touched.populated(3, Side::Attributes);
    assert_eq!(touched.alone_more(1e-6, 3, 0, Side::Children), 0.0);
    touched.begin_frame(6);
    touched.populated(3, Side::Children);
    assert_eq!(touched.alone_more(1e-6, 3, 0, Side::Children), 0.0);
    assert!(touched.alone_more(1e-6, 3, 0, Side::Attributes) > 0.0);
}

#[test]
fn newly_made_lists_and_attributes_are_hot_only_in_the_step_that_made_them() {
    let mut touched = Touched::new(Default::default());
    touched.set_place(1_000);
    touched.begin_frame(5);
    touched.made(3);
    touched.mark(4);
    for side in [Side::Children, Side::Attributes] {
        assert_eq!(touched.alone_more(1e-6, 3, 0, side), 0.0);
        assert!(touched.alone_more(1e-6, 4, 0, side) > 0.0);
    }
    assert!(touched.alone_more(1e-6, 3, 0, Side::Place) > 0.0);
    touched.begin_step();
    assert!(touched.alone_more(1e-6, 3, 0, Side::Children) > 0.0);
    assert!(touched.alone_more(1e-6, 3, 0, Side::Attributes) > 0.0);
    touched.made(3);
    touched.begin_frame(6);
    assert!(touched.alone_more(1e-6, 3, 0, Side::Children) > 0.0);
}

/// The profiler's labels cost by their names: each name's first in a frame, or after its render step, more, and a memory category more
/// where it takes over from another.
#[test]
fn a_profilers_label_costs_more_the_first_time_a_frame_uses_its_name() {
    let mut touched = Touched::new(Default::default());
    touched.begin_frame(5);
    let mut open = |label, name, other| touched.label(label, name, other);
    assert_eq!([open(Label::Profile, 1, false), open(Label::Profile, 2, false), open(Label::Profile, 1, false)], [LABEL + LABEL_FIRST, LABEL + LABEL_FIRST, LABEL]);
    assert_eq!(
        [open(Label::Memory, 1, true), open(Label::Memory, 1, false), open(Label::Memory, 1, true)],
        [MEMORY_LABEL_OTHER + MEMORY_LABEL_FIRST, MEMORY_LABEL, MEMORY_LABEL_OTHER]
    );
    touched.begin_step();
    assert_eq!(touched.label(Label::Profile, 1, false), LABEL + LABEL_FIRST);
    touched.set_place(1_000);
    touched.begin_frame(6);
    assert_eq!(touched.label(Label::Profile, 1, false), LABEL + LABEL_FIRST * GAME.engine.label);
}

/// What a playing client's render step used is cold again for what follows it in the frame, and still used lately.
#[test]
fn a_frames_second_part_starts_cold() {
    let mut touched = Touched::new(Default::default());
    touched.begin_frame(5);
    let first = touched.first_use(MemberUse::Read, 7);
    let again = touched.first_use(MemberUse::Read, 7);
    assert!(first > again && again > 0.0 && touched.first_use(MemberUse::Read, 7) == 0.0);
    assert!(touched.mark(3) && !touched.mark(3));
    assert!(touched.first_path(Path::Clone) > 0.0 && !touched.path_cold(Path::Clone));
    touched.begin_step();
    assert_eq!(touched.first_use(MemberUse::Read, 7), first);
    assert!(touched.path_cold(Path::Clone));
    assert!(touched.mark_moved(3) == LastTouch::FrameBefore, "moved in the render step");
    assert!(touched.mark_moved(3) == LastTouch::ThisFrame);
    touched.begin_frame(6);
    assert!(touched.mark_moved(3) == LastTouch::FrameBefore, "moved in the frame before");
    touched.begin_frame(8);
    assert!(touched.mark_moved(3) == LastTouch::Earlier, "not moved in the frame before");
}

/// A price that was measured is not reported as borrowed, a method's or a write's; one taken from a neighbour is.
#[test]
fn measured_prices_are_not_reported_as_borrowed() {
    for name in ["IsA", "GetPropertiesOfClass", "SetEntries", "GetEntries", "GetTranslator", "GetString", "SetEntry", "GetContents", "FormatByKey", "SetProperty", "GetProperty", "GetProperties", "GetStyleRules"] {
        assert_eq!(method_kinds(name), 0, "{name}");
    }
    for name in ["Shapecast", "GetTranslatorForLocaleAsync", "SetEntryValue", "NoMethodOfTheTable"] {
        assert_eq!(method_kinds(name), kind::DEFAULTED, "{name}");
    }
    assert_eq!(method("NoMethodOfTheTable"), CALL);
    let reflection = Reflection::shared().unwrap();
    assert_eq!(method_kinds_for(&reflection, reflection.class_id("Players").unwrap(), "GetPlayers"), 0);
    assert_eq!(method_kinds_for(&reflection, reflection.class_id("Team").unwrap(), "GetPlayers"), kind::DEFAULTED);
    let kinds = |class: &str, property: &str| write_kinds(&reflection, reflection.class_id(class).unwrap(), property, true, false);
    for (class, property) in [("Sound", "Volume"), ("Sound", "TimePosition"), ("AnimationTrack", "TimePosition"), ("AnimationTrack", "Looped"), ("Part", "Transparency")] {
        assert_eq!(kinds(class, property), 0, "{class}.{property}");
    }
    assert_eq!(kinds("Sound", "SoundId"), kind::DEFAULTED);
}
