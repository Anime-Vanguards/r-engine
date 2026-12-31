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
    provider_result(engine, uri, true, sequence_made(engine, uri, None))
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

/// Validate before looking up an earlier copy. A linked Studio server rejects
/// numeric ids even when the previous HTTP spelling left the clip in memory
/// (0.751, api_provider_invalids). An explicitly mounted clip is a local source.
#[doc(hidden)]
pub fn validate_provider(engine: &Engine, uri: &str) -> Result<(), String> {
    if is_registered(engine, uri) {
        return Ok(());
    }
    if uri.is_empty() {
        return Err(content_id::null_id());
    }
    if engine.options.studio && engine.options.server() && engine.loopback().is_some()
        && let Some(message) = content_id::paired_provider_rejection(uri)
        && !content_id::animation(uri).ok().flatten().is_some_and(|id| supplied_clip(engine, id))
    {
        return Err(message);
    }
    content_id::animation(uri).map(|_| ())
}

/// Dispatch before trying to yield. A second sequence getter sees the same empty
/// root, even after a missing asset, while clip getters wait. Zero and the bare
/// scheme have separate copies, but only zero reports a status (api_provider_zero).
#[doc(hidden)]
pub fn begin_provider_file(engine: &Engine, uri: &str, sequences: bool) -> Option<String> {
    use crate::behaviors::services::content_provider::{self, Status};
    if is_registered(engine, uri) || !crate::behaviors::fetches::loading(engine)?.download
        || engine.options.offline && reads_without_clip(uri)
    {
        return None;
    }
    let key = content_id::provider_key(uri).ok()?;
    if sequences {
        let class = engine.reflection.class_id("KeyframeSequence")?;
        let root = crate::behaviors::instance::create(&mut engine.state.borrow_mut(), &engine.reflection, class);
        keep_copy(engine, &key, true, root);
    }
    if key != "rbxassetid://" {
        if crate::behaviors::fetches::live(engine) {
            // The first reader attaches the receipt when it submits the download.
            content_provider::set(engine, &mut engine.state.borrow_mut(), &key, Status::Loading);
        } else {
            content_provider::animation_wait(engine, &key, content_provider::batch_number(engine));
        }
    }
    Some(key)
}

/// A later track or preload can retry a failed download before the getter's next
/// frame. A failure belongs to the original request, regardless of the new file.
#[doc(hidden)]
pub fn submit_provider_file(engine: &Engine, key: &str) -> Option<ProviderDownload> {
    if !crate::behaviors::fetches::live(engine) { return None }
    let Found::Fetching(name) = locate(engine, key, true).ok()? else { return None };
    let receipt = crate::behaviors::fetches::Receipt::pending(engine, &name);
    let number = crate::behaviors::services::content_provider::batch_number(engine);
    if key != "rbxassetid://" {
        crate::behaviors::services::content_provider::animation_download(engine, key, &receipt, number);
    }
    Some(ProviderDownload { receipt, number })
}

#[doc(hidden)]
pub struct ProviderDownload {
    receipt: crate::behaviors::fetches::Receipt,
    number: u64,
}

impl ProviderDownload {
    /// A retry can reach the same provider before its previous worker polls.
    /// Test the receipt without delivering a warning or publishing a status.
    #[doc(hidden)]
    pub fn failed(&self) -> bool {
        matches!(self.receipt.result(), Some(Err(_)))
    }

    #[doc(hidden)]
    pub fn poll(&self, engine: &Engine, key: &str) -> (bool, Option<String>) {
        use crate::behaviors::services::content_provider;
        let error = match self.receipt.result() {
            None => return (false, None),
            Some(Ok(())) => return (true, None),
            Some(Err(message)) => message,
        };
        crate::behaviors::files::note_unchecked("an animation failed to load");
        report_provider_error(engine, key, error);
        // Both readers report their own failure, even if the first already
        // started a retry. Only the current request can take it off the queue.
        if content_provider::status(engine, key) == "Loading" {
            content_provider::finish_delivery(engine, key, false, self.number);
        }
        (true, Some(format!("Failed to load animation {key}: {error}")))
    }
}

fn report_provider_error(engine: &Engine, key: &str, error: &str) {
    // Never print arbitrary worker errors, a cache path or a caller's query as an Output warning.
    if let Ok(Some(id)) = content_id::animation(key)
        && error == format!("rbxassetid://{id}: Request asset was not found")
    {
        engine.warn(format!("ContentId: {key} failed due to: Request asset was not found"));
    }
}

/// Resolve the request that created the empty root. Overlapping readers can have
/// edited or destroyed that root while the host was waiting for the bytes.
#[doc(hidden)]
pub fn finish_provider_sequence(engine: &Engine, uri: &str) -> Result<InstanceId, String> {
    let copy = earlier_copy(engine, uri, true);
    provider_result(engine, uri, true, sequence_made(engine, uri, copy))
}

fn provider_result(engine: &Engine, uri: &str, sequences: bool, result: Result<InstanceId, String>) -> Result<InstanceId, String> {
    if !is_registered(engine, uri) && !uri.is_empty() && uri != "rbxassetid://" {
        crate::behaviors::services::content_provider::finish(engine, uri, result.is_ok());
        if let Err(error) = &result && let Ok(key) = content_id::provider_key(uri) {
            report_provider_error(engine, &key, error);
        }
    }
    result.map(|copy| {
        if earlier_copy(engine, uri, sequences) == Some(copy) { copy } else { keep_copy(engine, uri, sequences, copy) }
    })
}

fn fill_sequence(engine: &Engine, plan: &ModelPlan, root: InstanceId) {
    let children = plan.fill_bare_root(engine, root);
    // This root was already visible to other callers. A WaitForChild they issued
    // while the file was in flight can now read the fully populated keyframe.
    let mut state = engine.state.borrow_mut();
    if !state.sched.child_waiters_empty() {
        for child in children {
            crate::behaviors::scheduler::child_named(&mut state, root, child);
        }
    }
}

fn sequence_made(engine: &Engine, uri: &str, pending: Option<InstanceId>) -> Result<InstanceId, String> {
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
            if let Some(copy) = pending {
                fill_sequence(engine, &saved.sequence, copy);
                return Ok(copy);
            }
            let made = saved.sequence.instantiate(engine, None).first().copied();
            made.map(|copy| bare_root(engine, copy)).ok_or_else(|| format!("{uri}: no KeyframeSequence could be made of it"))
        }
        Found::File(file) => {
            let plan = sequence_from_file(engine, &file)?;
            if let Some(copy) = pending {
                fill_sequence(engine, &plan, copy);
                return Ok(copy);
            }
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
