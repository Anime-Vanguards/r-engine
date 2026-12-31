//! Accessories joined to their character: what a server does when an Accessory (any Accoutrement) comes into a character in the
//! Workspace, and what either side does when a character comes into the Workspace holding accessories. Measured in Roblox 0.747, a
//! server and a playing client (script identity 2, Workspace.SignalBehavior Deferred), two takes of each alike, with rigs built by
//! the probes and Players:CreateHumanoidModelFromDescriptionAsync's (tools/parity/probes/humanoid_accessories.luau,
//! humanoid_accessory_welds.luau, humanoid_accessory_match.luau):
//!
//! - **When.** A server joins an accessory as it comes into a model that holds a Humanoid while that model is in the Workspace (by
//!   Humanoid:AddAccessory or a Parent write alike), at once: the joint is there when the call returns. A client does not; its server's
//!   joint reaches it. Either side joins the accessories a character holds as its Humanoid comes into the Workspace, with its character
//!   or alone: those of an R6 character, and of an R15 one whose body is scaled, by AutomaticScalingEnabled and at least one of the six
//!   scale values (Studio 0.751: accessory_automatic_scaling.luau, humanoid_out_and_in_kinds.luau). A server also joins those that come
//!   into the DataModel with a character in the Workspace, any character's: one brought from nil, but not one from ReplicatedStorage, and
//!   each one the place saves there, before a script's first line (loopback/accessory_rigs_saved.luau, accessory_rigs_saved_more.luau). A
//!   body scaled as it comes in joins them once it is resized, with those a Size handler added meanwhile
//!   (loopback/rig_resize_accessories.luau). An edit session joins as a server does (the first probe, run in one), but leaves a saved
//!   character without scales as it is (not measured). Out of the Workspace nothing is joined. A loopback client takes its server's
//!   joints with a character it first sees in the Workspace. One it sees moved there from storage it joins locally as well
//!   (loopback/accessory_rigs_saved_more.luau).
//! - **The Handle.** The accessory's child named Handle that is a BasePart; without one nothing happens. A server's Accessory (not
//!   a plain Accoutrement) that comes in gets an `OriginalSize` Vector3Value in its Handle holding the Handle's Size (kept when there is one), in a Folder that
//!   holds a Humanoid too, and with nothing to join it to; one that comes in with its character gets it where that sizes it.
//! - **The match.** The character's parts are its BasePart descendants outside any accessory, in the order GetDescendants gives
//!   them, and the first part holding an Attachment (a direct child) named as one of the Handle's Attachments is the match; within
//!   that part, the attachment it holds last of those. An attachment in a Folder, or in another accessory's Handle, is no match.
//! - **The joint.** On an R15 Humanoid a RigidConstraint named `AccessoryRigidConstraint` in the Handle, Attachment0 the Handle's
//!   attachment and Attachment1 the character's; else a Weld named `AccessoryWeld` in the Handle, Part0 the Handle, Part1 the
//!   character's part, C0 and C1 the two attachments' CFrames (an R15 Humanoid in a place whose AvatarJointUpgrade is off was not
//!   measured). Without a match, a Weld named `HeadWeld` in the character's Head: Part0 the Head, Part1 the Handle, C0 (0, 0.5, 0)
//!   whatever the Head's size, C1 the accessory's AttachmentPoint; without a Head too, none. Only a model's accessory is joined (one
//!   in a Folder that holds a Humanoid is not). The Handle's CanCollide turns off when it is joined; Anchored, Massless and the rest
//!   stay. The joints then place it (world/joints.rs).
//! - **A joint it has already** (Studio 0.751: accessory_joints_brought.luau), as a clone's Handle has. A weld (an `AccessoryWeld` in its
//!   Handle, the Head's `HeadWeld` holding it) is destroyed first on an R15 Humanoid, and on an R6 one as it comes in on a server if it
//!   isn't one the engine made there (a clone's, a saved one). An
//!   `AccessoryRigidConstraint` from the Handle's matching attachment to the character's stays, and an R6 character's weld on a client
//!   where it is from the Handle to the part that matches (it takes the attachments' places). One with nothing at its other end is given
//!   the character's. A constraint that leads elsewhere, to the character the accessory was cloned from, stays too, beside the new one.
//!   A character that a server or an edit session takes out of the DataModel loses its accessories' joints; in ReplicatedStorage, and on a
//!   client, it keeps them. One whose last Humanoid leaves it there loses them wherever that goes, also as it is destroyed
//!   (humanoid_out_and_in_kinds.luau).
//! - **R15 sizes.** On an R15 Humanoid an Accessory's Handle takes the body's scales as it is joined: its Size is (OriginalSize * factor) *
//!   axes and each of its attachments' positions (their position * factor) * axes, where factor is the matched part's body factor
//!   (lua/rigs.luau BodyFactor: its kind's measured Normal and Slender from the Humanoid's BodyTypeScale and BodyProportionScale,
//!   clamped to 0..1) and axes its scales (HeadScale on each axis for the Head, else BodyWidthScale, BodyHeightScale,
//!   BodyDepthScale); a part of no kind, and the HeadWeld, factor 1 and the body's axes. A scale value the Humanoid lacks reads as
//!   none (BodyTypeScale and BodyProportionScale 0, the others 1). An R6 character that comes in with scale values keeps its body's size,
//!   and its Handles are sized as an R15 one's (humanoid_out_and_in_kinds.luau, both sides). A Handle on the HeadWeld is sized as one that
//!   met the Head where the HeadWeld that holds it as its Humanoid comes in is one the engine made: it had come into the DataModel before
//!   the Humanoid (a child before it of a character from nil or the place's own, on a server), another Humanoid came in, or the Humanoid
//!   is back. Each later resize of the body sizes the Handle again from its
//!   OriginalSize, one on a HeadWeld by the HeadScale then, and moves its attachments with it (live_body_scales.luau,
//!   accessory_joints_brought.luau). With AutomaticScalingEnabled off, one its character brings keeps the size it has, and one that comes
//!   into a character on a server takes its OriginalSize again. A character that comes in sizes them by the scales it had before its Size
//!   handlers ran (loopback/rig_resize_accessories.luau).
//! - **Leaving.** An accessory that leaves a model holding a Humanoid loses those joints, either side; one that goes out of the
//!   Workspace (to nil) turns CanCollide on again, one dropped in the Workspace keeps it off.
//!
//! - **TouchInterest** (Studio 0.751, servers). An accessory that leaves a character for the Workspace gets a TouchInterest in its
//!   Handle, and loses it as it comes into a character (humanoid_accessory_match.luau: the Handle's children). One that comes into a
//!   character gets one too, after its joint, and loses it before the call returns; a Weld (AccessoryWeld, HeadWeld) is then made a
//!   second time, an R15 body's RigidConstraint is not (humanoid_accessories.luau: what DescendantAdded hears); neither happens in a
//!   character with no HumanoidRootPart. A client's have none.
//! - **A scale write** (Studio 0.751, a client: humanoid_accessory_welds.luau). An accessory an R15 character holds unjoined, as a
//!   client's is after AddAccessory, is joined as a scale value of the Humanoid changes, comes or goes ([`scaled`]), as one its character
//!   brings is, whether or not a part changes size; one with a joint is looked at again by the rule above. AutomaticScalingEnabled
//!   turned on does so too, for an R6 character that holds a scale value as well; a value that loses a scale's name does not
//!   (accessory_automatic_scaling.luau). Each character's are joined as its own resize ends, also one inside another's, and a reset is a
//!   write (loopback/rig_resize_accessories.luau).
//!
//!   Studio 0.751, two server and client runs each: a loose accessory's Handle gets one on entering the DataModel, even in storage.
//!   Only a Model with a Humanoid in the Workspace wears it. Moving that whole model within the DataModel keeps the listener it had.
//!   A client receives the server's TouchInterest but makes none for a local accessory. See docs/engine.md for the measurements.
//!   An edit session's TouchInterest was not measured (none here).
//!
//! The engine's own step: the call that moved the accessory pays for the move; what is made here is not priced, but a scale's write pays for
//! the joints it makes again, and one that takes a character or its Humanoid out for those the character loses.

