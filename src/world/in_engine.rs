//! What the crate `engine` has of `world`, which itself is in `world`

use super::*;
use glam::Affine3A;
use glam::Vec3;
use rbx_dom_weak::types::Variant;

#[doc(hidden)]
pub fn name(engine: &Engine, text: &str) -> Option<NameId> {
    engine.reflection.name_id(text)
}

/// The interned name "CFrame" (not one of reflection.rs's pre-interned names).
pub fn cframe_name(engine: &Engine) -> NameId {
    engine.reflection.name_id("CFrame").expect("the reflection names CFrame")
}

/// An instance's world CFrame as Roblox places it: a part's CFrame, an attachment's (a bone's too)
/// parent's frame times its own, anything else the identity.
pub fn world_cframe(state: &State, engine: &Engine, id: InstanceId) -> Affine3A {
    let reflection = &engine.reflection;
    let class = state.dom.at(id).class;
    if reflection.is_a(class, "Attachment") {
        let own = frame::affine_of(state.dom.raw_get(id, cframe_name(engine)));
        return hung_from(state, engine, id) * own;
    }
    if reflection.is_a(class, "BasePart") {
        return frame::affine_of(state.dom.raw_get(id, cframe_name(engine)));
    }
    Affine3A::IDENTITY
}

/// The frame an attachment hangs from, measured in Studio (2026-10-17): its nearest ancestor that is
/// an attachment, a part or a model, past Folders, Configurations, Accessories and the like; a model's
/// is its pivot (one without parts or a stored pivot: the identity), a WorldModel's or the
/// Workspace's the identity, and none at all leaves its own CFrame as its world one. An effect kept its beams' attachments in a Folder
/// under a ball part: r-engine hung them from the origin, 2,900 studs off Studio's.
///
/// An attachment hangs from in turn what its own holder hangs from, times its own frame: a bone where its animation puts it
/// (CFrame * Transform, so a chain carries its parents' animation), any other attachment its CFrame. Measured in Studio: a child
/// bone's WorldCFrame carries its parent bone's Transform (not its own), and an Attachment under a bone follows the bone's
/// TransformedWorldCFrame (an animated creature rig: the attachments on its animated bones were 74 studs off Studio's, at their
/// rest pose). The chain is walked up with each attachment's frame kept and multiplied from the top down, not recursed through:
/// a script can nest attachments deeper than any thread's stack holds frames for.
#[doc(hidden)]
pub fn hung_from(state: &State, engine: &Engine, id: InstanceId) -> Affine3A {
    // (the frames of the attachments above, nearest first: the first few in place, so a short chain allocates nothing)
    const INLINE: usize = 8;
    let mut inline = [Affine3A::IDENTITY; INLINE];
    let mut spill: Vec<Affine3A> = Vec::new();
    let mut count = 0;
    let mut from = id;
    let top = loop {
        match holder(state, engine, from) {
            Holder::Attachment(attachment) => {
                let own = if engine.reflection.is_a(state.dom.at(attachment).class, "Bone") {
                    transformed_cframe(state, engine, attachment)
                } else {
                    frame::affine_of(state.dom.raw_get(attachment, cframe_name(engine)))
                };
                if count < INLINE {
                    inline[count] = own;
                } else {
                    spill.push(own);
                }
                count += 1;
                from = attachment;
            }
            Holder::Top(frame) => break frame,
        }
    };
    (0..count).rev().fold(top, |frame, index| frame * if index < INLINE { inline[index] } else { spill[index - INLINE] })
}

