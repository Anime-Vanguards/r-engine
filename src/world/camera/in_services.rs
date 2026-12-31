//! The `world::camera` operations compiled in `r-engine`.

use super::*;
use crate::behaviors::lua::convert;
use glam::Vec3;
use crate::luau::prelude::*;
use rbx_dom_weak::types as dom;
use std::rc::Rc;
use super::super::method;
use crate::behaviors::lua::instance_id;

/// Makes `camera` the CurrentCamera (none for nil). When that changes it, every other Camera that is a child of the Workspace is
/// parented to nil, in child order, after the Workspace's Changed (in play mode: edit mode keeps the plain write).
fn make_current(engine: &Engine, camera: Option<InstanceId>) {
    let workspace = engine.world().workspace;
    let hooks = engine.hooks.borrow();
    let mut state = engine.state.borrow_mut();
    let value = camera.map_or(Value::Nil, Value::Instance);
    if !core::raw_set(&mut state, &engine.reflection, &hooks, workspace, K::CurrentCamera as NameId, value) || engine.options.edit_mode() {
        return;
    }
    let Some(camera) = camera else { return };
    let others: Vec<InstanceId> =
        state.dom.children_of(workspace).iter().copied().filter(|&child| child != camera && engine.reflection.is_a(state.dom.at(child).class, "Camera")).collect();
    for other in others {
        let _ = core::set_parent(&mut state, &engine.reflection, &hooks, other, None);
    }
}

/// After the PostSimulation handlers: a CurrentCamera that is nil or not in the Workspace gives way to the Workspace's first
/// Camera child, or else to a new Camera named "Camera" put in the Workspace, which has the window for its viewport at once.
fn settle_current(engine: &Engine) {
    let workspace = engine.world().workspace;
    // (a server's camera for a CurrentCamera that left the Workspace has 800 x 600, for one written nil 1 x 1: viewport_size)
    let replaced = current(engine).is_some();
    let picked = {
        let state = engine.state.borrow();
        if current(engine).is_some_and(|camera| state.dom.is_descendant_of(camera, workspace)) {
            return;
        }
        state.dom.children_of(workspace).iter().copied().find(|&child| engine.reflection.is_a(state.dom.at(child).class, "Camera"))
    };
    let camera = match picked {
        Some(camera) => camera,
        None => {
            let Some(class) = engine.reflection.class_id("Camera") else { return };
            let cframe = cframe_name(engine);
            let hooks = engine.hooks.borrow();
            let mut state = engine.state.borrow_mut();
            let camera = core::create_named(&mut state, &engine.reflection, class, "Camera");
            if state.cameras.nil_written {
                let (sine, cosine) = AFTER_NIL;
                let rows = dom::Matrix3::new(dom::Vector3::new(1.0, 0.0, -0.0), dom::Vector3::new(-0.0, cosine, sine), dom::Vector3::new(0.0, -sine, cosine));
                let look = Value::Dom(Rc::new(dom::Variant::CFrame(dom::CFrame::new(dom::Vector3::new(0.0, 20.0, 20.0), rows))));
                core::raw_set_silent(&mut state, &engine.reflection, camera, cframe, look);
            }
            if replaced || !engine.options.server() {
                state.cameras.screened.insert(camera);
            }
            if core::set_parent(&mut state, &engine.reflection, &hooks, camera, Some(workspace)).is_err() {
                return;
            }
            camera
        }
    };
    make_current(engine, Some(camera));
}