use std::rc::Rc;

use rbx_dom_weak::types::{self as dom, Variant};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::dispatch::{ClassId, Hooks, InstanceId, NameId, Reflection, State, instance as core, scheduler::Muted, value::Value};

#[doc(hidden)]
pub use r_engine_kinds::services::accessories::in_kinds;
pub(crate) use in_kinds::{Accessories, Names};

#[doc(hidden)]
pub fn install(state: &mut State, reflection: &Reflection, server: bool, edit: bool) {
    let class = |name| reflection.class_id(name);
    let name = |name| reflection.name_id(name);
    let (Some(accoutrement), Some(humanoid), Some(model), Some(base_part), Some(attachment), Some(joint), Some(weld), Some(rigid), Some(vector3_value)) = (
        class("Accoutrement"),
        class("Humanoid"),
        class("Model"),
        class("BasePart"),
        class("Attachment"),
        class("JointInstance"),
        class("Weld"),
        class("RigidConstraint"),
        class("Vector3Value"),
    ) else {
        return;
    };
    let (Some(part0), Some(part1), Some(c0), Some(c1), Some(attachment0), Some(attachment1), Some(cframe), Some(size), Some(value), Some(can_collide), Some(attachment_point), Some(rig_type)) = (
        name("Part0"),
        name("Part1"),
        name("C0"),
        name("C1"),
        name("Attachment0"),
        name("Attachment1"),
        name("CFrame"),
        name("Size"),
        name("Value"),
        name("CanCollide"),
        name("AttachmentPoint"),
        name("RigType"),
    ) else {
        return;
    };
    let kinds = [Some(accoutrement), class("Accessory"), class("Hat")];
    // (counted from now on, so a move can tell at once that no accessory exists)
    for kind in kinds.into_iter().flatten() {
        state.dom.count_of_class(kind);
    }
    state.collection.accessories = Accessories {
        names: Some(Names {
            accoutrement,
            accessory: class("Accessory"),
            kinds,
            humanoid,
            model,
            base_part,
            attachment,
            joint,
            weld,
            rigid,
            vector3_value,
            number_value: class("NumberValue"),
            transmitter: class("TouchTransmitter"),
            part0,
            part1,
            c0,
            c1,
            attachment0,
            attachment1,
            cframe,
            size,
            value,
            can_collide,
            attachment_point,
            rig_type,
            r15: reflection.enum_item("HumanoidRigType", "R15"),
            scaling: name("AutomaticScalingEnabled"),
        }),
        joins: server || edit,
        server,
        made: Default::default(),
        loose: Default::default(),
    };
}

/// How an accessory came to be joined: it came into its character (a server's, an edit session's), its character came into the Workspace,
/// or its character's scales changed there
#[derive(Clone, Copy, PartialEq)]
enum Path {
    CameIn,
    /// `again`: it was joined to its character before ([`joined_before`])
    WithCharacter { again: bool },
    Scaled,
}

/// The scale values a body's Handles are sized by; one its Humanoid lacks counts as none
#[derive(Clone, Copy)]
struct Scales {
    body_type: f32,
    proportion: f32,
    /// Width, height and depth
    body: [f32; 3],
    head: f32,
}

const UNSCALED: Scales = Scales { body_type: 0.0, proportion: 0.0, body: [1.0; 3], head: 1.0 };

/// A character whose accessories are joined to it as its Humanoid comes into the Workspace
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Brought {
    /// The scales it brings, if they size its body
    scales: Option<Scales>,
    /// The accessories came into the DataModel with it, on a server: each is joined for that too
    arrives: bool,
}

/// What a Handle meets on a character: the attachments of a match ([`matched`]), else the character's Head
type Met = (Option<(InstanceId, InstanceId, InstanceId)>, Option<InstanceId>);

/// `id` moved from its old parent to its new one, `parents` (instance.rs reparent, at its end); `chains` are the old and new parent's
/// ancestors, nearest first, each parent included
#[inline]
pub(crate) fn moved(state: &mut State, reflection: &Reflection, hooks: &Hooks, id: InstanceId, parents: [Option<InstanceId>; 2], chains: [&[InstanceId]; 2]) {
    let Some(names) = state.collection.accessories.names else { return };
    // (no accessory anywhere: one class count each)
    if names.kinds.iter().flatten().all(|&kind| state.dom.tracked_count(kind) == 0) {
        return;
    }
    moved_with(state, reflection, hooks, &names, id, parents, chains);
}

