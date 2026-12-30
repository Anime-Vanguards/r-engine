//! What the crate `engine` has of `world`, which itself is in `world`

use super::*;
use super::model_bounds::in_engine as model_bounds;
use glam::Affine3A;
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
/// Workspace's the identity, and none at all leaves its own CFrame as its world one.
///
/// An attachment hangs from in turn what its own holder hangs from, times its own frame: a bone where its animation puts it
/// (CFrame * Transform, so a chain carries its parents' animation), any other attachment its CFrame. Measured in Studio: a child
/// bone's WorldCFrame carries its parent bone's Transform (not its own), and an Attachment under a bone follows the bone's
/// TransformedWorldCFrame. The chain is walked up with each attachment's frame kept and multiplied from the top down, not
/// recursed through: a script can nest attachments deeper than any thread's stack holds frames for.
#[doc(hidden)]
pub fn hung_from(state: &State, engine: &Engine, id: InstanceId) -> Affine3A {
    hung(state, engine, id, None).unwrap_or(Affine3A::IDENTITY)
}

/// What an attachment hangs from ([`hung_from`]), relative to `part`: the frames of the attachments between them, the same wherever the
/// part is. None if it is another part or a model that it hangs from.
#[doc(hidden)]
pub fn hung_in(state: &State, engine: &Engine, id: InstanceId, part: InstanceId) -> Option<Affine3A> {
    hung(state, engine, id, Some(part))
}

fn hung(state: &State, engine: &Engine, id: InstanceId, within: Option<InstanceId>) -> Option<Affine3A> {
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
            Holder::Part(part) if within == Some(part) => break Affine3A::IDENTITY,
            _ if within.is_some() => return None,
            Holder::Part(part) => break frame::affine_of(state.dom.raw_get(part, cframe_name(engine))),
            Holder::Model(model) => break model_pivot(state, engine, model),
            Holder::None => break Affine3A::IDENTITY,
        }
    };
    Some((0..count).rev().fold(top, |frame, index| frame * if index < INLINE { inline[index] } else { spill[index - INLINE] }))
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
            return Holder::Part(ancestor);
        }
        if reflection.is_a(class, "Model") && !reflection.is_a(class, "WorldRoot") {
            return Holder::Model(ancestor);
        }
        if reflection.is_a(class, "PVInstance") {
            return Holder::None;
        }
        at = state.dom.parent_of(ancestor);
    }
    Holder::None
}

/// Model:GetPivot as lua/services.luau has it: the PrimaryPart's pivot, else the stored WorldPivotData, else the centre of its parts'
/// box along the axes of the part that covers the most ground, turned as that part is (the identity without parts).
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
    // (in the order Model:GetPivot comes to them: the first of the parts that cover the most ground turns the box)
    let mut parts = Vec::new();
    let mut stack = vec![model];
    while let Some(node) = stack.pop() {
        if reflection.is_a(state.dom.at(node).class, "BasePart") {
            let size = match state.dom.raw_get(node, size_name) {
                Some(Value::Vector3(size)) => [size.x, size.y, size.z],
                _ => [0.0; 3],
            };
            parts.push(model_bounds::Part { frame: model_bounds::Frame::of(state.dom.raw_get(node, cframe)).unwrap_or(model_bounds::Frame::IDENTITY), size });
        }
        stack.extend(state.dom.children_of(node).iter().rev().copied());
    }
    model_bounds::loose_pivot(&parts).to_affine()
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
