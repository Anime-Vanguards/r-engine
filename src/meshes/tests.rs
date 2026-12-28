#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
#[allow(unused_imports)]
use r_engine::world::physics::terrain::RangesInMotion as _;
use super::*;

#[test]
fn merge_vertices_moves_each_corner_one_step_in_slot_order() {
    let mut mesh = Mesh::default();
    let [a, b, c, d, e] = [0.0, 0.75, 1.5, 0.75, 1.5].map(|x| mesh.positions.add(Vec3::X * x));
    let first = mesh.new_face(&[a, b, c]);
    let f = mesh.faces.add(first);
    let second = mesh.new_face(&[b, d, e]);
    let g = mesh.faces.add(second);
    let (map, compared) = mesh.merge_vertices(1.0);
    let id = |v| mesh.positions.id(VERTEX, v);
    assert_eq!(compared, 5);
    assert_eq!(map, [(id(b), id(a)), (id(c), id(b)), (id(d), id(a)), (id(e), id(b))]);
    assert_eq!(mesh.corners_of(a), [(g, 1), (f, 1), (g, 0), (f, 0)]);
    assert_eq!(mesh.corners_of(b), [(g, 2), (f, 2)]);
    mesh.merge_vertices(1.0);
    assert_eq!(mesh.corners_of(a), [(f, 2), (g, 2), (g, 1), (f, 1), (g, 0), (f, 0)]);
}

/// mlua hands a whole Luau number over as its Integer when it fits one, else as a Number. Its Integer is 64 bits on
/// most targets but 32 on wasm32 (a browser build), where every id past 2^31 (each EditableMesh id) arrives as a
/// Number: the id readers give the same id from either.
#[test]
fn mesh_ids_read_the_same_from_an_integer_or_a_number() {
    let lua = Lua::new();
    let engine = Engine::new(crate::Options::default()).expect("engine");
    let mut mesh = Mesh::default();
    let vertex = mesh.positions.add(Vec3::ZERO);
    let vertex_id = mesh.positions.id(VERTEX, vertex) as i64;
    assert!(vertex_id > i64::from(i32::MAX), "a vertex id is past 32 bits: {vertex_id}");
    let ids = [0, 1, -1, i64::from(i32::MAX), i64::from(i32::MAX) + 1, i64::from(i32::MIN), vertex_id, (7 << 32) | 0xffff_ffff, 1 << 53, -(1 << 53), 1 << 62, i64::MIN];
    let mut integers = 0;
    for id in ids {
        let number = LuaValue::Number(id as f64);
        assert_eq!(int64_arg(&engine, &Args::new(LuaMultiValue::from_iter([number.clone()])), 0).ok(), Some(id), "int64 {id}");
        assert_eq!(element_id(&lua, &number, "M", "ids", 1).ok(), Some(id), "element {id}");
        let vertex_of_number = face_vertex(&mesh, &number).ok();
        assert_eq!(vertex_of_number, (id == vertex_id).then_some(vertex), "face vertex {id}");
        // (the Integer arm only where this target's Integer holds the id)
        let Some(integer) = id.try_into().ok().map(LuaValue::Integer) else { continue };
        integers += 1;
        assert_eq!(int64_arg(&engine, &Args::new(LuaMultiValue::from_iter([integer.clone()])), 0).ok(), Some(id), "int64 {id}");
        assert_eq!(element_id(&lua, &integer, "M", "ids", 1).ok(), Some(id), "element {id}");
        assert_eq!(face_vertex(&mesh, &integer).ok(), vertex_of_number, "face vertex {id}");
    }
    assert!(integers >= 5, "{integers} ids as Integers");
}

#[cfg(feature = "meshes")]
#[test]
fn compact_for_standby_sheds_decoded_meshes_and_preserves_seen_keys() {
    let engine = Engine::new(crate::Options::default()).expect("engine");
    let uri = "rbxassetid://999888777";
    let key = asset_key(&engine, uri);
    extension(&engine).assets.borrow_mut().insert(key.clone(), Arc::new(Mesh::default()));
    assert!(asset_seen(&engine, &key));
    compact_for_standby(&engine);
    assert!(extension(&engine).assets.borrow().is_empty());
    assert!(asset_seen(&engine, &key), "shed key must remain marked seen for wait parity");
    assert!(!fetching(&engine, uri, false), "shed key must not appear as fetching");
}

/// An id that is no finite number reads as 0, as any int64 argument of a client does
#[test]
fn a_mesh_id_that_is_no_number_is_the_id_0() {
    let engine = Engine::new(crate::Options::default()).expect("engine");
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(int64_arg(&engine, &Args::new(LuaMultiValue::from_iter([LuaValue::Number(number)])), 0).ok(), Some(0), "{number}");
    }
}