#[inline(never)]
fn moved_with(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, id: InstanceId, [old, new]: [Option<InstanceId>; 2], [old_chain, new_chain]: [&[InstanceId]; 2]) {
    let Some(workspace) = state.collection.departures.workspace() else { return };
    let (was_placed, placed) = (old_chain.contains(&workspace), new_chain.contains(&workspace));
    let muted = Muted::raise(&state.sched.muted);
    let game = state.dom.at(workspace).parent;
    let within = |chain: &[InstanceId]| game.is_some_and(|game| chain.contains(&game));
    if is_a(state, reflection, id, names.accoutrement) {
        if let Some(old) = old.filter(|&old| state.dom.get(old).is_some() && humanoid_of(state, reflection, names, old).is_some()) {
            let handle = handle_of(state, reflection, names, id);
            if let Some(handle) = handle
                && let welds = welded(state, reflection, names, old)
                && unjoin(state, reflection, hooks, names, handle, &welds, false)
                && !placed
            {
                core::raw_set(state, reflection, hooks, handle, names.can_collide, Value::Bool(true));
            }
        }
        if let Some(new) = new
            && placed
            && state.collection.accessories.joins
            && let Some(humanoid) = humanoid_of(state, reflection, names, new)
        {
            let body = body_of(state, reflection, names, new);
            // (its size without a scale if the body isn't scaled: a clone of one that had another's goes back to it)
            let scales = scales_of(state, names, humanoid).unwrap_or(UNSCALED);
            join(state, reflection, hooks, names, id, (new, humanoid, &body), (Path::CameIn, Some(scales)));
        }
        if state.collection.accessories.server {
            listen(state, reflection, hooks, names, id, within(new_chain), placed);
        }
        return;
    }
    // A new copy comes with the server's joints. A character already on the client when its server moves it into the
    // Workspace joins its accessories locally too (loopback/accessory_rigs_saved_more.luau).
    let receiving = state.collection.tools.receiving();
    if receiving && (was_placed || !placed || !within(old_chain) || is_a(state, reflection, id, names.humanoid)) {
        return;
    }
    if state.collection.accessories.server && !state.dom.at(id).has(crate::dispatch::dom::flags::DESTROYED) {
        // A Handle added after its accessory, or taken away from it. Renaming a part alone does neither.
        if is_a(state, reflection, id, names.base_part) {
            if state.collection.accessories.loose.holds(id) {
                untouchable(state, reflection, hooks, names, id);
            }
            if let Some(gear) = new.filter(|&parent| is_a(state, reflection, parent, names.accoutrement))
                && handle_of(state, reflection, names, gear) == Some(id)
            {
                listen(state, reflection, hooks, names, gear, within(new_chain), placed);
            }
        }
        if !state.dom.at(id).children.is_empty() && within(old_chain) != within(new_chain) {
            let held = state.dom.descendants_where(id, |item| names.kinds.contains(&Some(item.class)));
            for gear in held {
                listen(state, reflection, hooks, names, gear, within(new_chain), placed);
            }
        }
    }
    let joins = state.collection.accessories.joins;
    if is_a(state, reflection, id, names.humanoid) {
        // (a Humanoid alone: the character it leaves for good on a server or in an edit session loses its accessories' joints, wherever the
        // Humanoid goes, and the one it comes to joins them: humanoid_out_and_in_kinds.luau)
        let mut price = 0.0;
        if joins && was_placed && let Some(old) = old.filter(|&old| left_alone(state, reflection, names, old)) {
            price = part_with(state, reflection, hooks, names, old, id);
        }
        if placed && !was_placed && let Some(new) = new
            && is_a(state, reflection, new, names.model)
            && humanoid_of(state, reflection, names, new) == Some(id)
            && !state.humanoids.scales.comes_in(id)
            && let Some(brought) = brought(state, id, false)
        {
            join_all(state, reflection, hooks, names, (new, id), brought);
        }
        drop(muted);
        pay(state, price);
        return;
    }
    // (a subtree coming into the Workspace: each character in it joins the accessories it holds. One that a server or an edit session takes
    // out of the DataModel loses them, but not one that goes to ReplicatedStorage, and none on a client: accessory_joints_brought.luau)
    let out = was_placed && joins && !state.dom.at(id).has(crate::dispatch::dom::flags::DESTROYED) && !within(new_chain);
    if !out && (!placed || was_placed) || state.dom.at(id).children.is_empty() {
        return;
    }
    let arrives = joins && !within(old_chain);
    // (each character is looked at once, however many accessories it holds)
    let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
    let mut found: Vec<(InstanceId, InstanceId, Option<Brought>)> = Vec::new();
    for kind in names.kinds.into_iter().flatten() {
        if state.dom.tracked_count(kind) == 0 {
            continue;
        }
        for accessory in state.dom.instances_of_class(kind) {
            let Some(holder) = state.dom.at(accessory).parent else { continue };
            if seen.insert(holder)
                && (holder == id || state.dom.is_descendant_of(holder, id))
                && is_a(state, reflection, holder, names.model)
                && let Some(humanoid) = humanoid_of(state, reflection, names, holder)
            {
                if out {
                    found.push((holder, humanoid, None));
                } else if state.humanoids.scales.comes_in(humanoid) {
                    if arrives {
                        state.humanoids.scales.arrives(humanoid);
                    }
                } else if let Some(brought) = brought(state, humanoid, arrives) {
                    found.push((holder, humanoid, Some(brought)));
                }
            }
        }
    }
    // (a body that is scaled as it comes in joins them once it is: [`scaled`], loopback/rig_resize_accessories.luau. The others character
    // by character, in the order they were made, each one's accessories in its children's order)
    found.sort_by_key(|&(holder, ..)| state.dom.at(holder).serial);
    let mut price = 0.0;
    for (holder, humanoid, brought) in found {
        match brought {
            Some(brought) => join_all(state, reflection, hooks, names, (holder, humanoid), brought),
            None => price += part_with(state, reflection, hooks, names, holder, humanoid),
        }
    }
    drop(muted);
    // (the joints a character comes in with are the engine's; what takes them away pays for them, so out and in again isn't free)
    pay(state, price);
}

/// Whether the model `holder` holds accessories and no Humanoid any more
fn left_alone(state: &State, reflection: &Reflection, names: &Names, holder: InstanceId) -> bool {
    state.dom.get(holder).is_some()
        && is_a(state, reflection, holder, names.model)
        && held_by(state, reflection, names, holder).next().is_some()
        && humanoid_of(state, reflection, names, holder).is_none()
}

/// Joins the accessories of the character `holder` as its Humanoid comes in
fn join_all(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, (holder, humanoid): (InstanceId, InstanceId), brought: Brought) {
    let body = body_of(state, reflection, names, holder);
    let before = joined_before(state, reflection, names, (holder, humanoid), brought.arrives);
    for (at, accessory) in held_by(state, reflection, names, holder).collect::<Vec<_>>().into_iter().enumerate() {
        join(state, reflection, hooks, names, accessory, (holder, humanoid, &body), (Path::WithCharacter { again: at < before }, brought.scales));
    }
}

/// How many of the accessories the character `holder` holds, from its first on, were joined to it before its Humanoid `humanoid` comes in:
/// all if it has another Humanoid, else those that came into the DataModel (`arrives`) before this one, as its children are in order
fn joined_before(state: &State, reflection: &Reflection, names: &Names, (holder, humanoid): (InstanceId, InstanceId), arrives: bool) -> usize {
    let children = &state.dom.at(holder).children;
    if children.iter().any(|&child| child != humanoid && is_a(state, reflection, child, names.humanoid)) {
        return usize::MAX;
    }
    let earlier = children.iter().take_while(|&&child| arrives && child != humanoid);
    earlier.filter(|&&child| is_a(state, reflection, child, names.accoutrement)).count()
}

/// Destroys the joints ([`fitting`]) that the accessories of the character `holder` have with it, whose Humanoid is or was `humanoid`.
/// Returns their price
fn part_with(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, holder: InstanceId, humanoid: InstanceId) -> f64 {
    let (body, r15) = (body_of(state, reflection, names, holder), is_r15(state, names, humanoid));
    let mut price = 0.0;
    for accessory in held_by(state, reflection, names, holder).collect::<Vec<_>>() {
        if let Some(handle) = handle_of(state, reflection, names, accessory)
            && let met = meets(state, reflection, names, holder, &body.points, handle)
            && let Some(joint) = fitting(state, reflection, names, &body.welds, handle, met, r15)
        {
            price += crate::dispatch::cost::created(reflection, state.dom.at(joint).class) + crate::dispatch::cost::DESTROYED;
            super::players::destroy_tree(state, reflection, hooks, joint);
        }
    }
    price
}

