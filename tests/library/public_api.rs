//! What a library user wrote against main's public API keeps compiling: an exhaustive `ScriptSource` literal (its six fields) and
//! moving `options` out of an owned `Engine` (nothing the engine keeps for itself makes it a type with a drop of its own).

use r_engine::{Engine, Options, dom::ScriptSource};

/// An owned Engine gives up its options by a move
fn options_of(engine: Engine) -> Options {
    engine.options
}

#[test]
fn mains_public_expressions_still_compile() {
    let source = ScriptSource { source: None, pinned_source: None, pinned_file: None, pinned_hash: None, source_path: None, stand_in: None };
    assert!(source.source.is_none() && source.stand_in.is_none());
    let engine = Engine::new(Options::default()).unwrap();
    let engine = std::rc::Rc::try_unwrap(engine).ok().expect("the only reference");
    assert_eq!(options_of(engine).identity, Options::default().identity);
}

/// A GUI object's brick colour reads a NaN as Medium stone grey. A part stores that channel as zero.
#[test]
fn the_two_brick_colour_readers_keep_their_public_paths() {
    use r_engine::{derived::in_base::{nearest_brick_color, part_brick_color}, value::Value};
    use rbx_dom_weak::types::{BrickColor, Color3, Variant};

    let color = Value::Color3(Color3::new(f32::NAN, 0.0, 0.0));
    assert!(matches!(nearest_brick_color(Some(&color)), Value::Dom(v) if *v == Variant::BrickColor(BrickColor::MediumStoneGrey)));
    assert!(matches!(part_brick_color(Some(&color)), Value::Dom(v) if *v == Variant::BrickColor(BrickColor::ReallyBlack)));
}

