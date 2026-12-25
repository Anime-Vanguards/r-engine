//! Tests of r-engine that need nothing but its library, as a crate of their own (split.json).
#![cfg(test)]
#![allow(unused_imports)]

/// Turns `r_engine::testing` on before `main`. It stands in this program's own code, so no linker leaves it out
/// (tests/mode finds a test crate that lacks these lines).
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static TESTS_ARE_ON: extern "C" fn() = r_engine_test_mode::start;

#[test]
fn the_switch_of_the_tests_is_on() {
    assert!(r_engine::testing::on(), "checks only tests make are silent in this program");
}

pub use r_engine::*;
pub use r_engine_test_help::{test_harness, test_script, test_temp};
pub mod world {
    pub use r_engine::world::*;
    pub mod physics {
        pub use ::glam::Mat3;
        pub use ::glam::Vec3;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::dom::InstanceId;
        pub use r_engine::world::gravity;
        pub use r_engine::world::physics::*;
        pub use r_engine::world::physics::body::Bodies;
        pub use r_engine::world::physics::body::Collider;
        pub use r_engine::world::physics::collide::Pose;
        pub use r_engine::world::physics::collide::Shape;
        pub use r_engine::world::physics::contact::Material;
        pub(crate) mod tests;
        pub mod humanoid {
            pub use r_engine::world::physics::humanoid::*;
            pub(crate) mod tests;
            pub mod walk {
                pub use ::glam::Mat3;
                pub use ::glam::Vec3;
                pub use r_engine::world::physics;
                pub use r_engine::world::physics::FINE_DT as H;
                pub use r_engine::world::physics::body::Bodies;
                pub use r_engine::world::physics::humanoid::walk::*;
#[allow(unused_imports)] use r_engine::world::physics::terrain::RangesInMotion as _;

#[test]
fn walking_batch_corrects_a_turn_on_the_last_sweep() {
    use crate::InstanceId;
    use crate::world::gravity::Body;
    use physics::Substep;
    use physics::contact::Contacts;
    use physics::island::Islands;
    use physics::solver::Solver;

    // Coupled principal axes keep a residual through the last projected
    // sweep, as in the shallow-turn-onset and R15 corner probes.
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let mut b = Bodies::default();
    let inertia = Mat3::from_cols(Vec3::new(4.0, 0.4, 2.5), Vec3::new(0.4, 2.0, 0.6), Vec3::new(2.5, 0.6, 3.0));
    b.add(world, &[part], Body { mass: 12.0, centre: Vec3::ZERO, inertia }, false);
    b.meta[0].prepared = true;
    let mut solver = Solver::default();
    let mut islands = Islands::default();
    for index in 0..32 {
        let start = Vec3::new(0.1, -0.15, 0.025) * (index + 1) as f32;
        let goal = Vec3::new(1.0e-7, 0.6, -2.0e-6);
        b.velocity.spin[0] = start;
        let mut rows = [Vec3::X, Vec3::Z, Vec3::Y].map(|axis| {
            let mut row = super::single_angular(0, axis, goal.dot(axis));
            row.mechanism = Some(part);
            row
        });
        islands.begin(b.pos.len(), &b.awake);
        solver.step(&mut b, &mut Contacts::default(), &mut islands, &mut rows, &[], Substep { index, dt: H, gravity: Vec3::ZERO });
        let result = torque(start, b.inv_inertia[0], goal);
        assert_eq!(b.velocity.spin[0].to_array().map(f32::to_bits), result.to_array().map(f32::to_bits), "turn {index}");
    }
}
                pub mod angular {
                    pub use ::glam::Mat3;
                    pub use ::glam::Vec3;
                    pub use r_engine::world::physics::FINE_DT as H;
                    pub use r_engine::world::physics::humanoid::walk::angular::*;
#[allow(unused_imports)] use r_engine::world::physics::terrain::RangesInMotion as _;

#[test]
fn walking_batch_applies_the_zero_angular_response_at_tick_1409() {
    use crate::InstanceId;
    use crate::world::gravity::Body;
    use crate::world::physics::Substep;
    use crate::world::physics::contact::Contacts;
    use crate::world::physics::island::Islands;
    use crate::world::physics::rows::Row;
    use crate::world::physics::solver::Solver;
    use super::Bodies;
    use super::supported_spin;
    use super::torque;

    // walk-200, body 22. Its tiny X and yaw impulses both round to -0 on Z.
    // The support impulse is the only reason Z ends this tick at +0.
    let world = InstanceId { index: 0, generation: 1 };
    let part = InstanceId { index: 1, generation: 1 };
    let ground = InstanceId { index: 2, generation: 1 };
    let mut b = Bodies::default();
    let body = Body { mass: 12.6, centre: Vec3::ZERO, inertia: Mat3::IDENTITY };
    let i = b.add(world, &[part], body, false);
    let floor = b.add(world, &[ground], body, true);
    b.meta[i].prepared = true;
    let inverse = Mat3::from_cols_array(&[1024953403, 0, 856758612, 0, 1035780473, 296, 856758612, 296, 1029708005].map(f32::from_bits));
    b.inv_inertia[i] = inverse;
    let spin = Vec3::from_array([2147745917, 3078606953, 2147483648].map(f32::from_bits));
    let target = Vec3::from_array([2147867090, 3078610537, 0].map(f32::from_bits));
    let support = f32::from_bits(933470953);
    let speed = support - 196.2 * H;
    b.velocity.linear[i] = Vec3::new(16.0, speed, 0.0);
    b.velocity.spin[i] = spin;
    let mut rows = [
        Row::point([floor, i], [Vec3::ZERO; 2], Vec3::Y, support, [f32::NEG_INFINITY, f32::INFINITY]),
        super::super::single_angular(i, Vec3::X, target.x),
        super::super::single_angular(i, Vec3::Z, target.z),
        super::super::single_angular(i, Vec3::Y, target.y),
    ];
    for row in &mut rows { row.mechanism = Some(part); }
    let mut islands = Islands::default();
    islands.begin(b.pos.len(), &b.awake);
    Solver::default().step(&mut b, &mut Contacts::default(), &mut islands, &mut rows, &[],
        Substep { index: 1409, dt: H, gravity: Vec3::ZERO });
    assert_eq!(b.velocity.spin[i].z.to_bits(), 0);
    assert_eq!(torque(spin, inverse, target).z.to_bits(), (-0.0f32).to_bits());
    let start = supported_spin(spin, speed, support, b.inv_mass[i]).unwrap();
    let bits = |v: Vec3| v.to_array().map(f32::to_bits);
    assert_eq!(bits(torque(start, inverse, target)), bits(b.velocity.spin[i]));
    let packed = Matrix::pack([inverse; 4]).solve(Vector::pack([start; 4]), Vector::pack([target; 4]));
    assert_eq!(bits(packed.at(0)), bits(b.velocity.spin[i]));
    assert!(supported_spin(spin, support, support, b.inv_mass[i]).is_none());
}
                }
                pub mod flight {
                    pub use ::glam::Quat;
                    pub use ::glam::Vec3;
                    pub use r_engine::world::gravity::Body;
                    pub use r_engine::world::gravity::Input;
                    pub use r_engine::world::physics::humanoid::walk::flight::*;

#[test]
fn walking_batch_waiting_flights_stay_inside_their_sweep() {
    use glam::Mat3;
    use super::H;
    // Tilted turns of a body with very unequal moments, over every mix of strides a 60 Hz frame can have.
    let mut flights = Flights { enabled: true, riders: Vec::new(), waiting: Vec::new() };
    let g = Vec3::NEG_Y * 196.2;
    let mut waited = 0;
    for k in 0..4000u32 {
        let at = |n: u32, scale: f32| ((k + 1).wrapping_mul(2_654_435_761).rotate_left(n) % 2001) as f32 * 0.001 * scale - scale;
        let axes = Mat3::from_quat(Quat::from_xyzw(at(3, 1.0), at(7, 1.0), at(11, 1.0), 1.0).normalize());
        let inertia = axes * Mat3::from_diagonal(Vec3::new(4.0, 40.0, 90.0)) * axes.transpose();
        let input = Input { linear: Vec3::new(at(1, 40.0), at(5, 2.0), at(9, 40.0)),
            spin: Vec3::new(at(13, 1.0), at(17, 1.0), at(21, 1.0)), ..Input::default() };
        let body = Body { mass: 12.6, centre: Vec3::ZERO, inertia };
        let intervals = [[(4, 1), (4, 0)], [(1, 4), (4, 0)], [(2, 1), (1, 2)]][(k % 3) as usize];
        let Some((bound, linear, spin)) = flights.wait((0, body), input, 3.0, intervals, [4.0 * H; 2], g) else { continue };
        waited += 1;
        let flown = fly(input, body, intervals, g);
        let bits = |v: Vec3| v.to_array().map(f32::to_bits);
        assert_eq!((bits(linear), bits(spin)), (bits(flown.1), bits(flown.2)), "start {k}");
        assert!(flown.0.omega.length() <= bound.omega.length(), "turn {k}");
        // Bounds::walker pads by the radius times the turn: what the bound adds to the flight's own pad must hold the rise.
        let pad = 3.0 * (bound.omega.length() - flown.0.omega.length()) * 4.0 * H + 1.0e-5;
        let (lo, hi) = (bound.moved.min(Vec3::ZERO) - pad, bound.moved.max(Vec3::ZERO) + pad);
        let moved = flown.0.moved;
        assert!(moved.cmpge(lo).all() && moved.cmple(hi).all(), "sweep {k}: {moved:?} outside {lo:?} {hi:?}");
    }
    assert!(waited > 1000, "{waited}");
}
                }
                pub mod slice {
#[allow(unused_imports)] use r_engine::lua::stand_ins::StandInInScript as _;
                    pub use r_engine::world::physics::humanoid::walk::slice::*;
#[allow(unused_imports)] use r_engine::world::physics::terrain::GroundInWorld as _;

#[test]
fn walking_batch_clears_support_when_a_rider_leaves_mid_frame() {
    use super::super::{steady::BodyState, tests::{RIG, scene}};
    use crate::RunContext;
    use crate::world::tests::run;

    let runs = [scene(RunContext::Server), scene(RunContext::Server)];
    for (index, (engine, lua)) in runs.iter().enumerate() {
        let handle = engine.state.borrow().humanoids.control.clone().unwrap();
        handle.borrow_mut().walkers.per_slice = index == 1;
        run(lua, engine, &format!(r#"{RIG}
            -- Keep the frame on the per-tick path with a distant falling part.
            part(workspace, "Drop", Vector3.one, Vector3.new(0, 1000, 80), true)
            floor.Size = Vector3.new(72, 1, 128)
            h:Move(Vector3.xAxis)
            local f = 0
            post:Connect(function()
                f += 1
                if f == 24 then
                    h.WalkSpeed = 1200
                    root.AssemblyLinearVelocity = Vector3.xAxis * 1200
                end
            end)
        "#));
    }
    let mut before = 0;
    for frame in 1..=42 {
        for (engine, lua) in &runs { crate::scheduler::step(lua, engine, None).unwrap(); }
        let a = runs[0].0.state.borrow();
        let b = runs[1].0.state.borrow();
        let controls = b.humanoids.control.as_ref().unwrap().borrow();
        let i = controls.rigs[0].binding.body.unwrap();
        let left = &a.physics.as_ref().unwrap().bodies;
        let right = &b.physics.as_ref().unwrap().bodies;
        if frame == 25 { before = controls.walkers.slices.count; }
        if frame == 26 {
            assert_eq!(controls.walkers.slices.count, before + 1);
            assert!(left.meta[i].support.is_none());
        }
        assert_eq!(BodyState::read(left, i).bits(), BodyState::read(right, i).bits());
        assert_eq!(left.meta[i].support, right.meta[i].support, "frame {frame}");
    }
}
                }
                pub mod mixed {
                    pub use r_engine::State;
                    pub use r_engine::world::physics::FINE_DT as H;
                    pub use r_engine::world::physics::Frame;
                    pub use r_engine::world::physics::body::Bodies;
                    pub use r_engine::world::physics::humanoid::walk::mixed::*;
                    pub(crate) mod tests;
                }
            }
            pub mod motion {
                pub use ::glam::Vec3;
                pub use r_engine::world::physics::humanoid::WalkInput;
                pub use r_engine::world::physics::humanoid::motion::*;
                pub(crate) mod tests;
            }
            pub mod translation {
                pub use ::glam::Vec3;
                pub use r_engine::dom::InstanceId;
                pub use r_engine::world::physics::humanoid::translation::*;
                pub(crate) mod tests;
            }
        }
        pub mod body {
            pub use ::glam::Mat3;
            pub use ::glam::Quat;
            pub use ::glam::Vec3;
            pub use r_engine::dom::InstanceId;
            pub use r_engine::world::gravity::Body;
            pub use r_engine::world::physics::body::*;
            pub use r_engine::world::physics::collide::Pose;
            pub use r_engine::world::physics::collide::Shape;
            pub use r_engine::world::physics::contact::Material;
            pub(crate) mod tests;
        }
        pub mod broad {
            pub use ::glam::Vec3;
            pub use r_engine::world::physics::body::Bodies;
            pub use r_engine::world::physics::body::Collider;
            pub use r_engine::world::physics::body::FloorGeometry;
            pub use r_engine::world::physics::broad::*;
            pub use r_engine::world::physics::collide::Pose;
            pub(crate) mod tests;
        }
        pub mod collide {
            pub use r_engine::world::physics::collide::*;
            pub mod sphere {
                pub use ::glam::Vec3;
                pub use r_engine::world::physics::collide::Manifold;
                pub use r_engine::world::physics::collide::Pose;
                pub use r_engine::world::physics::collide::sphere::*;
                pub(crate) mod tests;
            }
        }
        pub mod constraints {
            pub use r_engine::world::physics::constraints::*;
            pub mod pivot_pairs {
                pub use r_engine::dom::InstanceId;
                pub use r_engine::world::physics::constraints::pivot_pairs::*;
                pub(crate) mod tests;
            }
        }
        pub mod contact {
            pub use ::glam::Vec3;
            pub use r_engine::world::physics::collide::Manifold;
            pub use r_engine::world::physics::collide::Pose;
            pub use r_engine::world::physics::contact::*;
            pub(crate) mod tests;
        }
        pub mod controllers {
            pub use r_engine::world::physics::controllers::*;
            pub(crate) mod tests;
        }
        pub mod endpoint {
            pub use ::glam::Vec3;
            pub use r_engine::Engine;
            pub use r_engine::dom::InstanceId;
            pub use r_engine::world::physics::body::BodyId;
            pub use r_engine::world::physics::endpoint::*;
            pub(crate) mod tests;
        }
        pub mod events {
            pub use ::glam::Vec3;
            pub use r_engine::dom::InstanceId;
            pub use r_engine::reflection::Reflection;
            pub use r_engine::world::physics::Substep;
            pub use r_engine::world::physics::body::Bodies;
            pub use r_engine::world::physics::broad::Broad;
            pub use r_engine::world::physics::broad::Pair;
            pub use r_engine::world::physics::events::*;
            pub(crate) mod tests;
        }
        pub mod fallen {
            pub use r_engine::dom::InstanceId;
            pub use r_engine::world::physics::body::Bodies;
            pub use r_engine::world::physics::fallen::*;
            pub(crate) mod tests;
        }
        pub mod ldl {
            pub use ::glam::Quat;
            pub use r_engine::world::physics::ldl::*;
            pub use r_engine::world::physics::solver::ExternalEquation;
            pub(crate) mod tests;
        }
        pub mod parallel {
            pub use ::std::panic::AssertUnwindSafe;
            pub use ::std::panic::catch_unwind;
            pub use ::std::sync::atomic::AtomicBool;
            pub use ::std::sync::atomic::AtomicUsize;
            pub use ::std::sync::atomic::Ordering;
            pub use ::std::time::Instant;
            pub use r_engine::world::physics::parallel::*;
            pub(crate) mod tests;
        }
        pub mod rows {
            pub use ::glam::Vec3;
            pub use ::std::cell::RefCell;
            pub use r_engine::Engine;
            pub use r_engine::State;
            pub use r_engine::dom::InstanceId;
            pub use r_engine::world::physics::rows::*;
            pub(crate) mod clock_tests;
            pub(crate) mod support_tests;
            pub(crate) mod tests;
        }
        pub mod skateboard {
            pub use r_engine::world::physics::skateboard::*;
            pub(crate) mod tests;
        }
        pub mod solver {
            pub use ::glam::Vec3;
            pub use ::glam::Vec4;
            pub use r_engine::world::physics::Substep;
            pub use r_engine::world::physics::body::Bodies;
            pub use r_engine::world::physics::body::Velocities;
            pub use r_engine::world::physics::collide::Manifold;
            pub use r_engine::world::physics::contact::Contacts;
            pub use r_engine::world::physics::contact::Impulse;
            pub use r_engine::world::physics::island::Islands;
            pub use r_engine::world::physics::parallel;
            pub use r_engine::world::physics::rows::Jacobian;
            pub use r_engine::world::physics::rows::Row;
            pub use r_engine::world::physics::solver::*;
            pub(crate) mod tests;
        }
        pub mod stiffness {
            pub use ::glam::Mat3;
            pub use ::glam::Vec3;
            pub use r_engine::world::physics::Substep;
            pub use r_engine::world::physics::body::Bodies;
            pub use r_engine::world::physics::rows::Row;
            pub use r_engine::world::physics::stiffness::*;
            pub(crate) mod tests;
        }
        pub mod summaries {
            pub use ::glam::Vec3;
            pub use r_engine::world::physics::summaries::*;
            pub(crate) mod tests;
        }
        pub mod terrain {
            pub use ::glam::IVec3;
            pub use ::glam::Vec3;
            pub use ::rustc_hash::FxHashMap;
            pub use r_engine::Engine;
            pub use r_engine::world::physics::rows;
            pub use r_engine::world::physics::terrain::*;
            pub use r_engine::world::terrain::CELL;
            pub use r_engine::world::terrain::CHUNK;
            pub use r_engine::world::terrain::Voxels;
            pub use r_engine::world::terrain_surface;
            mod tests;
        }
    }
    pub mod tests {
pub use r_engine_test_help::world::tests::*;
    }
    pub mod aero {
        pub use ::glam::Mat3;
        pub use ::glam::Vec3;
        pub use r_engine::world::aero::*;
        pub(crate) mod tests;
    }
    pub mod box_cast {
        pub use ::glam::DVec3;
        pub use r_engine::world::box_cast::*;
        pub use r_engine::world::convex::Polytope;
        pub(crate) mod tests;
    }
    pub mod convex {
        pub use ::glam::DVec3;
        pub use ::glam::Vec3;
        pub use r_engine::world::convex::*;
        pub(crate) mod tests;
    }
    pub mod csg {
        pub use ::glam::Affine3A;
        pub use ::glam::Vec3;
        pub use ::rustc_hash::FxHashMap;
        pub use r_engine::world::csg::*;
        pub use r_engine::world::frame;
        pub(crate) mod tests;
    }
    pub mod faces {
        pub use ::lune_roblox::datatypes::types::float32 as f32m;
        pub use r_engine::world::faces::*;
        pub(crate) mod tests;
    }
    pub mod frame {
        pub use ::glam::Affine3A;
        pub use ::glam::Mat3;
        pub use ::glam::Vec3;
        pub use r_engine::world::frame::*;
        pub(crate) mod tests;
    }
    pub mod gravity {
        pub use ::mlua::prelude::Lua;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::dom::InstanceId;
        pub use r_engine::value::Value;
        pub use r_engine::world::frame;
        pub use r_engine::world::gravity::*;
        pub use ::glam::Vec3;
        pub(crate) mod part_map_tests;
        mod tests;
        pub mod compound {
            pub use ::glam::Affine3A;
            pub use ::glam::Vec3;
            pub use r_engine::world::gravity::compound::*;
            pub use r_engine::world::joints::SiblingOrder;
            pub(crate) mod tests;
        }
    }
    pub mod grid {
        pub use ::glam::Affine3A;
        pub use ::glam::Vec3;
        pub use r_engine::world::grid::*;
        pub(crate) mod tests;
    }
    pub mod joints {
        pub use ::rustc_hash::FxHashMap;
        pub use ::std::cell::Cell;
        pub use ::std::rc::Rc;
        pub use r_engine::Engine;
        pub use r_engine::dom::InstanceId;
        pub use r_engine::reflection::NameId;
        pub use r_engine::world::joints::*;
        pub(crate) mod tests;
    }
    pub mod navigation {
        pub use r_engine::world::navigation::*;
        pub(crate) mod tests;
    }
    pub mod region {
        pub use r_engine::world::broadphase;
        pub use r_engine::world::query;
        pub use r_engine::world::region::*;
        pub(crate) mod tests;
    }
    pub mod sound_rules {
        pub use r_engine::world::sound_rules::*;
        pub(crate) mod tests;
    }
    pub mod terrain {
        pub use ::glam::Affine3A;
        pub use ::glam::IVec3;
        pub use ::glam::Vec3;
        pub use ::std::sync::Arc;
        pub use r_engine::world::terrain::*;
        pub(crate) mod tests;
    }
    pub mod terrain_cells {
        pub use ::glam::IVec3;
        pub use ::glam::Vec3;
        pub use r_engine::world::terrain_cells::*;
        pub(crate) mod tests;
    }
    pub mod terrain_colors {
        pub use ::rbx_dom_weak::types::Color3uint8;
        pub use ::rbx_dom_weak::types::MaterialColors;
        pub use ::rbx_dom_weak::types::TerrainMaterials;
        pub use r_engine::Engine;
        pub use r_engine::world::terrain_colors::*;
        pub(crate) mod tests;
    }
    pub mod humanoid {
        pub use r_engine::world::humanoid::*;
        pub(crate) mod tests;
    }
    pub mod terrain_saved {
        pub use ::glam::IVec3;
        pub use r_engine::Engine;
        pub use r_engine::world::terrain_saved::*;
        mod tests;
    }
    pub mod lift {
        pub use r_engine::world::lift::*;
        mod tests;
    }
    pub mod query {
        pub use r_engine::world::query::*;
        pub mod convex_cast {
            pub use ::glam::Affine3A;
            pub use ::glam::Vec3;
            pub use r_engine::world::convex::Hull;
            pub use r_engine::world::convex::Kind;
            pub use r_engine::world::query::convex_cast::*;
            mod tests;
        }
    }
    pub mod round {
        pub use r_engine::world::convex::Polytope;
        pub use r_engine::world::round::*;
        mod tests;
    }
    pub mod terrain_surface {
        pub use ::glam::I64Vec3;
        pub use ::glam::IVec3;
        pub use ::glam::Vec3;
        pub use r_engine::world::terrain::Cell;
        pub use r_engine::world::terrain::Voxels;
        pub use r_engine::world::terrain_surface::*;
        mod tests;
    }
}
pub mod meshes_collision {
    pub use r_engine::meshes_collision::*;
    pub use r_engine_test_help::meshes_collision::tests::SHEET_HULL;
    pub mod tests {
pub use r_engine_test_help::meshes_collision::tests::*;
    }
}
pub mod animation {
    pub use r_engine::animation::*;
    pub mod arc_cosine {
        pub use r_engine::animation::arc_cosine::*;
        pub(crate) mod tests;
    }
    pub mod sampling {
        pub use ::glam::Quat;
        pub use ::glam::Vec3A;
        pub use r_engine::animation::sampling::*;
        pub use r_engine::animation::turns;
        pub(crate) mod tests;
    }
    pub mod turns {
        pub use r_engine::animation::turns::*;
        pub(crate) mod tests;
    }
    pub mod sine {
        pub use r_engine::animation::sine::*;
        mod tests;
    }
}
pub mod gui {
    pub use r_engine::gui::*;
    pub mod features {
        pub use r_engine::gui::features::*;
        pub(crate) mod tests;
    }
    pub mod layout {
        pub use r_engine::gui::layout::*;
        pub mod pass {
            pub use r_engine::gui::layout::pass::*;
            pub use r_engine::gui::num::f32r;
            pub use r_engine::gui::text::TextMeasure;
            pub(crate) mod holds_text_bounds_tests;
        }
        pub mod record {
            pub use r_engine::gui::layout::record::*;
            pub(crate) mod tests;
        }
    }
    pub mod num {
        pub use r_engine::gui::num::*;
        pub(crate) mod tests;
    }
    pub mod rich_text {
        pub use r_engine::gui::rich_text::*;
        pub(crate) mod tests;
    }
    pub mod text {
        pub use r_engine::gui::num::f32r;
        pub use r_engine::gui::text::*;
        pub(crate) mod tests;
    }
    pub mod world {
        pub use r_engine::gui::world::*;
        pub(crate) mod tests;
    }
}
pub mod record {
    pub use ::serde_json::Value as Json;
    pub use r_engine::record::*;
    pub(crate) mod sound_writer_tests;
    pub mod prepare {
        pub use r_engine::record::prepare::*;
        pub(crate) mod host_call_tests;
        pub(crate) mod host_elapsed_tests;
    }
    pub mod run {
        pub use r_engine::record::run::*;
        pub(crate) mod run_stack_tests;
        pub(crate) mod warm_tests;
    }
}
pub mod styles {
    pub use r_engine::styles::*;
    pub mod selector {
        pub use r_engine::services::query::MAX_STEPS;
        pub use r_engine::styles::selector::*;
        pub(crate) mod tests;
    }
}