/// Whether the accessories of the characters a place saves in the Workspace are joined, with scales or without
pub(crate) fn arrive_saved(state: &State) -> bool {
    let accessories = &state.collection.accessories;
    accessories.names.is_some() && (accessories.server || !accessories.joins)
}

/// The accessories of those of the place's own characters that no resize brings in, whose Humanoids are among `humanoids`, are joined to
/// them. (A client that runs alone has them as its server would send them)
pub(crate) fn saved(engine: &crate::dispatch::Engine, humanoids: &[InstanceId]) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let reflection = &engine.reflection;
    let Some(names) = state.collection.accessories.names.filter(|_| arrive_saved(state)) else { return };
    let mut found: Vec<(InstanceId, InstanceId)> = humanoids
        .iter()
        .filter(|&&humanoid| !crate::dispatch::world::physics::humanoid::scale::in_services::scaled(state, humanoid))
        .filter_map(|&humanoid| Some((worn(engine, state, &names, humanoid, false, false).filter(|(_, held)| !held.is_empty())?.0, humanoid)))
        .collect();
    found.sort_by_key(|&(holder, _)| state.dom.at(holder).serial);
    let hooks = engine.hooks.borrow();
    let _muted = Muted::raise(&state.sched.muted);
    for character in found {
        join_all(state, reflection, &hooks, &names, character, Brought { scales: None, arrives: true });
    }
}

/// Charges the running script `price` for joints it had made or destroyed
fn pay(state: &State, price: f64) {
    if price > 0.0 {
        state.sched.charge(price);
        crate::dispatch::boundary::add_cost(price);
    }
}

/// The accessories the model `holder` holds, in its children's order
fn held_by<'a>(state: &'a State, reflection: &'a Reflection, names: &'a Names, holder: InstanceId) -> impl Iterator<Item = InstanceId> + 'a {
    state.dom.at(holder).children.iter().copied().filter(move |&child| is_a(state, reflection, child, names.accoutrement))
}

#[inline]
fn is_a(state: &State, reflection: &Reflection, id: InstanceId, class: ClassId) -> bool {
    let own = state.dom.at(id).class;
    own == class || reflection.class(own).is_a(class)
}

/// The Humanoid `holder` holds: its first child that is one
fn humanoid_of(state: &State, reflection: &Reflection, names: &Names, holder: InstanceId) -> Option<InstanceId> {
    state.dom.at(holder).children.iter().copied().find(|&child| is_a(state, reflection, child, names.humanoid))
}

fn is_r15(state: &State, names: &Names, humanoid: InstanceId) -> bool {
    names.r15.is_some_and(|r15| matches!(state.dom.raw_get(humanoid, names.rig_type), Some(Value::EnumItem(item)) if *item == r15))
}

/// Whether `humanoid`'s AutomaticScalingEnabled is on
fn scales_itself(state: &State, names: &Names, humanoid: InstanceId) -> bool {
    names.scaling.is_none_or(|scaling| !matches!(state.dom.raw_get(humanoid, scaling), Some(Value::Bool(false))))
}

/// Whether `humanoid` scales its body: AutomaticScalingEnabled, and one of the scale values at least
fn is_scaled(state: &State, names: &Names, humanoid: InstanceId) -> bool {
    const SCALES: [&[u8]; 6] = [b"BodyHeightScale", b"BodyWidthScale", b"BodyDepthScale", b"HeadScale", b"BodyTypeScale", b"BodyProportionScale"];
    scales_itself(state, names, humanoid)
        && SCALES.iter().any(|name| state.dom.find_child(humanoid, name).is_some_and(|value| Some(state.dom.at(value).class) == names.number_value))
}

/// The scale values `humanoid` has
fn read_scales(state: &State, names: &Names, humanoid: InstanceId) -> Scales {
    // (read as the body's are: lua/rigs.luau ChangeHeight; `f64::max` takes 0.01 over NaN, a clamp keeps it)
    let scale = |name: &[u8], missing: f64| scale_value(state, names, humanoid, name, missing);
    let [body_type, proportion] = [&b"BodyTypeScale"[..], b"BodyProportionScale"].map(|name| scale(name, 0.0).clamp(0.0, 1.0) as f32);
    let body = [&b"BodyWidthScale"[..], b"BodyHeightScale", b"BodyDepthScale"].map(|name| scale(name, 1.0).max(0.01) as f32);
    Scales { body_type, proportion, body, head: scale(b"HeadScale", 1.0).clamp(0.01, f64::INFINITY) as f32 }
}

/// The scale values that size the body of `humanoid`, if they do ([`is_scaled`])
fn scales_of(state: &State, names: &Names, humanoid: InstanceId) -> Option<Scales> {
    is_scaled(state, names, humanoid).then(|| read_scales(state, names, humanoid))
}

/// The character of `humanoid` as it comes into the Workspace, if the accessories it holds are joined to it then: those that came into
/// the DataModel with it (`arrives`: on a server and in an edit session), an R6 one's, and those of an R15 one whose body is scaled
#[doc(hidden)]
pub fn brought(state: &State, humanoid: InstanceId, arrives: bool) -> Option<Brought> {
    let names = state.collection.accessories.names.as_ref().filter(|_| state.dom.get(humanoid).is_some())?;
    let scales = scales_of(state, names, humanoid);
    (arrives || scales.is_some() || !is_r15(state, names, humanoid)).then_some(Brought { scales, arrives })
}

/// The accessory's Handle: its first child named Handle, when that is a BasePart
fn handle_of(state: &State, reflection: &Reflection, names: &Names, accessory: InstanceId) -> Option<InstanceId> {
    state.dom.find_child(accessory, b"Handle").filter(|&handle| is_a(state, reflection, handle, names.base_part))
}

/// The place brings in loose accessories even when it has no Humanoid. A client on its own sees what the server would send.
#[doc(hidden)]
pub fn loose_saved(engine: &crate::dispatch::Engine) {
    let state = &mut *engine.state.borrow_mut();
    let Some(names) = state.collection.accessories.names.filter(|_| arrive_saved(state)) else { return };
    let Some(workspace) = state.collection.departures.workspace() else { return };
    let Some(game) = state.dom.at(workspace).parent else { return };
    let hooks = engine.hooks.borrow();
    let _muted = Muted::raise(&state.sched.muted);
    for kind in names.kinds.into_iter().flatten() {
        if state.dom.tracked_count(kind) == 0 { continue; }
        for gear in state.dom.instances_of_class(kind) {
            if state.dom.is_descendant_of(gear, game) && !crate::dispatch::loopback::is_copy(engine, gear) {
                let placed = state.dom.is_descendant_of(gear, workspace);
                listen(state, &engine.reflection, &hooks, &names, gear, true, placed);
            }
        }
    }
}