#[test]
fn the_work_clock_prices_are_available_together() {
    use r_engine::{ClassId, Reflection};
    use r_engine::cost::{
        ANCESTOR_CLASS, ANCESTOR_WHICH, CLONE_ATTRIBUTE, CLONE_FOLDER, CLONE_LEAF_EMITTER, CLONE_WIDGET,
        ATTRIBUTE_ALONE, ATTRIBUTE_CHANGED, ATTRIBUTE_LACKING, ATTRIBUTE_LISTED, ATTRIBUTE_OUT_OF_DATA_MODEL, ATTRIBUTE_SAME, CHILD_ALONE, FIND_ALONE,
        CONNECT_FAILED_LOGGED, CONNECT_PROPERTY, DISCONNECT, FRAME_TIME_READ, INDIRECT_DESCENDANT, LIST_ALONE, LISTED_ALONE, OS_CLOCK, PROPERTY_SIGNAL,
        GET_STYLED_BLANK, GET_STYLED_PSEUDO, GET_STYLED_REACHED,
        GET_STYLED_UNSTYLED_NAME, GUI_COLOUR, GUI_IMAGE, GUI_NAME, GUI_PLAIN, ISA_NAMECALL, PARENT_LOOSE_EMITTER, Place,
        PIVOT_BASE, PIVOT_CARRIED, PIVOT_DESCENDANT, PIVOT_KEPT, PIVOT_LOOSE, PIVOT_OFFSET_MODEL, PIVOT_OFFSET_PART, PIVOT_PART, PIVOT_SINGLE,
        PRELOAD_CALL, PRELOAD_EMITTER, PRELOAD_FETCH, PRELOAD_FIRST_SOUND, PRELOAD_IMAGE, PRELOAD_LOOKED, PRELOAD_MESH, PRELOAD_SOUND,
        READ_CHILD_EXTRA, READ_INSTANCE_EXTRA, READ_STRING_EXTRA, REQUIRE_LOADED, REQUIRE_LOADED_BYTE,
        SCALE_ATTACHMENT, SCALE_JOINT, SCALE_PART_LOOSE, SCALE_PART_PLACED, SCALE_SCANNED,
        SERVER_TREE_DESCENDANT, TAG_STYLED,
        ancestor_class, find_class, first_sequence_track, font_setter, name_by_place, name_write, nested_list, prepare_module, prepare_sequence,
        read_property_extra, read_value, relationship, required, text_input, unloaded_sound_write, write_by_place,
    };

    let _: [f64; 5] = [ANCESTOR_CLASS, ANCESTOR_WHICH, CLONE_LEAF_EMITTER, PARENT_LOOSE_EMITTER, ISA_NAMECALL];
    let _: [f64; 4] = [CLONE_ATTRIBUTE, CLONE_FOLDER, CLONE_WIDGET, SERVER_TREE_DESCENDANT];
    let _: [f64; 6] = [CONNECT_FAILED_LOGGED, CONNECT_PROPERTY, DISCONNECT, FRAME_TIME_READ, INDIRECT_DESCENDANT, OS_CLOCK];
    let _: [f64; 3] = [LIST_ALONE, LISTED_ALONE, PROPERTY_SIGNAL];
    let _: [f64; 4] = [ATTRIBUTE_ALONE, ATTRIBUTE_LACKING, CHILD_ALONE, FIND_ALONE];
    let _: [f64; 4] = [ATTRIBUTE_CHANGED, ATTRIBUTE_LISTED, ATTRIBUTE_OUT_OF_DATA_MODEL, ATTRIBUTE_SAME];
    let _: fn(usize, usize) -> f64 = nested_list;
    let _: fn(usize) -> f64 = relationship;
    let _: fn(Option<&r_engine::Value>) -> f64 = read_value;
    let _: fn(&str) -> f64 = read_property_extra;
    let _: [f64; 3] = [READ_CHILD_EXTRA, READ_INSTANCE_EXTRA, READ_STRING_EXTRA];
    let _: [f64; 9] = [PIVOT_BASE, PIVOT_CARRIED, PIVOT_DESCENDANT, PIVOT_KEPT, PIVOT_LOOSE, PIVOT_OFFSET_MODEL, PIVOT_OFFSET_PART, PIVOT_PART, PIVOT_SINGLE];
    let _: [f64; 5] = [SCALE_ATTACHMENT, SCALE_JOINT, SCALE_PART_LOOSE, SCALE_PART_PLACED, SCALE_SCANNED];
    let _: [f64; 2] = REQUIRE_LOADED;
    let _: f64 = REQUIRE_LOADED_BYTE;
    let _: fn(usize, bool) -> f64 = required;
    let _: fn(&[u8]) -> f64 = prepare_module;
    let _: fn(bool, bool, Option<bool>, bool) -> f64 = unloaded_sound_write;
    let _: [f64; 8] = [PRELOAD_CALL, PRELOAD_EMITTER, PRELOAD_FETCH, PRELOAD_FIRST_SOUND, PRELOAD_IMAGE, PRELOAD_LOOKED, PRELOAD_MESH, PRELOAD_SOUND];
    let _: [f64; 5] = [GET_STYLED_BLANK, GET_STYLED_PSEUDO, GET_STYLED_REACHED, GET_STYLED_UNSTYLED_NAME, TAG_STYLED];
    let _: [[[f64; 4]; 2]; 4] = [GUI_COLOUR, GUI_IMAGE, GUI_NAME, GUI_PLAIN];
    let _: fn(usize, usize, bool, bool) -> f64 = ancestor_class;
    let _: fn(usize, usize, usize) -> f64 = find_class;
    let _: fn(bool, bool) -> f64 = font_setter;
    let _: fn(usize, bool) -> f64 = text_input;
    let _: [fn(usize, usize) -> f64; 2] = [prepare_sequence, first_sequence_track];
    let _: fn(&str, bool) -> Option<f64> = name_write;
    type Price = (Place, [f64; 4]);
    let _: fn(&Reflection, ClassId, bool) -> Option<Price> = name_by_place;
    let _: fn(&Reflection, ClassId, &str, bool, [f64; 2]) -> Price = write_by_place;
}
