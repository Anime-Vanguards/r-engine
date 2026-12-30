//! The `animation::source` operations compiled in `r-engine`.

use super::*;
use rbx_dom_weak::WeakDom;

/// A copy of the registered clip `uri` names as it was registered, as new unparented instances. GetAnimationClipAsync's
/// (`bare` false) is a clone of the instance while that still has the content it was registered with, as before
/// clips were kept, else (and when an attribute holds an instance: [`crate::behaviors::instance::KeptTree`]) made from what was kept; GetKeyframeSequenceAsync's (`bare`) is always made from what was
/// kept, without the clip's own Name, attributes and tags (measured: a sequence named "Seq" with an attribute and a
/// tag comes back named "KeyframeSequence" with neither, its Loop, Priority and everything below it as they were).
fn copy_of_registered(engine: &Engine, uri: &str, registered: InstanceId, bare: bool) -> Option<InstanceId> {
    let holds = loader(engine).borrow().kept.get(uri.trim()).is_some_and(|(_, kept)| kept.holds_instances());
    if !bare && !holds && !changed_since(engine, uri, registered) {
        return crate::behaviors::lua::instance::clone(engine, registered);
    }
    let slot = loader(engine).borrow();
    let (_, kept) = slot.kept.get(uri.trim())?;
    let mut state = engine.state.borrow_mut();
    let copy = kept.make(&mut state, &engine.reflection, bare);
    // (priced as the clone it stands for, without the first-of-a-frame and cold-source parts: cost.rs)
    let work: f64 = kept.nodes().iter().map(|node| crate::behaviors::cost::cloned(&engine.reflection, node.class)).sum();
    state.sched.charge(work);
    crate::behaviors::boundary::add_cost(work);
    Some(copy)
}

/// A new, unparented copy of the KeyframeSequence the AnimationId `uri` names
/// (KeyframeSequenceProvider:GetKeyframeSequenceAsync): the registered sequence cloned, else the
/// file's sequence made as instances. Err when it could not load or there is nothing to load.
pub fn sequence(engine: &Engine, uri: &str) -> Result<InstanceId, String> {
    // (measured: the id of an instance that is no clip raises [`NOT_VALID`] the first time it is asked for in a
    // session, and from then on gives one KeyframeSequence without keyframes, the same instance every time)
    if no_clip(engine, uri) {
        if let Some(copy) = earlier_copy(engine, uri, true) {
            return Ok(copy);
        }
        let dom = WeakDom::new(rbx_dom_weak::InstanceBuilder::new("KeyframeSequence"));
        let plan = ModelPlan::new(&engine.reflection, &dom, &[dom.root_ref()]);
        let made = plan.instantiate(engine, None).first().copied().ok_or_else(|| format!("{uri}: no KeyframeSequence could be made of it"))?;
        keep_copy(engine, uri, true, made);
        return Err(NOT_VALID.into());
    }
    // (measured: an `active://` id is looked up among KeyframeSequenceProvider's own, whose instance itself comes back;
    // one of AnimationClipProvider's is unknown here)
    if let Some(found) = active_sequence(engine, uri) {
        return found;
    }
    if let Some(copy) = earlier_copy(engine, uri, true) {
        return Ok(copy);
    }
    provider_result(engine, uri, true, sequence_made(engine, uri))
}

/// First copies on a playing Studio 0.751 client. 35 of 36 returned before PreAnimation.
/// Cancelling the thread left all six requests cached. Only the clip getter also waited
/// on an overlapping request. Both getters already reported Success at dispatch.
#[doc(hidden)]
pub fn request_copy(engine: &Engine, uri: &str, sequences: bool) -> Option<(InstanceId, bool)> {
    if let Some(response) = provider_copy(engine, uri, sequences) {
        return Some(response);
    }
    if !needs_provider_response(engine, uri, sequences) {
        return None;
    }
    let copy = if sequences {
        begin_sequence_copy(engine, uri)?
    } else {
        let copy = animation_clip(engine, uri).ok()?;
        wait_for_clip(engine, uri);
        copy
    };
    crate::behaviors::services::content_provider::finish(engine, uri, true);
    Some((copy, true))
}