pub fn install(engine: &Rc<Engine>) {
    let Some(camera) = engine.reflection.class_id("Camera") else { return };
    let mut behaviors = engine.behaviors.borrow_mut();
    let mut add = |member: &str, f: super::super::MethodFn| {
        if let Some(name) = engine.reflection.name_id(member) {
            behaviors.add_method(camera, name, f);
        }
    };
    add("WorldToViewportPoint", method(|_, engine, id, args| {
        let (at, visible) = view(engine, id).project(vector3_argument(engine, args, 1)?);
        Ok(point(at, visible)?)
    }));
    add("WorldToScreenPoint", method(|_, engine, id, args| {
        let (at, visible) = view(engine, id).project(vector3_argument(engine, args, 1)?);
        let at = match screen_inset(engine, id) {
            Some(inset) => at - Vec3::new(0.0, inset, 0.0),
            None => at,
        };
        Ok(point(at, visible)?)
    }));
    add("ViewportPointToRay", method(|lua, engine, id, args| {
        let (x, y, depth) = ray_arguments(lua, engine, args)?;
        Ok(ray(lua, view(engine, id).ray(x, y, depth))?)
    }));
    add("ScreenPointToRay", method(|lua, engine, id, args| {
        let (x, y, depth) = ray_arguments(lua, engine, args)?;
        let y = screen_inset(engine, id).map_or(y, |inset| y + inset);
        Ok(ray(lua, view(engine, id).ray(x, y, depth))?)
    }));
    install_methods(engine, &mut add);
    super::super::camera_fov::install(engine, &mut behaviors, camera);
    super::super::camera_moves::install(engine, &mut behaviors, camera);
    if let Some(name) = engine.reflection.name_id("NearPlaneZ") {
        behaviors.add_getter(camera, name, Rc::new(|_, engine, id| Ok(LuaValue::Number(-f64::from(near_plane(engine, id))))));
    }
    let name = |name: &str| engine.reflection.name_id(name);
    if let (Some(frame), Some(fov), Some(kept_cframe), Some(kept_fov)) =
        (engine.reflection.class_id("ViewportFrame"), name("FieldOfView"), name("CameraCFrame"), name("CameraFieldOfView"))
    {
        engine.state.borrow_mut().cameras.view_names = Some(in_kinds::ViewNames { frame, camera, cframe: cframe_name(engine), fov, kept_cframe, kept_fov });
    }
    // FieldOfView stays within 1 to 120 degrees, and a NaN written leaves it as it was (measured on a new camera and the
    // CurrentCamera: 0.5, -0, 1e-40 and -inf read 1, 120.5 and inf 120, a string that is no number 1 as it reads 0; a tween
    // past 120 ends at 120, and writing 200 at 120 fires no Changed)
    if let Some(name) = engine.reflection.name_id("FieldOfView")
        && let Some(info) = engine.reflection.class_property(camera, name).cloned()
    {
        behaviors.add_setter(
            camera,
            name,
            Rc::new(move |lua, engine, id, value| {
                if let Value::Number(degrees) = convert::coerce(lua, engine, &info, &value)?
                    && !degrees.is_nan()
                {
                    // (a client keeps radians and reads them back: stored is what it reads, 11.000000953674316 for 11, the radians
                    // kept beside it; a write of a number whose radians the camera holds changes nothing and fires no Changed:
                    // camera_fov.rs)
                    let radians = degrees.clamp(1.0, 120.0) as f32 * std::f32::consts::PI / 180.0;
                    if super::super::camera_fov::radians(&engine.state.borrow(), name, id).to_bits() != radians.to_bits() {
                        super::super::camera_fov::keep(&mut engine.state.borrow_mut(), &engine.reflection, &engine.hooks.borrow(), id, name, radians);
                    }
                }
                Ok(())
            }),
        );
    }
    if let Some(workspace) = engine.reflection.class_id("Workspace") {
        // (a script's write: nil or a Camera, anywhere, destroyed too; the cast is before this, convert.rs cast_instance)
        behaviors.add_setter(workspace, K::CurrentCamera as NameId, Rc::new(|_, engine, _, value| {
            let camera = instance_id(&value);
            if camera.is_none() && !engine.options.server() && !engine.options.edit_mode() {
                engine.state.borrow_mut().cameras.nil_written = true;
            }
            make_current(engine, camera);
            Ok(())
        }));
    }
    drop(behaviors);
    super::super::camera_moves::install_aliases(engine);
    // (the simulation step runs in play mode only; a server has no render step)
    let mut state = engine.state.borrow_mut();
    let idle = crate::behaviors::scheduler::IdleHook { idle: Rc::new(settled), skipped: None };
    state.sched.add_idle_hook(crate::behaviors::scheduler::Phase::Simulation, Rc::new(|_, engine, _| {
        settle_current(engine);
        Ok(())
    }), idle);
    if !engine.options.server() && !engine.options.edit_mode() {
        state.sched.add_hook(crate::behaviors::scheduler::Phase::PreRender, Rc::new(|_, engine, _| {
            promote_current(engine);
            Ok(())
        }));
    }
}