/// The holder of `id`: its nearest ancestor that is an attachment, a part or a model, past the rest
fn holder(state: &State, engine: &Engine, id: InstanceId) -> Holder {
    let reflection = &engine.reflection;
    let mut at = state.dom.parent_of(id);
    while let Some(ancestor) = at {
        let class = state.dom.at(ancestor).class;
        if reflection.is_a(class, "Attachment") {
            return Holder::Attachment(ancestor);
        }
        if reflection.is_a(class, "BasePart") {
            return Holder::Top(frame::affine_of(state.dom.raw_get(ancestor, cframe_name(engine))));
        }
        if reflection.is_a(class, "Model") && !reflection.is_a(class, "WorldRoot") {
            return Holder::Top(model_pivot(state, engine, ancestor));
        }
        if reflection.is_a(class, "PVInstance") {
            return Holder::Top(Affine3A::IDENTITY);
        }
        at = state.dom.parent_of(ancestor);
    }
    Holder::Top(Affine3A::IDENTITY)
}

/// Model:GetPivot as lua/services.luau has it: the PrimaryPart's pivot, else the stored
/// WorldPivotData, else the centre of its parts' world-axis bounds (the identity without parts).
#[doc(hidden)]
pub fn model_pivot(state: &State, engine: &Engine, model: InstanceId) -> Affine3A {
    let reflection = &engine.reflection;
    if let Some(Value::Instance(primary)) = name(engine, "PrimaryPart").and_then(|primary| state.dom.raw_get(model, primary)) {
        let offset = name(engine, "PivotOffset").map(|offset| frame::affine_of(state.dom.raw_get(*primary, offset))).unwrap_or(Affine3A::IDENTITY);
        return frame::affine_of(state.dom.raw_get(*primary, cframe_name(engine))) * offset;
    }
    if let Some(stored) = name(engine, "WorldPivotData").and_then(|data| state.dom.at(model).stored(data))
        && matches!(stored, Value::Dom(variant) if matches!(**variant, Variant::CFrame(_) | Variant::OptionalCFrame(Some(_))))
    {
        return frame::affine_of(Some(stored));
    }
    let (Some(size_name), cframe) = (name(engine, "Size"), cframe_name(engine)) else { return Affine3A::IDENTITY };
    let mut bounds: Option<(Vec3, Vec3)> = None;
    let mut stack = vec![model];
    while let Some(node) = stack.pop() {
        if reflection.is_a(state.dom.at(node).class, "BasePart") {
            let transform = frame::affine_of(state.dom.raw_get(node, cframe));
            let half = match state.dom.raw_get(node, size_name) {
                Some(Value::Vector3(size)) => Vec3::new(size.x, size.y, size.z) / 2.0,
                _ => Vec3::ZERO,
            };
            for corner in 0..8 {
                let sign = Vec3::new(if corner & 1 == 0 { -1.0 } else { 1.0 }, if corner & 2 == 0 { -1.0 } else { 1.0 }, if corner & 4 == 0 { -1.0 } else { 1.0 });
                let point = transform.transform_point3(half * sign);
                bounds = Some(bounds.map_or((point, point), |(low, high)| (low.min(point), high.max(point))));
            }
        }
        stack.extend(state.dom.children_of(node).iter().copied());
    }
    bounds.map_or(Affine3A::IDENTITY, |(low, high)| Affine3A::from_translation((low + high) / 2.0))
}

/// Bone.TransformedCFrame: CFrame * Transform, relative to its parent.
#[doc(hidden)]
pub fn transformed_cframe(state: &State, engine: &Engine, id: InstanceId) -> Affine3A {
    let own = frame::affine_of(state.dom.raw_get(id, cframe_name(engine)));
    let transform = name(engine, "Transform").map(|transform| frame::affine_of(state.dom.raw_get(id, transform))).unwrap_or(Affine3A::IDENTITY);
    own * transform
}

/// The WorldRoot `id` is in (its nearest WorldRoot ancestor: the Workspace or a WorldModel), from the homes the dom keeps
/// ([`keep_homes`]): one lookup, or two past JointsService, however deep `id` is.
#[doc(hidden)]
pub fn world_root_of(state: &State, reflection: &super::super::Reflection, world_root: super::super::ClassId, id: InstanceId) -> Option<InstanceId> {
    let mut home = state.dom.home(id);
    while let Some(node) = home {
        if reflection.class(state.dom.at(node).class).is_a(world_root) {
            return Some(node);
        }
        home = state.dom.home(node);
    }
    None
}
