//! What the crate `engine` has of `project::plan::codec`, which itself is in `project`

use super::*;
use std::sync::Arc;

impl ModelPlan {
    /// The plan as bytes ([`ModelPlan::decode`] reads them back), with `key` (what makes them valid:
    /// the build and the model file) at their start; None when it holds a value the format leaves out.
    pub fn encode(&self, key: &[u8]) -> Option<Vec<u8>> {
        if cfg!(target_endian = "big") {
            return None;
        }
        let unmodeled = &*self.unmodeled;
        let mut out = Writer::default();
        out.0.extend_from_slice(MAGIC);
        out.bytes(key);
        out.align();
        out.plain(&self.nodes);
        out.plain(&self.props);
        out.plain(&self.values);
        out.plain(&self.floats);
        out.plain(&self.text);
        out.plain(&self.attributes);
        out.plain(&self.tags);
        out.plain(&self.extras);
        out.plain(&unmodeled.entries);
        out.plain(&unmodeled.text);
        out.plain(&unmodeled.floats);
        out.plain(&self.tagged);
        for values in [&self.others, &unmodeled.values] {
            out.len(values.len());
            for value in values.iter() {
                if !write_flat(&mut out, value) {
                    return None;
                }
            }
        }
        out.len(self.warnings.len());
        for warning in &self.warnings {
            out.bytes(warning.as_bytes());
        }
        out.u8(self.cross_root as u8);
        out.u8(self.cross_member as u8);
        Some(out.0)
    }

    /// A plan from [`ModelPlan::encode`]'s bytes when they start with `key`; None for others or
    /// for bytes that do not hold a whole, consistent plan.
    pub fn decode(bytes: &[u8], key: &[u8]) -> Option<ModelPlan> {
        ModelPlan::decode_from(bytes, None, key)
    }

    /// [`ModelPlan::decode`] of a mapped plan file: its plain arrays are read in place.
    #[doc(hidden)]
    pub fn decode_mapped(file: Arc<Mapping>, key: &[u8]) -> Option<ModelPlan> {
        ModelPlan::decode_from(file.bytes(), Some(&file), key)
    }

    /// [`ModelPlan::decode`] of an aligned subslice inside a mapped file: its plain arrays are read
    /// in place when `offset` is 4-byte aligned in `file`.
    pub(crate) fn decode_mapped_slice(file: Arc<Mapping>, offset: usize, len: usize, key: &[u8]) -> Option<ModelPlan> {
        let end = offset.checked_add(len)?;
        let slice = file.bytes().get(offset..end)?;
        ModelPlan::decode_from(slice, Some(&file), key)
    }

    /// The plan as it reads when its file's pages are gone: every node zero
    #[doc(hidden)]
    pub fn zeroed(&self) -> ModelPlan {
        let bytes = vec![0; self.nodes.bytes().len()];
        ModelPlan { nodes: Array::read(&bytes, None, 0, self.nodes.len()), ..ModelPlan::clone_compacted(self) }
    }

    fn decode_from(bytes: &[u8], file: Option<&Arc<Mapping>>, key: &[u8]) -> Option<ModelPlan> {
        if cfg!(target_endian = "big") {
            return None;
        }
        let mut input = Reader { all: bytes, bytes };
        if input.take(MAGIC.len())? != MAGIC || input.bytes()? != key {
            return None;
        }
        input.align()?;
        let nodes = input.plain(file)?;
        let props = input.plain(file)?;
        let values = input.plain(file)?;
        let floats = input.plain(file)?;
        let text = input.plain(file)?;
        let attributes = input.plain(file)?;
        let tags = input.plain(file)?;
        let extras = input.plain(file)?;
        let entries = input.plain(file)?;
        let unmodeled_text = input.plain(file)?;
        let unmodeled_floats = input.plain(file)?;
        let tagged = input.plain(file)?;
        let others = input.list(1, read_flat)?;
        let unmodeled_values = input.list(1, read_flat)?;
        let warnings = input.list(4, |input| Some(String::from_utf8_lossy(input.bytes()?).into_owned()))?.into_vec();
        let cross_root = input.u8()? != 0;
        let cross_member = input.u8()? != 0;
        if !input.bytes.is_empty() {
            return None;
        }
        let unmodeled = Arc::new(UnmodeledTable { entries, values: unmodeled_values, text: unmodeled_text, floats: unmodeled_floats });
        let plan = ModelPlan { nodes, props, values, others, floats, text, attributes, tags, extras, unmodeled, warnings, tagged, cross_root, cross_member };
        plan.consistent().then_some(plan)
    }
}
