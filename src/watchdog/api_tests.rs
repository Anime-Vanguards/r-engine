/// The public functions main had keep their signatures: `cap_seconds` answers a number by the unchecked rule (the checked one is
/// `checked_cap_seconds`), and the require primitives take a VM, the realm being the runner's own (modules.rs require_begin_in)
#[test]
fn the_public_cap_and_require_signatures_stay_as_they_were() {
    let cap: fn(Option<f64>, f64) -> f64 = super::cap_seconds;
    assert_eq!(cap(Some(5.0), 1.0), 5.0);
    assert!(super::checked_cap_seconds(Some(f64::NAN), 1.0).is_err());
    assert_eq!(super::checked_cap_seconds(Some(0.0), 1.0), Ok(0.0));
    type Begin = fn(&mlua::Lua, &std::rc::Rc<crate::Engine>, (mlua::Value, mlua::Value, crate::lua::modules::Vm)) -> mlua::Result<mlua::MultiValue>;
    type Run = fn(&mlua::Lua, &std::rc::Rc<crate::Engine>, (mlua::Function, mlua::Value, crate::lua::modules::Vm)) -> mlua::Result<mlua::MultiValue>;
    let _begin: Begin = crate::lua::modules::require_begin;
    let _run: Run = crate::lua::modules::require_run;
}