/// A server listens to the Handle of an accessory in the DataModel unless a character wears it.
fn listen(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, gear: InstanceId, inside: bool, placed: bool) {
    let Some(handle) = handle_of(state, reflection, names, gear) else { return };
    let worn = placed && state.dom.at(gear).parent.is_some_and(|holder| {
        is_a(state, reflection, holder, names.model) && humanoid_of(state, reflection, names, holder).is_some()
    });
    if inside && !worn {
        let State { collection, dom, .. } = state;
        collection.accessories.loose.add(handle, |part| dom.get(part).is_some());
        touchable(state, reflection, hooks, names, handle);
    } else {
        untouchable(state, reflection, hooks, names, handle);
    }
}

/// Gives `handle` a TouchInterest, when it has none
fn touchable(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, handle: InstanceId) {
    let Some(transmitter) = names.transmitter else { return };
    if reflection.name_id("CanTouch").is_some_and(|name| state.dom.boolean(handle, name) == Some(false)) { return; }
    if state.dom.find_child_of_class(handle, transmitter).is_none() {
        let made = core::create_named(state, reflection, transmitter, "TouchInterest");
        let _ = core::set_parent(state, reflection, hooks, made, Some(handle));
    }
}

/// Takes `handle`'s TouchInterest away
fn untouchable(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, handle: InstanceId) {
    state.collection.accessories.loose.forget(handle);
    if ["Touched", "TouchEnded"].iter().filter_map(|event| reflection.name_id(event)).any(|name| core::has_event_handlers(state, handle, name)) {
        return;
    }
    if let Some(had) = names.transmitter.and_then(|transmitter| state.dom.find_child_of_class(handle, transmitter)) {
        super::players::destroy_tree(state, reflection, hooks, had);
    }
}

/// The Humanoid's model and the accessories it holds, including a loopback client's copies as the character comes in.
fn worn(engine: &crate::dispatch::Engine, state: &State, names: &Names, humanoid: InstanceId, entering: bool, resized: bool) -> Option<(InstanceId, Vec<InstanceId>)> {
    let reflection = &engine.reflection;
    if names.kinds.iter().flatten().all(|&kind| state.dom.tracked_count(kind) == 0) {
        return None;
    }
    let holder = state.dom.get(humanoid)?.parent?;
    // Each scaled R15 coming in joins its accessories, even beside another Humanoid (humanoid_out_and_in_kinds.luau).
    let rejoins = entering && resized && is_r15(state, names, humanoid);
    if !is_a(state, reflection, holder, names.model) || !rejoins && humanoid_of(state, reflection, names, holder) != Some(humanoid) {
        return None;
    }
    let held = held_by(state, reflection, names, holder).filter(|&child| entering || !crate::dispatch::loopback::is_copy(engine, child));
    Some((holder, held.collect()))
}

/// The Humanoid `humanoid` came into the Workspace with scale values (`brought`), its scale values changed, or (`enabled`) its
/// AutomaticScalingEnabled was turned on: its character's accessories are joined to it, those with a joint too ([`join`]). A change of a
/// scale joins an R15 character's alone, and does not ask whether a part changed size (accessory_automatic_scaling.luau). One that comes
/// in joins them by the scales it brought, whatever a Size handler did to them or to its AutomaticScalingEnabled meanwhile
/// (loopback/rig_resize_accessories.luau)
#[doc(hidden)]
pub fn scaled(engine: &crate::dispatch::Engine, humanoid: InstanceId, brought: Option<Brought>, enabled: bool, resized: bool) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let reflection = &engine.reflection;
    let Some(names) = state.collection.accessories.names else { return };
    // (a client that brings a character of its server's in joins its accessories too: loopback/live_body_scale_copies.luau)
    let sized = resized && brought.is_some_and(|brought| brought.scales.is_some());
    let Some((holder, held)) = worn(engine, state, &names, humanoid, brought.is_some(), sized) else { return };
    if held.is_empty() || brought.is_none() && (!scales_itself(state, &names, humanoid) || !enabled && !is_r15(state, &names, humanoid)) {
        return;
    }
    let scales = brought.map_or_else(|| scales_of(state, &names, humanoid), |brought| brought.scales);
    let before = brought.map(|brought| joined_before(state, reflection, &names, (holder, humanoid), brought.arrives));
    let hooks = engine.hooks.borrow();
    let muted = Muted::raise(&state.sched.muted);
    let body = body_of(state, reflection, &names, holder);
    let mut price = 0.0;
    for (at, accessory) in held.into_iter().enumerate() {
        let path = before.map_or(Path::Scaled, |before| Path::WithCharacter { again: at < before });
        price += join(state, reflection, &hooks, &names, accessory, (holder, humanoid, &body), (path, scales));
    }
    drop(muted);
    // (the joints a write of a scale makes are priced as ones made by hand; those of a character that comes in are the engine's)
    if brought.is_none() {
        pay(state, price);
    }
}

/// The Humanoid `humanoid`'s scales sized its R15 body: the Handles of the accessories joined to it are sized with the part each is
/// joined to. Those of one that comes into the Workspace are as they are joined ([`scaled`])
#[doc(hidden)]
pub fn fit(engine: &crate::dispatch::Engine, humanoid: InstanceId) {
    let mut state = engine.state.borrow_mut();
    let state = &mut *state;
    let reflection = &engine.reflection;
    let Some(names) = state.collection.accessories.names.filter(|_| !state.humanoids.scales.entering.contains(&humanoid)) else { return };
    let Some((holder, held)) = worn(engine, state, &names, humanoid, false, false) else { return };
    let hooks = engine.hooks.borrow();
    let _muted = Muted::raise(&state.sched.muted);
    let (welds, scales) = (welded(state, reflection, &names, holder), read_scales(state, &names, humanoid));
    for accessory in held {
        let Some(handle) = handle_of(state, reflection, &names, accessory) else { continue };
        // (the last: one to somewhere else stays before the one it was joined by)
        let joint = own_joints(state, reflection, &names, handle).last().or_else(|| welds.get(&handle)?.last().copied());
        let Some(joint) = joint else { continue };
        if !names.accessory.is_some_and(|class| is_a(state, reflection, accessory, class)) {
            continue;
        }
        let refers = |state: &State, id: InstanceId, name: NameId| state.dom.raw_get(id, name).and_then(Value::as_instance);
        let part = match state.dom.at(joint).name.as_bytes() {
            b"AccessoryRigidConstraint" => refers(state, joint, names.attachment1).and_then(|theirs| state.dom.get(theirs)?.parent),
            b"AccessoryWeld" => refers(state, joint, names.part1),
            _ => refers(state, joint, names.part0),
        };
        let original = original_size(state, reflection, &hooks, &names, handle);
        resize(state, reflection, &hooks, &names, (handle, &scales), (original, part.filter(|&part| state.dom.get(part).is_some())));
    }
}

