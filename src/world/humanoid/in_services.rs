//! What the crate `services` has of `world::humanoid`, which itself is in `motion`

use super::*;

// Enum.HumanoidStateType's values
#[doc(hidden)]
pub const FALLING_DOWN: u8 = 0;
#[doc(hidden)]
pub const RAGDOLL: u8 = 1;
#[doc(hidden)]
pub const GETTING_UP: u8 = 2;
#[doc(hidden)]
pub const SWIMMING: u8 = 4;
#[doc(hidden)]
pub const FREEFALL: u8 = 5;
#[doc(hidden)]
pub const FLYING: u8 = 6;
#[doc(hidden)]
pub const LANDED: u8 = 7;
#[doc(hidden)]
pub const SEATED: u8 = 13;
#[doc(hidden)]
pub const PLATFORM_STANDING: u8 = 14;
#[doc(hidden)]
pub const DEAD: u8 = 15;
#[doc(hidden)]
pub const PHYSICS: u8 = 16;
#[doc(hidden)]
pub const NONE: u8 = 18;

/// Whether an instance is in the Workspace's own world: its nearest WorldRoot is the Workspace.
#[doc(hidden)]
pub fn in_workspace(state: &State, reflection: &Reflection, names: &Names, id: InstanceId) -> bool {
    super::super::world_root_of(state, reflection, names.world_root, id).is_some_and(|world| reflection.class(state.dom.at(world).class).is_a(names.workspace))
}

/// The state GetState reads, and whether physics decides it in a client.
#[doc(hidden)]
pub fn read_state(state: &State, reflection: &Reflection, names: &Names, id: InstanceId) -> (u8, bool) {
    let kept = state.humanoids.kept.get(&id);
    if state.dom.boolean(id, names.evaluate) == Some(false) {
        return (kept.and_then(|kept| kept.unevaluated).unwrap_or(FALLING_DOWN), false);
    }
    if !in_workspace(state, reflection, names, id) {
        return (NONE, false);
    }
    let Some(kept) = kept.filter(|kept| kept.placed) else { return (RUNNING, false) };
    (kept.state, kept.owned && !matches!(kept.state, DEAD | PHYSICS | SEATED | PLATFORM_STANDING))
}

/// The state GetState reads of Humanoid `id` (world/character_sounds.rs: a character's Sounds start from it)
#[doc(hidden)]
pub fn state_now(state: &State, reflection: &Reflection, id: InstanceId) -> Option<u8> {
    let names = state.humanoids.names.as_deref()?;
    Some(read_state(state, reflection, names, id).0)
}

/// Methods of `Names` that need what only this crate and those above it have
#[doc(hidden)]
pub trait NamesInServices: ::core::marker::Sized {
    fn new(reflection: &Reflection) -> Option<Self>;
}

impl NamesInServices for Names {
    fn new(reflection: &Reflection) -> Option<Names> {
        let name = |text: &str| reflection.name_id(text);
        let states = reflection.enum_id("HumanoidStateType")?;
        let mut items = [None; 19];
        for (value, item) in items.iter_mut().enumerate() {
            *item = reflection.enums[states as usize].by_value.get(&(value as i64)).copied();
        }
        let mut events = [None; 19];
        for (state, event) in [
            (FALLING_DOWN, "FallingDown"), (RAGDOLL, "Ragdoll"), (GETTING_UP, "GettingUp"), (JUMPING, "Jumping"), (FREEFALL, "FreeFalling"),
            (FLYING, "FreeFalling"), (LANDED, "FreeFalling"), (RUNNING, "Running"), (SWIMMING, "Swimming"), (SEATED, "Seated"),
            (PLATFORM_STANDING, "PlatformStanding"), (DEAD, "Died"), (PHYSICS, "Ragdoll"),
        ] {
            events[state as usize] = name(event);
        }
        Some(Names {
            humanoid: reflection.class_id("Humanoid")?,
            workspace: reflection.class_id("Workspace")?,
            world_root: reflection.class_id("WorldRoot")?,
            base_part: reflection.class_id("BasePart")?,
            force_field: reflection.class_id("ForceField"),
            cframe: name("CFrame")?,
            anchored: name("Anchored")?,
            rig_type: name("RigType")?,
            r15: reflection.enum_item("HumanoidRigType", "R15"),
            break_joints: name("BreakJointsOnDeath")?,
            can_collide: name("CanCollide")?,
            requires_neck: name("RequiresNeck")?,
            evaluate: name("EvaluateStateMachine")?,
            sit: name("Sit")?,
            platform_stand: name("PlatformStand")?,
            velocity: name("AssemblyLinearVelocity")?,
            walk_to_part: name("WalkToPart")?,
            move_direction: name("MoveDirection")?,
            jump: name("Jump")?,
            use_jump_power: name("UseJumpPower")?,
            jump_power: name("JumpPower")?,
            jump_height: name("JumpHeight")?,
            auto_jump: name("AutoJumpEnabled")?,
            character: name("Character")?,
            collision_group: name("CollisionGroup")?,
            network_state: name("NetworkHumanoidState")?,
            health_changed: name("HealthChanged")?,
            state_changed: name("StateChanged")?,
            state_enabled_changed: name("StateEnabledChanged")?,
            move_to_finished: name("MoveToFinished")?,
            auto_rotate: name("AutoRotate")?,
            rotation_type: name("RotationType")?,
            focus: name("Focus")?,
            camera_subject: name("CameraSubject")?,
            camera_relative: reflection.enum_item("RotationType", "CameraRelative"),
            events,
            states,
            items,
        })
    }
}
