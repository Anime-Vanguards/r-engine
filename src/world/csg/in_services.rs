//! Solid modelling methods join the model operations to the engine's mesh loader.

use super::*;
use crate::behaviors::lua::Args;
use crate::behaviors::lua::Ret;
use crate::behaviors::services::in_engine::method;
use crate::behaviors::services::in_engine::Behaviors;
use crate::luau::prelude::*;
use std::rc::Rc;

/// The operands of a call, `main` first: each MeshPart's mesh is read from its file before the engine's state is borrowed (an
/// asset's may be fetched), and what is not emulated is reported once the borrow ends
fn solids(lua: &Lua, engine: &Engine, ids: &Ids, main: InstanceId, others: &[InstanceId]) -> Result<(Solid, Vec<Solid>), Flow> {
    let parts: Vec<InstanceId> = std::iter::once(main).chain(others.iter().copied().filter(|&other| other != main)).collect();
    let uris: Vec<Option<String>> = {
        let state = engine.state.borrow();
        parts.iter().map(|&part| mesh_uri(engine, &state, ids, part)).collect()
    };
    let meshes: Vec<Option<UvTriangles>> = uris.iter().map(|uri| uri.as_deref().and_then(|uri| crate::behaviors::meshes::uv_triangles(engine, uri))).collect();
    let mut missing = Vec::new();
    let solids = {
        let state = engine.state.borrow();
        parts.iter().zip(meshes).map(|(&part, mesh)| solid_of(engine, &state, ids, part, mesh, &mut missing)).collect::<Result<Vec<_>, _>>()?
    };
    for class in missing {
        engine.missing(lua, &class, "solid modelling with its own geometry").map_err(Flow::Error)?;
    }
    let mut solids = solids.into_iter();
    let main = solids.next().ok_or_else(|| err("Argument 1 missing or nil"))?;
    Ok((main, solids.collect()))
}

/// BasePart:UnionAsync, SubtractAsync, IntersectAsync(parts, collisionfidelity?, renderFidelity?)
fn run(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args, operation: Operation) -> Ret {
    // (a Studio 0.751 play test's client refuses all three with these words; its server runs them: recordings of
    // studio_base_part_edges, 2026-12-18)
    if engine.options.run_context == crate::behaviors::RunContext::Client {
        return Err(err("CSG API can only be called from the Server."));
    }
    let mut ids = ids(engine)?;
    let others = instances_of(args.get(1));
    ids.meshed = meshed(engine, id, &others);
    let fidelities: Fidelities = [
        (ids.collision, fidelity(engine, args.get(2), "CollisionFidelity", "Default")),
        (ids.render, fidelity(engine, args.get(3), "RenderFidelity", "Automatic")),
        (ids.render, None),
    ];
    let (main, rest) = solids(lua, engine, &ids, id, &others)?;
    let Some((placed, size, shell)) = operate(operation, &main, &rest) else {
        // (a subtraction that leaves nothing answers nil, no error: a Studio 0.751 server, studio_base_part_edges; the page's
        // "it will fail")
        engine.state.borrow_mut().sched.schedule_call(crate::behaviors::scheduler::TimerKind::Delay, 0.0, lua.current_thread()?, vec![Value::Nil]);
        return Err(Flow::Yield);
    };
    let result = make(engine, &ids, operation, id, (&placed, size), &shell, &fidelities)?;
    // (the reference's methods yield: the result comes back on the next resumption)
    engine.state.borrow_mut().sched.schedule_call(crate::behaviors::scheduler::TimerKind::Delay, 0.0, lua.current_thread()?, vec![Value::Instance(result)]);
    Err(Flow::Yield)
}

/// GeometryService:UnionAsync, SubtractAsync, IntersectAsync(part, parts, options?): an array of results, each in the main part's
/// frame; the options' CollisionFidelity, RenderFidelity, FluidFidelity and SplitApart ("Default is true (split)")
fn run_service(lua: &Lua, engine: &Rc<Engine>, args: &Args, operation: Operation) -> Ret {
    let mut ids = ids(engine)?;
    let Some(id) = crate::behaviors::lua::raw::instance_id(args.get(1)) else { return Err(err("Argument 1 missing or nil")) };
    let others = instances_of(args.get(2));
    ids.meshed = meshed(engine, id, &others);
    let option = |key: &str| match args.get(3) {
        LuaValue::Table(table) => table.lookup(key).unwrap_or(LuaValue::Nil),
        _ => LuaValue::Nil,
    };
    let split = !matches!(option("SplitApart"), LuaValue::Boolean(false));
    let fidelities: Fidelities = [
        (ids.collision, fidelity(engine, &option("CollisionFidelity"), "CollisionFidelity", "Default")),
        (ids.render, fidelity(engine, &option("RenderFidelity"), "RenderFidelity", "Automatic")),
        (ids.fluid.unwrap_or(ids.render), ids.fluid.and_then(|_| fidelity(engine, &option("FluidFidelity"), "FluidFidelity", "Automatic"))),
    ];
    let (main, rest) = solids(lua, engine, &ids, id, &others)?;
    let Some(bodies) = operate_in_place(operation, &main, &rest, split) else {
        return Err(err("The solid modelling operation made empty geometry"));
    };
    let mut results = Vec::with_capacity(bodies.len());
    for (size, shell) in &bodies {
        results.push(make(engine, &ids, operation, id, (&main.frame, *size), shell, &fidelities)?);
    }
    let list = lua.create_table()?;
    for (index, result) in results.into_iter().enumerate() {
        list.raw_put(index + 1, crate::behaviors::lua::instance_value(lua, engine, result)?)?;
    }
    engine.state.borrow_mut().sched.schedule_call(crate::behaviors::scheduler::TimerKind::Delay, 0.0, lua.current_thread()?, vec![Value::Lua(Box::new(LuaValue::Table(list)))]);
    Err(Flow::Yield)
}

#[doc(hidden)]
pub fn install(engine: &Rc<Engine>, behaviors: &mut Behaviors) {
    let reflection = engine.reflection.clone();
    let operations = [("UnionAsync", Operation::Union), ("SubtractAsync", Operation::Subtract), ("IntersectAsync", Operation::Intersect)];
    for (class, on_service) in [("BasePart", false), ("GeometryService", true)] {
        let Some(class) = reflection.class_id(class) else { continue };
        for (method_name, operation) in operations {
            let Some(name) = reflection.name_id(method_name) else { continue };
            if on_service {
                behaviors.add_method(class, name, method(move |lua, engine, _, args| run_service(lua, engine, args, operation)));
            } else {
                behaviors.add_method(class, name, method(move |lua, engine, id, args| run(lua, engine, id, args, operation)));
            }
        }
    }
}