fn cframe_of(state: &State, id: InstanceId, name: NameId) -> dom::CFrame {
    match state.dom.raw_get(id, name) {
        Some(Value::Dom(variant)) => match variant.as_ref() {
            Variant::CFrame(cframe) => *cframe,
            _ => dom::CFrame::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Matrix3::identity()),
        },
        _ => dom::CFrame::new(dom::Vector3::new(0.0, 0.0, 0.0), dom::Matrix3::identity()),
    }
}

fn cframe_value(cframe: dom::CFrame) -> Value {
    Value::Dom(Rc::new(Variant::CFrame(cframe)))
}

fn vector_of(state: &State, id: InstanceId, name: NameId) -> Option<dom::Vector3> {
    match state.dom.raw_get(id, name) {
        Some(Value::Vector3(vector)) => Some(*vector),
        _ => None,
    }
}

/// The joints of [`join`] in `handle` itself: its children `AccessoryWeld` (a JointInstance) and `AccessoryRigidConstraint` (a RigidConstraint)
fn own_joints<'a>(state: &'a State, reflection: &'a Reflection, names: &'a Names, handle: InstanceId) -> impl Iterator<Item = InstanceId> + 'a {
    state.dom.at(handle).children.iter().copied().filter(move |&child| {
        let name = state.dom.at(child).name.as_bytes();
        (name == b"AccessoryWeld" && is_a(state, reflection, child, names.joint)) || (name == b"AccessoryRigidConstraint" && is_a(state, reflection, child, names.rigid))
    })
}

/// The `HeadWeld`s in the Head of the character `holder`, each with the Handle it holds
fn head_welds<'a>(state: &'a State, reflection: &'a Reflection, names: &'a Names, holder: InstanceId) -> impl Iterator<Item = (InstanceId, InstanceId)> + 'a {
    let head = state.dom.find_child(holder, b"Head");
    head.into_iter().flat_map(|head| state.dom.at(head).children.iter().copied()).filter_map(move |child| {
        let weld = is_head_weld(state, reflection, names, child);
        Some((child, state.dom.raw_get(child, names.part1).filter(|_| weld)?.as_instance()?))
    })
}

fn is_head_weld(state: &State, reflection: &Reflection, names: &Names, id: InstanceId) -> bool {
    state.dom.at(id).name.as_bytes() == b"HeadWeld" && is_a(state, reflection, id, names.joint)
}

/// The Handles a character's Head holds, each with its `HeadWeld`s
type Welds = FxHashMap<InstanceId, Vec<InstanceId>>;

/// The [`Welds`] of the character `holder`: one look over its Head for all its accessories
fn welded(state: &State, reflection: &Reflection, names: &Names, holder: InstanceId) -> Welds {
    let mut welds = Welds::default();
    for (weld, held) in head_welds(state, reflection, names, holder) {
        welds.entry(held).or_default().push(weld);
    }
    welds
}

/// The joints `handle` has with a character ([`join`]'s): its own, and those of the character's `welds` that hold it
fn joints_of(state: &State, reflection: &Reflection, names: &Names, handle: InstanceId, welds: &Welds) -> Vec<InstanceId> {
    own_joints(state, reflection, names, handle).chain(welds.get(&handle).into_iter().flatten().copied()).collect()
}

/// Destroys the joints `handle` has with a character ([`joints_of`]), or the Welds `only`; returns whether there were any
fn unjoin(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, handle: InstanceId, welds: &Welds, only: bool) -> bool {
    let mut gone = joints_of(state, reflection, names, handle, welds);
    let any = !gone.is_empty();
    gone.retain(|&joint| !only || is_a(state, reflection, joint, names.joint));
    for joint in gone {
        super::players::destroy_tree(state, reflection, hooks, joint);
    }
    any
}

/// A character's attachments by name, the first that would meet a Handle's of each: (its place in that order, itself, its part)
type Points = FxHashMap<crate::dispatch::value::Str, (usize, InstanceId, InstanceId)>;

/// What the accessories a call joins meet on a character: one look over it for all of them
struct Body {
    points: Points,
    welds: Welds,
}

fn body_of(state: &State, reflection: &Reflection, names: &Names, holder: InstanceId) -> Body {
    Body { points: points(state, reflection, names, holder), welds: welded(state, reflection, names, holder) }
}

/// The attachments of the character `holder` an accessory can meet
fn points(state: &State, reflection: &Reflection, names: &Names, holder: InstanceId) -> Points {
    let mut points = Points::default();
    let head = state.dom.find_child(holder, b"Head");
    // (the character's BasePart descendants in GetDescendants' order, an accessory's subtree left out, and what is under a HeadWeld, which
    // [`join`] may destroy)
    let mut stack: Vec<InstanceId> = state.dom.at(holder).children.iter().rev().copied().collect();
    while let Some(node) = stack.pop() {
        if is_a(state, reflection, node, names.accoutrement) || state.dom.at(node).parent == head && is_head_weld(state, reflection, names, node) {
            continue;
        }
        if is_a(state, reflection, node, names.base_part) {
            for &attachment in state.dom.at(node).children.iter().rev() {
                if is_a(state, reflection, attachment, names.attachment) {
                    let place = points.len();
                    points.entry(state.dom.at(attachment).name.clone()).or_insert((place, attachment, node));
                }
            }
        }
        stack.extend(state.dom.at(node).children.iter().rev().copied());
    }
    points
}

/// The character's attachment that meets one of the Handle's, the first of its `points` that does: (the Handle's attachment, the
/// character's, its part)
fn matched(state: &State, reflection: &Reflection, names: &Names, points: &Points, handle: InstanceId) -> Option<(InstanceId, InstanceId, InstanceId)> {
    let own = state.dom.at(handle).children.iter().copied().filter(|&child| is_a(state, reflection, child, names.attachment));
    let met = own.filter_map(|mine| points.get(&state.dom.at(mine).name).map(|&(place, theirs, part)| (place, mine, theirs, part)));
    met.min_by_key(|&(place, ..)| place).map(|(_, mine, theirs, part)| (mine, theirs, part))
}

/// What `handle` meets on the character `holder`, whose attachments are `points`
fn meets(state: &State, reflection: &Reflection, names: &Names, holder: InstanceId, points: &Points, handle: InstanceId) -> Met {
    let found = matched(state, reflection, names, points, handle);
    let head = if found.is_none() { state.dom.find_child(holder, b"Head").filter(|&head| is_a(state, reflection, head, names.base_part)) } else { None };
    (found, head)
}

/// The instance `id`'s property `name` refers to, while there is one
fn end_of(state: &State, id: InstanceId, name: NameId) -> Option<InstanceId> {
    state.dom.raw_get(id, name).and_then(Value::as_instance).filter(|&end| state.dom.get(end).is_some())
}

