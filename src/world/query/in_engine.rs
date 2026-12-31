//! What the crate `engine` has of `world::query`, which itself is in `physics`

use super::*;
use crate::luau::prelude::*;

/// Which parts a query sees (RaycastParams / OverlapParams): a part passes both of the params'
/// filters, FilterType with FilterDescendantsInstances and ExcludeInstances with IncludeInstances.
/// A part must pass both, as on a playing client (measured, Studio 0.747, client and server: every combination of FilterType,
/// FilterDescendantsInstances and the two lists through GetPartBoundsInBox and Raycast, tools/parity/probes/query_filter_combine.luau).
#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// FilterType Include (or the legacy Whitelist): FilterDescendantsInstances lists what is seen
    pub include: bool,
    /// FilterDescendantsInstances, sorted, without repeats
    pub instances: Vec<InstanceId>,
    /// Each of `instances`' first place among the list's instances, the order a client checks them in
    #[doc(hidden)]
    pub positions: Vec<u32>,
    /// How many instances FilterDescendantsInstances holds, repeats counted
    #[doc(hidden)]
    pub scanned: usize,
    /// The list read with each instance's place (storage kept between queries)
    #[doc(hidden)]
    pub pairs: Vec<(InstanceId, u32)>,
    /// ExcludeInstances
    pub exclude_instances: Listed,
    /// IncludeInstances
    pub include_instances: Listed,
    pub respect_can_collide: bool,
    /// Terrain's Water is not seen
    pub ignore_water: bool,
    pub max_parts: usize,
    /// Parts with CanQuery and CanCollide both off are seen too: the PlayerMouse's view of the Workspace (world/mouse.rs), and a query
    /// whose params set BruteForceAllSlow
    pub unqueryable: bool,
    /// The groups the params' CollisionGroup collides with, as bits by id, and the parts' CollisionGroupId (physics.rs
    /// query_mask); None: every group
    pub group_mask: Option<(u32, NameId)>,
    /// RaycastParams.Margin, which "expands the cast shape uniformly in every direction" (Roblox's reference): studs on every side
    pub margin: f32,
    /// RaycastParams.SizeGradient: "the shape starts at its original size and is scaled by 1 + SizeGradient by the end of the cast,
    /// interpolating in between"
    pub gradient: f32,
}

/// An instance list that may be nil (`{Instance}?`): `given` false for nil; the instances sorted,
/// without repeats.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub given: bool,
    pub ids: Vec<InstanceId>,
}

impl Listed {
    /// `value` read into this list (its storage kept): a table's array part, or a lone instance,
    /// as the legacy list reads; anything else is nil. How many entries it read.
    #[doc(hidden)]
    pub fn read(&mut self, value: &LuaValue) -> usize {
        self.given = matches!(value, LuaValue::Table(_)) || instance_id(value).is_some();
        read_instances(value, &mut self.ids)
    }
}

impl Filter {
    /// Whether the part `id` passes. FilterDescendantsInstances must list the part or an ancestor
    /// exactly when FilterType is Include. Of the part and then each ancestor in turn, the first that
    /// ExcludeInstances or IncludeInstances lists decides, ExcludeInstances first when both list it;
    /// with none listed the part passes unless IncludeInstances is given (nil lets everything through,
    /// `{}` nothing). That is the announcement's own sample (devforum.roblox.com/t/4563575), except
    /// its last line, `return include ~= nil`, which inverts what its text says of nil and `{}`.
    fn admits(&self, state: &State, id: InstanceId) -> bool {
        self.check(state, id, false).0
    }

    /// [`Filter::admits`]'s answer, and with `costed` what a client spends on deciding it (else 0): for FilterDescendantsInstances,
    /// a walk up from the part for each instance of the list in its order until one is the part or an ancestor of it, every walk
    /// before it to the top of the tree, each step at cost.rs filter_step for the part's depth; for ExcludeInstances and
    /// IncludeInstances, one walk up until either list names an instance, each instance looked at a cost.rs listed_step for each
    /// list that holds any.
    #[doc(hidden)]
    pub fn check(&self, state: &State, id: InstanceId, costed: bool) -> (bool, f64) {
        let (exclude, include) = (&self.exclude_instances.ids, &self.include_instances.ids);
        let lists = !exclude.is_empty() || !include.is_empty();
        let scanning = !self.instances.is_empty();
        // (the first instance of FilterDescendantsInstances, in the list's order, that is the part or an ancestor: its place and
        // how far up it is)
        let mut first: Option<(u32, u32)> = None;
        let (mut decided, mut looked) = (None, 0u32);
        let (mut current, mut up) = (Some(id), 0u32);
        while let Some(node) = current {
            if scanning
                && let Ok(at) = self.instances.binary_search(&node)
                && first.is_none_or(|(place, _)| self.positions[at] < place)
            {
                first = Some((self.positions[at], up));
            }
            if lists && decided.is_none() {
                looked += 1;
                if exclude.binary_search(&node).is_ok() {
                    decided = Some(false);
                } else if include.binary_search(&node).is_ok() {
                    decided = Some(true);
                }
            }
            // (nothing further up can change either answer, nor, once the list's first instance is found, what it costs; else
            // the walk goes on to the top, as a client's check of each instance before the first it finds does)
            let scanned = !scanning || if costed { first.is_some_and(|(place, _)| place == 0) } else { first.is_some() };
            if scanned && (decided.is_some() || !lists) {
                break;
            }
            current = state.dom.at(node).parent;
            up += u32::from(current.is_some());
        }
        let admitted = first.is_some() == self.include && decided.unwrap_or(!self.include_instances.given);
        if !costed {
            return (admitted, 0.0);
        }
        let mut seconds = 0.0;
        if scanning {
            // (past the top, `up` is how many ancestors the part has: what a walk that finds nothing takes)
            let steps = match first {
                Some((place, at)) => f64::from(place) * f64::from(up) + f64::from(at),
                None => self.scanned as f64 * f64::from(up),
            };
            seconds += steps * crate::cost::filter_step(up);
        }
        if lists {
            let step: f64 = [exclude, include].iter().filter(|ids| !ids.is_empty()).map(|ids| crate::cost::listed_step(ids.len())).sum();
            seconds += f64::from(looked) * step;
        }
        (admitted, seconds)
    }

