//! Type-check the facade as an embedding application does, without importing any internal crate.

use std::{path::{Path, PathBuf}, rc::Rc, time::Instant};

use crate::luau::{Lua, Table};
use r_engine::{Emulator, Engine, InstanceId, launch::Host, record::{Recorder, batch_profile::Profiled, run::*}};
use serde_json::Value as Json;

#[test]
#[allow(clippy::type_complexity)]
fn run_entry_points_keep_their_host_signatures() {
    let _: fn(&[String], &Host) -> i32 = batch_cli;
    let _: fn(&[String], &Host, Profiled) -> i32 = batch_cli_with;
    let _: fn(&[String], Option<String>, bool, &Host, Instant) -> Result<(Done, Option<Vec<String>>), String> = batch_job;
    let _: fn(&Lua, &Rc<Engine>, Option<&Path>, f64, u32) -> Result<(), String> = begin_server;
    let _: fn(&Lua, &Rc<Engine>, Option<&Path>, f64, u32) -> Result<SessionCalls, String> = begin_session;
    let _: fn(&[String], &Host, bool) -> i32 = cli;
    let _: fn(&[String], &Host, bool) -> i32 = cli_in_process;
    let _: fn(&[String], bool) -> PathBuf = default_profile_dir;
    let _: fn(&RecordArgs, &Host, bool) -> Result<(Done, Emulator), String> = execute;
    let _: fn(&RecordArgs, &Host, bool, bool) -> Result<(Done, Emulator), String> = execute_with;
    let _: fn(&str, &[String], Instant) -> Result<(), String> = guard_process;
    let _: fn(&Path) -> (String, Option<PathBuf>) = harness_layout;
    let _: fn(fn() -> i32) -> i32 = on_run_stack;
    let _: fn(&[String], bool) -> Result<RecordArgs, String> = parse;
    let _: fn(&Lua, &Rc<Engine>) -> Table = players_context;
    let _: fn(&Path, &[String]) -> Vec<String> = project_module_lists;
    let _: fn(&RecordArgs, &Host) -> Result<Json, String> = record;
    let _: fn(Emulator) = release;
    let _: fn(&Lua, &Rc<Engine>, &RecordArgs, Option<&Recorder>) -> Result<Ran, String> = run;
    let _: fn(&RecordArgs, &Host) -> Result<Json, String> = run_only;
    let _: fn(&Engine) -> bool = server_entry_kept;
    let _: fn(&RecordArgs, &Host, bool, Done) -> Done = timing_checked;
    let _: fn(&[String], &Host) -> Result<Json, String> = warm;
}

#[test]
fn layout_and_clock_are_available_through_the_library() {
    use r_engine::{ClassId, Reflection, cost, gui::{layout::{install, pages, pass, record}, text::TextLayouter}};

    let _: fn(&Reflection, ClassId) -> f64 = cost::cold_touch;
    let _: fn(&Reflection, &str) -> Option<ClassId> = r_engine::project::resolve_mount_class;
    let Reflection { version, classes, .. } = Reflection::default();
    assert!(version.is_empty() && classes.is_empty());
    let _: fn(&Engine, InstanceId) = install::ensure;
    let _: fn(&Engine, InstanceId, i64) -> bool = pages::step;
    let _: fn(&record::Record) -> (f64, f64) = record::absolute_position;
    let _: fn(&pass::Pass<'_>) = |pass| {
        let _: &dyn TextLayouter = pass.text;
    };
    let _: fn(&Lua, &Rc<Engine>, f64) -> crate::luau::Result<()> = r_engine::scheduler::in_services::heartbeat_handlers;
}

#[test]
fn property_info_passes_over_keeps_value_coercions() {
    use std::{borrow::Cow, cell::RefCell};
    use r_engine::{Value, reflection::{PropertyInfo, Reflection}};

    let _: fn(&PropertyInfo, &Value) -> bool = PropertyInfo::passes_over;
    let reflection = Reflection::load().expect("reflection");
    let property = reflection
        .properties
        .iter()
        .find(|info| info.refuses.passes_over(f64::NAN) && !info.refuses.passes_over(0.5))
        .expect("a property refusing NaN");
    let mut value = Value::Number(0.5);
    let reference = &value;
    let boxed = Box::new(value.clone());
    let shared = Rc::new(value.clone());
    let cell = RefCell::new(value.clone());
    assert!(!property.passes_over(&value));
    assert!(!property.passes_over(&reference));
    assert!(!property.passes_over(&boxed));
    assert!(!property.passes_over(&shared));
    assert!(!property.passes_over(&cell.borrow()));
    assert!(!property.passes_over(&Cow::Borrowed(&value)));
    {
        let mut_ref: &mut Value = &mut value;
        assert!(!property.passes_over(&mut_ref));
    }
    assert!(property.passes_over(&Box::new(Value::Number(f64::NAN))));
}