fn provider_result(engine: &Engine, uri: &str, sequences: bool, result: Result<InstanceId, String>) -> Result<InstanceId, String> {
    if !is_registered(engine, uri) && !uri.is_empty() {
        crate::behaviors::services::content_provider::finish(engine, uri, result.is_ok());
    }
    result.map(|copy| keep_copy(engine, uri, sequences, copy))
}

fn sequence_made(engine: &Engine, uri: &str) -> Result<InstanceId, String> {
    match locate(engine, uri, false)? {
        Found::Fetching(_) => Err(on_its_way(uri)),
        Found::Nothing if uri.is_empty() => Err(content_id::null_id()),
        Found::Nothing => Err(format!("{uri}: this engine loads no animation files")),
        Found::Registered(registered) => {
            let made = {
                let slot = loader(engine).borrow();
                // (of the clip as it was registered)
                slot.kept.get(uri.trim()).and_then(|(_, kept)| {
                    let tree = clip::KeptView { tree: kept, reflection: &engine.reflection };
                    (tree.class(0) == "CurveAnimation").then(|| super::super::curve_clip::sequence(&tree, 0))
                })
            };
            match made {
                Some((dom, sequence)) => {
                    let plan = ModelPlan::new(&engine.reflection, &dom, &[sequence]);
                    plan.instantiate(engine, None).first().copied().ok_or_else(|| format!("{uri}: no KeyframeSequence could be made of it"))
                }
                None => copy_of_registered(engine, uri, registered, true).ok_or_else(|| format!("{uri}: its registered KeyframeSequence was not kept")),
            }
        }
        Found::Saved(saved) => {
            let made = saved.sequence.instantiate(engine, None).first().copied();
            made.map(|copy| bare_root(engine, copy)).ok_or_else(|| format!("{uri}: no KeyframeSequence could be made of it"))
        }
        Found::File(file) => {
            let plan = sequence_from_file(engine, &file)?;
            let made = plan.instantiate(engine, None).first().copied();
            made.map(|copy| bare_root(engine, copy)).ok_or_else(|| format!("{}: the asset holds no KeyframeSequence", file.display()))
        }
    }
}

/// The clip the AnimationId `uri` names (AnimationClipProvider:GetAnimationClipAsync): a new,
/// unparented copy of the registered clip or of the file's, a KeyframeSequence or a CurveAnimation
/// as it is; the registered instance itself for an `active://` id (measured in Studio 0.747). Err
/// when it could not load or there is nothing to load: [`NEVER`] for the id of a registered instance
/// that is no clip, which Studio never answers (the call was still waiting after 110 s).
pub fn animation_clip(engine: &Engine, uri: &str) -> Result<InstanceId, String> {
    if no_clip(engine, uri) {
        return Err(NEVER.into());
    }
    if let Some(copy) = earlier_copy(engine, uri, false) {
        return Ok(copy);
    }
    let copy = provider_result(engine, uri, false, animation_clip_made(engine, uri))?;
    loaded(engine, uri);
    if played_copy(engine, uri) == Some(copy) {
        super::super::copy_given(engine, uri, copy);
    }
    Ok(copy)
}

fn animation_clip_made(engine: &Engine, uri: &str) -> Result<InstanceId, String> {
    match locate(engine, uri, false)? {
        Found::Fetching(_) => Err(on_its_way(uri)),
        Found::Nothing if uri.is_empty() => Err(content_id::null_id()),
        Found::Nothing => Err(format!("{uri}: this engine loads no animation files")),
        Found::Registered(registered) if uri.trim().starts_with("active://") => Ok(registered),
        Found::Saved(saved) => saved.original.instantiate(engine, None).first().copied().ok_or_else(|| format!("{uri}: no AnimationClip could be made of it")),
        Found::Registered(registered) => copy_of_registered(engine, uri, registered, false).ok_or_else(|| format!("{uri}: its registered clip was not kept")),
        Found::File(file) => {
            let plan = animation_clip_from_file(engine, &file)?;
            plan.instantiate(engine, None).first().copied().ok_or_else(|| format!("{}: the asset holds no animation clip", file.display()))
        }
    }
}