/// The joint `handle` has already that does for what it met on a character, whose HeadWelds were `welds`: of the name and class its rig
/// type takes ([`made_joint`]), from the Handle to there, or to nothing yet
fn fitting(state: &State, reflection: &Reflection, names: &Names, welds: &Welds, handle: InstanceId, (found, head): Met, r15: bool) -> Option<InstanceId> {
    let Some((mine, theirs, part)) = found else {
        // (one [`unjoin`] destroyed since has no parent)
        let holds = |&weld: &InstanceId| state.dom.get(weld).is_some_and(|weld| weld.parent == head) && end_of(state, weld, names.part0) == head;
        return welds.get(&handle)?.iter().copied().find(holds);
    };
    let (class, [from, to], ends) = if r15 { (names.rigid, [names.attachment0, names.attachment1], [mine, theirs]) } else { (names.weld, [names.part0, names.part1], [handle, part]) };
    own_joints(state, reflection, names, handle)
        .find(|&joint| is_a(state, reflection, joint, class) && end_of(state, joint, from) == Some(ends[0]) && end_of(state, joint, to).is_none_or(|end| end == ends[1]))
}

/// The body factor of a part of `kind` (lua/rigs.luau SCALING and BodyFactor, in float32 as Luau's vectors compute it):
/// { Normal, Slender }, measured at BodyTypeScale 1 with ProportionScale 0 and 1. An accessory's Head factor is the same on X as on Z
/// (the body's Head is a float step apart there): the seven Handle sizes humanoid_accessory_welds.luau and humanoid_accessory_match.luau
/// measured, default and scaled bodies, are (OriginalSize * factor) * axes to the float32 bit only so.
const SCALING: [(&str, [f64; 3], [f64; 3]); 9] = [
    ("Head", [0.942, 0.942, 0.942], [0.8962892293930054, 0.942, 0.8962892293930054]),
    ("UpperTorso", [1.033, 1.309, 1.14], [0.905346155166626, 1.204231858253479, 1.0133333206176758]),
    ("LowerTorso", [1.033, 1.309, 1.14], [0.9856870174407959, 1.0046048164367676, 1.0133333206176758]),
    ("UpperArm", [1.129, 1.342, 1.132], [1.0035555362701416, 1.2079209089279175, 1.0062222480773926]),
    ("LowerArm", [1.129, 1.342, 1.132], [1.0035555362701416, 1.2079209089279175, 1.0062222480773926]),
    ("Hand", [1.066, 1.174, 1.231], [0.9475555419921875, 1.174, 1.0942221879959106]),
    ("UpperLeg", [1.023, 1.506, 1.023], [0.9761450886726379, 1.4009301662445068, 0.909333348274231]),
    ("LowerLeg", [1.023, 1.506, 1.023], [0.9761450886726379, 1.3005181550979614, 0.909333348274231]),
    ("Foot", [1.079, 1.267, 1.129], [1.0295801162719727, 1.1332736015319824, 1.0035555362701416]),
];

/// A body part's kind by its name (rigs.luau KindOf): Head, or the kind its name ends with
fn kind_of(name: &[u8]) -> Option<usize> {
    if name == b"Head" {
        return Some(0);
    }
    SCALING.iter().skip(1).position(|(kind, _, _)| name.ends_with(kind.as_bytes())).map(|index| index + 1)
}

fn body_factor(kind: usize, body_type: f32, proportion: f32) -> [f32; 3] {
    let (_, normal, slender) = SCALING[kind];
    // (Vector3.new's floats; each operation rounded to float32, as Luau's vectors are)
    std::array::from_fn(|axis| {
        let (normal, slender) = (normal[axis] as f32, slender[axis] as f32);
        1.0 + body_type * ((normal + proportion * (slender - normal)) - 1.0)
    })
}

/// The Humanoid's scale value `name`, `missing` without one
fn scale_value(state: &State, names: &Names, humanoid: InstanceId, name: &[u8], missing: f64) -> f64 {
    state
        .dom
        .find_child(humanoid, name)
        .filter(|&value| Some(state.dom.at(value).class) == names.number_value)
        .and_then(|value| state.dom.number(value, names.value))
        .unwrap_or(missing)
}

/// Joins `accessory` to the character `holder` (whose Humanoid is `humanoid`, which has `body`) as the module's rules say:
/// the welds it had go, a joint that does already ([`fitting`]) stays, and any other stays beside the new one. The `scales` size the
/// Handle on an R15 body, and as its character comes in on an R6 one. Returns the price of the joint made and of the weld whose place it
/// took
fn join(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, accessory: InstanceId, (holder, humanoid, body): (InstanceId, InstanceId, &Body), (path, scales): (Path, Option<Scales>)) -> f64 {
    let Some(handle) = handle_of(state, reflection, names, accessory) else { return 0.0 };
    let r15 = is_r15(state, names, humanoid);
    // (an Accessory's alone: a plain Accoutrement gets none, measured)
    let sized = names.accessory.is_some_and(|class| is_a(state, reflection, accessory, class));
    let comes_in = matches!(path, Path::WithCharacter { .. });
    let sizes = r15 || comes_in;
    // (a body with no scale values comes in as it is: tools/parity/probes/live_body_scales.luau)
    let sized = sized && (path == Path::CameIn || sizes && scales.is_some());
    let original = sized.then(|| original_size(state, reflection, hooks, names, handle));
    if !is_a(state, reflection, holder, names.model) {
        return 0.0;
    }
    let (found, head) = meets(state, reflection, names, holder, &body.points, handle);
    if found.is_none() && head.is_none() {
        return 0.0;
    }
    let known = |weld: &InstanceId| state.collection.accessories.made.holds(*weld);
    let by_head = comes_in && (path == Path::WithCharacter { again: true } || body.welds.get(&handle).is_some_and(|welds| welds.iter().any(known)));
    let stays = !r15 && fitting(state, reflection, names, &body.welds, handle, (found, head), r15).is_some_and(|weld| known(&weld));
    let joined = if !stays && (r15 || state.collection.accessories.joins && path != Path::Scaled) {
        unjoin(state, reflection, hooks, names, handle, &body.welds, true)
    } else {
        !joints_of(state, reflection, names, handle, &body.welds).is_empty()
    };
    // (one joined already went with the resize: [`fit`])
    if let (true, Some(original), Some(scales)) = (sizes && !(joined && path == Path::Scaled), original, &scales) {
        resize(state, reflection, hooks, names, (handle, scales), (original, found.map(|(_, _, part)| part).or(head.filter(|_| by_head))));
    }
    let fits = fitting(state, reflection, names, &body.welds, handle, (found, head), r15);
    let (joint, parent) = fits.map_or_else(|| made_joint(state, reflection, names, (accessory, handle), (found, head), r15), |joint| (joint, handle));
    core::raw_set(state, reflection, hooks, handle, names.can_collide, Value::Bool(false));
    let price = if fits.is_none() { crate::dispatch::cost::created(reflection, state.dom.at(joint).class) + if joined { crate::dispatch::cost::DESTROYED } else { 0.0 } } else { 0.0 };
    if fits.is_none() {
        let _ = core::set_parent(state, reflection, hooks, joint, Some(parent));
    } else if let Some(met) = found {
        aim(state, reflection, hooks, names, joint, met, r15);
    }
    // (none of it in a character with no HumanoidRootPart: humanoid_accessories.luau "no-root-placed")
    if path == Path::CameIn && state.collection.accessories.server && state.dom.find_child(holder, b"HumanoidRootPart").is_some() {
        touchable(state, reflection, hooks, names, handle);
        if found.is_none() || !r15 {
            super::players::destroy_tree(state, reflection, hooks, joint);
            let (joint, parent) = made_joint(state, reflection, names, (accessory, handle), (found, head), r15);
            let _ = core::set_parent(state, reflection, hooks, joint, Some(parent));
        }
    }
    price
}

