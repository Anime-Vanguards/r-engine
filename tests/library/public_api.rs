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
        ANCESTOR_CLASS, ANCESTOR_WHICH, CLONE_LEAF_EMITTER, GET_STYLED_BLANK, GET_STYLED_PSEUDO, GET_STYLED_REACHED,
        GET_STYLED_UNSTYLED_NAME, GUI_COLOUR, GUI_IMAGE, GUI_NAME, GUI_PLAIN, ISA_NAMECALL, PARENT_LOOSE_EMITTER, Place, TAG_STYLED,
        ancestor_class, find_class, first_sequence_track, font_setter, name_by_place, name_write, prepare_sequence, text_input, write_by_place,
    };

    let _: [f64; 5] = [ANCESTOR_CLASS, ANCESTOR_WHICH, CLONE_LEAF_EMITTER, PARENT_LOOSE_EMITTER, ISA_NAMECALL];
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
