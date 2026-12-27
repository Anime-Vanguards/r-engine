use super::*;
use serde_json::json;

/// A failed assertion says what failed, in which job and script, and writes the batch's results so far, then stops the
/// process as before. (A child process runs into an assertion of the VM's on purpose: an `api_check` of lua_settop.)
#[test]
fn an_assertion_says_what_failed_where_and_writes_the_finished_jobs_before_it_stops() {
    if std::env::var_os("R_ENGINE_VM_ASSERT_TEST_CHILD").is_none() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.args(["--exact", "vm_assert::tests::an_assertion_says_what_failed_where_and_writes_the_finished_jobs_before_it_stops", "--nocapture"]);
        child.env("R_ENGINE_VM_ASSERT_TEST_CHILD", "1");
        let output = child.output().unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert!(!output.status.success(), "the child went on past the assertion\n{stdout}\n{stderr}");
        #[cfg(windows)]
        assert_eq!(output.status.code(), Some(0x8000_0003_u32 as i32), "{stderr}");
        let reported = stderr.lines().find(|line| line.starts_with("r-engine: Luau assertion failed: ")).unwrap_or_else(|| panic!("no assertion line\n{stderr}"));
        assert!(reported.contains(" at ") && reported.contains("lapi.cpp:") && reported.ends_with("; job assert-job"), "{reported}");
        assert!(stderr.lines().any(|line| line == "r-engine: Luau assertion failed in script Assert:3"), "{stderr}");
        let payload = stdout.lines().find(|line| line.starts_with("{\"results\"")).unwrap_or_else(|| panic!("no results\n{stdout}"));
        let payload: Json = serde_json::from_str(payload).unwrap();
        let results = payload["results"].as_array().unwrap();
        assert_eq!(results[0], json!({ "id": "done", "code": 0, "summary": "kept" }));
        assert_eq!((&results[1]["id"], &results[1]["code"]), (&json!("assert-job"), &json!(1)));
        assert!(results[1]["error"].as_str().unwrap().starts_with("not finished: the process stopped at a Luau assertion ("), "{payload}");
        return;
    }
    // (the child: a batch whose first job finished and whose second runs a script that reaches the assertion)
    let results: Results = Arc::new(Mutex::new(vec![Some(crate::packed::Packed::of(&json!({ "id": "done", "code": 0, "summary": "kept" }).to_string())), None]));
    let _batch = batch_results(&results, &["done".to_string(), "assert-job".to_string()]);
    let _job = Job::enter("assert-job");
    let engine = crate::Engine::new(crate::Options::default()).expect("engine");
    let lua = mlua::Lua::new();
    crate::lua::start(&lua, &engine).expect("start");
    let script = {
        let mut state = engine.state.borrow_mut();
        let class = engine.reflection.class_id("ModuleScript").unwrap();
        crate::instance::create_named(&mut state, &engine.reflection, class, "Assert")
    };
    let env = crate::lua::modules::environment(&lua, &engine, script).expect("environment");
    // SAFETY: a deliberate api_check failure: the VM asserts before lua_settop touches the stack
    let broken = lua.create_function(|lua, ()| unsafe { lua.exec_raw::<()>((), |state| mlua::ffi::lua_settop(state, -1000)) }).unwrap();
    env.raw_set("Break", broken).unwrap();
    let function = lua.load("local Before = 1\nlocal After = Before + 1\nBreak()\n").set_name("=Assert").set_environment(env).into_function().unwrap();
    let _ = crate::lua::globals::call(&lua, &engine, function, mlua::MultiValue::new());
    unreachable!("the VM went on past its assertion");
}