/// Gives a joint that stays ([`fitting`]) the end it lacks, and a Weld its attachments' places
fn aim(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, joint: InstanceId, (mine, theirs, part): (InstanceId, InstanceId, InstanceId), r15: bool) {
    let (to, end) = if r15 { (names.attachment1, theirs) } else { (names.part1, part) };
    if !r15 {
        for (name, attachment) in [(names.c0, mine), (names.c1, theirs)] {
            let place = cframe_of(state, attachment, names.cframe);
            if cframe_of(state, joint, name) != place {
                core::raw_set(state, reflection, hooks, joint, name, cframe_value(place));
            }
        }
    }
    if end_of(state, joint, to).is_none() {
        core::raw_set(state, reflection, hooks, joint, to, Value::Instance(end));
    }
}

/// The joint of `accessory`'s `handle` with what it met, not parented yet: (the joint, where it goes)
fn made_joint(
    state: &mut State,
    reflection: &Reflection,
    names: &Names,
    (accessory, handle): (InstanceId, InstanceId),
    (found, head): Met,
    r15: bool,
) -> (InstanceId, InstanceId) {
    match found {
        Some((mine, theirs, _)) if r15 => {
            let rigid = core::create_named(state, reflection, names.rigid, "AccessoryRigidConstraint");
            core::raw_set_silent(state, reflection, rigid, names.attachment0, Value::Instance(mine));
            core::raw_set_silent(state, reflection, rigid, names.attachment1, Value::Instance(theirs));
            (rigid, handle)
        }
        Some((mine, theirs, part)) => {
            let weld = core::create_named(state, reflection, names.weld, "AccessoryWeld");
            made(state, weld);
            let (c0, c1) = (cframe_of(state, mine, names.cframe), cframe_of(state, theirs, names.cframe));
            core::raw_set_silent(state, reflection, weld, names.c0, cframe_value(c0));
            core::raw_set_silent(state, reflection, weld, names.c1, cframe_value(c1));
            core::raw_set_silent(state, reflection, weld, names.part0, Value::Instance(handle));
            core::raw_set_silent(state, reflection, weld, names.part1, Value::Instance(part));
            (weld, handle)
        }
        None => {
            let head = head.expect("a Head without a match");
            let weld = core::create_named(state, reflection, names.weld, "HeadWeld");
            made(state, weld);
            let top = dom::CFrame::new(dom::Vector3::new(0.0, 0.5, 0.0), dom::Matrix3::identity());
            let point = cframe_of(state, accessory, names.attachment_point);
            core::raw_set_silent(state, reflection, weld, names.c0, cframe_value(top));
            core::raw_set_silent(state, reflection, weld, names.c1, cframe_value(point));
            core::raw_set_silent(state, reflection, weld, names.part0, Value::Instance(head));
            core::raw_set_silent(state, reflection, weld, names.part1, Value::Instance(handle));
            (weld, head)
        }
    }
}

/// Remembers that the engine made `weld` ([`in_kinds::Made`])
fn made(state: &mut State, weld: InstanceId) {
    let State { collection, dom, .. } = state;
    collection.accessories.made.add(weld, |weld| dom.get(weld).is_some());
}

/// The Handle's `OriginalSize` (a Vector3Value child), made from its Size when it has none
fn original_size(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, handle: InstanceId) -> dom::Vector3 {
    let named = |&child: &InstanceId| state.dom.at(child).class == names.vector3_value && state.dom.at(child).name.as_bytes() == b"OriginalSize";
    if let Some(kept) = state.dom.at(handle).children.iter().copied().find(named) {
        return vector_of(state, kept, names.value).unwrap_or(dom::Vector3::new(0.0, 0.0, 0.0));
    }
    let size = vector_of(state, handle, names.size).unwrap_or(dom::Vector3::new(1.0, 1.0, 1.0));
    // On a replicated move, resize before taking the weld's offsets, but let the server send the OriginalSize child
    // (loopback/accessory_rigs_saved_more.luau).
    if state.collection.tools.receiving() { return size; }
    let kept = core::create_named(state, reflection, names.vector3_value, "OriginalSize");
    core::raw_set_silent(state, reflection, kept, names.value, Value::Vector3(size));
    let _ = core::set_parent(state, reflection, hooks, kept, Some(handle));
    size
}

/// An R15 body's Handle sized by its scales: (OriginalSize * factor) * axes, each attachment's position (position * factor) * axes, or,
/// of a Handle sized before, times its new size over the one it had; `part` the character's part it is joined to (none for the HeadWeld)
fn resize(state: &mut State, reflection: &Reflection, hooks: &Hooks, names: &Names, (handle, scales): (InstanceId, &Scales), (original, part): (dom::Vector3, Option<InstanceId>)) {
    let kind = part.and_then(|part| kind_of(state.dom.at(part).name.as_bytes()));
    let factor = kind.map_or([1.0; 3], |kind| body_factor(kind, scales.body_type, scales.proportion));
    let axes = if kind == Some(0) { [scales.head; 3] } else { scales.body };
    let scaled = |v: [f32; 3]| dom::Vector3::new((v[0] * factor[0]) * axes[0], (v[1] * factor[1]) * axes[1], (v[2] * factor[2]) * axes[2]);
    let size = scaled([original.x, original.y, original.z]);
    let was = vector_of(state, handle, names.size).filter(|&was| was != original && was.x * was.y * was.z != 0.0);
    let moved = |v: [f32; 3]| was.map_or_else(|| scaled(v), |was| dom::Vector3::new(v[0] * (size.x / was.x), v[1] * (size.y / was.y), v[2] * (size.z / was.z)));
    // (stored as a write of Size is: held at 2048 studs, and one with an axis that is infinite or NaN not at all; the attachments go by the size asked for)
    let held = dom::Vector3::new(size.x.clamp(0.001, 2048.0), size.y.clamp(0.001, 2048.0), size.z.clamp(0.001, 2048.0));
    if [size.x, size.y, size.z].iter().all(|axis| axis.is_finite()) && vector_of(state, handle, names.size) != Some(held) {
        core::raw_set(state, reflection, hooks, handle, names.size, Value::Vector3(held));
    }
    let attachments: Vec<InstanceId> = state.dom.at(handle).children.iter().copied().filter(|&child| is_a(state, reflection, child, names.attachment)).collect();
    for attachment in attachments {
        let at = cframe_of(state, attachment, names.cframe);
        let position = moved([at.position.x, at.position.y, at.position.z]);
        if position != at.position {
            core::raw_set(state, reflection, hooks, attachment, names.cframe, cframe_value(dom::CFrame::new(position, at.orientation)));
        }
    }
}
