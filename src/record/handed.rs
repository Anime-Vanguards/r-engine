//! What a streaming recorder has handed a renderer, as two hashes a host compares two runs by: the light it draws with
//! ([`Recorder::light_hash`]) and everything ([`Recorder::takes_hash`]). They are of what was handed over, not of the DataModel: a
//! recorder that leaves something out (a loopback server's Lighting, once) hands on another picture from the same DataModel.
//!
//! The same in two runs of one build, and in any build that hands on the same: the order a take lists an instance's properties or its
//! actions in follows hash tables, which differ from process to process, so neither counts, save how many of an emitter's Clear()s
//! and Emit()s come before an Emit(): those are in the script's order, which says what a Clear() takes and which burst is which. Nor do
//! the random referents rbx-dom gives file roots (the values of those that light the scene are in the light's hash).

use std::fmt::Write;

use rustc_hash::FxHashMap;

use super::{
    Inner, JsonHash, Record, Recorder, hash_json,
    stream::{DeltaAction, LiveDeltaFrame},
};

/// A hash of text as it is formatted
struct Text(JsonHash);

impl Write for Text {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.mix_bytes(text.as_bytes());
        Ok(())
    }
}

/// The hash of `what`, formatted
fn of(what: std::fmt::Arguments<'_>) -> u64 {
    let mut text = Text(JsonHash::new());
    let _ = text.write_fmt(what);
    text.0.finish()[0]
}

/// The hash of things in any order: their hashes added up
fn any_order(hashes: impl Iterator<Item = u64>) -> u64 {
    hashes.fold(0, u64::wrapping_add)
}

/// The tracked values of `record` as last handed over: those it appeared with, and what changed since
fn values(inner: &Inner, record: &Record) -> u64 {
    let name = |name| inner.names_of.get(&name).map_or("", |text| &**text);
    let first = record.file.iter().map(|(id, value)| (*id, hash_json(value))).chain(record.file_hashes.iter().copied()).filter(|(id, _)| !record.last.contains_key(id));
    let last = record.last.iter().map(|(id, value)| (*id, hash_json(value)));
    any_order(first.chain(last).map(|(id, value)| of(format_args!("{} {value:x?}", name(id)))))
}

impl Inner {
    fn light_hash(&self) -> u64 {
        let stated = self.starting_lighting.as_ref().map_or(0, |values| any_order(values.iter().map(|(name, value)| of(format_args!("stated {name} {value:?}")))));
        let services = [("Lighting", &self.lighting), ("Clouds", &self.clouds)];
        let services = any_order(services.into_iter().filter_map(|(name, record)| Some(of(format_args!("{name} {:x}", values(self, record.as_ref()?))))));
        let records = any_order(self.light_records.iter().map(|&index| {
            let record = &self.records[index];
            let shown = self.present.get(index).copied().unwrap_or(false);
            of(format_args!("{} {} {shown} {:x}", record.class_name, record.path, values(self, record)))
        }));
        of(format_args!("{} {stated:x} {services:x} {records:x}", self.states_lighting))
    }

    /// Adds `take` to the running hash, when a host asked for one
    #[doc(hidden)]
    pub fn hash_take(&mut self, take: &LiveDeltaFrame) {
        let Some(so_far) = self.takes_hash else { return };
        let instances = take.instances.iter().fold(0u64, |before, instance| {
            let properties = any_order(instance.properties.iter().map(|(name, value)| of(format_args!("{name} {value:?}"))));
            let refs = any_order(instance.inline_refs.iter().map(|(name, target)| of(format_args!("{name} {target}"))));
            of(format_args!(
                "{before:x} {} {:?} {:?} {:?} {} {} {} {properties:x} {refs:x}",
                instance.record_id, instance.parent_record, instance.parent_folder, instance.create_folder, instance.class_name, instance.name, instance.path
            ))
        });
        let refs = any_order(take.refs.iter().map(|entry| of(format_args!("{entry:?}"))));
        let actions = any_order({
            let mut calls: FxHashMap<u32, u32> = FxHashMap::default();
            take.actions.iter().map(move |action| {
                let before = match action {
                    DeltaAction::Clear { record_id, .. } | DeltaAction::Emit { record_id, .. } => {
                        let calls = calls.entry(*record_id).or_default();
                        *calls += 1;
                        *calls - 1
                    }
                    _ => 0,
                };
                if before > 0 && matches!(action, DeltaAction::Emit { .. }) {
                    of(format_args!("{action:?} after {before}"))
                } else {
                    of(format_args!("{action:?}"))
                }
            })
        });
        let motion = any_order(take.motion.iter().map(|motion| {
            let keys = &take.motion_keys[motion.keys_start as usize..(motion.keys_start + motion.keys_len) as usize];
            of(format_args!("{} {:?} {keys:?}", motion.record_id, motion.physics_from))
        }));
        let light = if take.file_roots.is_empty() { 0 } else { self.light_hash() };
        self.takes_hash = Some(of(format_args!(
            "{so_far:x} {} {} {instances:x} {} {light:x} {refs:x} {actions:x} {motion:x} {:?} {:?} {:?}",
            take.frame, take.time, take.file_roots.len(), take.camera, take.frames, take.terrain
        )));
    }
}

impl Recorder {
    /// A hash of the light the recorder has handed on: the Lighting it states, the values of Lighting and the Terrain's Clouds (the
    /// clock's time among them) and every sky, atmosphere and post effect, as the last sample left them. Worked out when asked for:
    /// a frame costs nothing. None before the first sample.
    pub fn light_hash(&self) -> Option<u64> {
        let inner = self.inner.borrow();
        inner.sampled_once.then(|| inner.light_hash())
    }

    /// Keeps a running hash of everything [`Recorder::take_typed`] hands over ([`Recorder::takes_hash`]; call before the first take):
    /// each take is gone through, so for a run that is checked, not one that is timed or played
    pub fn hash_takes(&self) {
        self.inner.borrow_mut().takes_hash = Some(0);
    }

    /// The running hash of the takes so far; None unless asked for ([`Recorder::hash_takes`]), or for a recorder without typed takes
    pub fn takes_hash(&self) -> Option<u64> {
        let inner = self.inner.borrow();
        inner.takes_hash.filter(|_| inner.fast_paths && inner.stream.is_some())
    }
}