    /// Whether a query with this filter sees the indexed part `part` (world/broadphase.rs): CanQuery and CanCollide off left out (unless the
    /// view takes such parts), CanCollide off left out with RespectCanCollide, and what [`Filter::admits`] says.
    #[doc(hidden)]
    pub fn sees(&self, state: &State, part: InstanceId, entry: &Entry) -> bool {
        self.flags_pass(entry) && self.groups_pass(state, part) && self.admits(state, part)
    }

    /// Whether the indexed part's flags let a query with this filter see it, before its lists are asked: CanQuery or CanCollide (unless the view
    /// takes parts with it off) and CanCollide with RespectCanCollide.
    #[doc(hidden)]
    pub fn flags_pass(&self, entry: &Entry) -> bool {
        (self.unqueryable || entry.can_query) && (!self.respect_can_collide || entry.can_collide)
    }

    /// Whether the part's collision group (its CollisionGroupId, read when the params' group does not collide with every group)
    /// collides with the params' (a part in a group that is not registered collides with all)
    #[doc(hidden)]
    #[inline]
    pub fn groups_pass(&self, state: &State, part: InstanceId) -> bool {
        let Some((mask, name)) = self.group_mask else { return true };
        match state.dom.raw_get(part, name) {
            Some(Value::Number(id)) if (0.0..32.0).contains(id) => mask & (1u32 << (*id as u32)) != 0,
            _ => true,
        }
    }

    /// FilterDescendantsInstances (or a legacy list) into `instances` and `positions`; how many entries it read.
    #[doc(hidden)]
    pub fn read_scanned(&mut self, value: &LuaValue) -> usize {
        let pairs = &mut self.pairs;
        pairs.clear();
        let mut read = 0;
        match value {
            // (from 1 to its length, nil holes skipped: a legacy list as a client reads it, measured; a params list holds no holes)
            LuaValue::Table(table) => {
                for index in 1..=table.raw_len().unwrap_or(0) {
                    let value = table.raw_lookup(index).unwrap_or(LuaValue::Nil);
                    if value.is_nil() {
                        continue;
                    }
                    read += 1;
                    if let Some(id) = instance_id(&value) {
                        pairs.push((id, pairs.len() as u32));
                    }
                }
            }
            other => {
                pairs.extend(instance_id(other).map(|id| (id, 0)));
                read = pairs.len();
            }
        }
        self.file_pairs();
        read
    }

    /// Leaves `parts`, and what is in them, out.
    #[doc(hidden)]
    pub fn leave_out(&mut self, parts: &[InstanceId]) {
        self.include = false;
        self.pairs.clear();
        self.pairs.extend(parts.iter().enumerate().map(|(at, &part)| (part, at as u32)));
        self.file_pairs();
    }

    /// Sees what a part of the collision group `group` in `world` collides with, CanQuery on or off.
    #[doc(hidden)]
    pub fn collide_as(&mut self, engine: &Engine, world: InstanceId, group: &[u8]) {
        self.respect_can_collide = true;
        self.unqueryable = true;
        self.group_mask = super::super::super::services::physics::query_mask(engine, world, group).0;
    }

    /// `pairs` into `instances` and `positions`: each instance once, at its first place.
    fn file_pairs(&mut self) {
        self.scanned = self.pairs.len();
        self.pairs.sort_unstable();
        self.pairs.dedup_by_key(|(id, _)| *id);
        self.instances.clear();
        self.instances.extend(self.pairs.iter().map(|(id, _)| *id));
        self.positions.clear();
        self.positions.extend(self.pairs.iter().map(|(_, place)| *place));
    }

    /// A legacy FindPartOnRay filter: `list` (an ignore list, or with `include` a whitelist) alone.
    #[doc(hidden)]
    pub fn read_list(&mut self, engine: &Engine, world: InstanceId, list: &LuaValue, include: bool) {
        // (the Default group's: measured, FindPartOnRay misses a part in a group Default does not collide with)
        self.group_mask = super::super::super::services::physics::query_mask(engine, world, b"Default").0;
        self.include = include;
        self.read_scanned(list);
        self.exclude_instances.read(&LuaValue::Nil);
        self.include_instances.read(&LuaValue::Nil);
        self.respect_can_collide = false;
        self.max_parts = 0;
        self.unqueryable = false;
        self.margin = 0.0;
        self.gradient = 0.0;
    }
}

/// The instances of an instance list (a table's array part, or a lone instance) into `ids`, sorted,
/// without repeats (the filters search them); how many entries it read.
fn read_instances(value: &LuaValue, ids: &mut Vec<InstanceId>) -> usize {
    ids.clear();
    let mut read = 0;
    match value {
        LuaValue::Table(table) => ids.extend(table.sequence::<LuaValue>().filter_map(|v| v.ok()).inspect(|_| read += 1).filter_map(|v| instance_id(&v))),
        other => {
            ids.extend(instance_id(other));
            read = ids.len();
        }
    }
    ids.sort_unstable();
    ids.dedup();
    read
}
