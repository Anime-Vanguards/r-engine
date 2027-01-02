//! What the crate `engine` has of `world::joints`, which itself is in `physics`

use super::*;
use glam::Affine3A;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::BinaryHeap;
use std::collections::VecDeque;
use std::rc::Rc;

/// Names and classes, resolved once at install.
#[doc(hidden)]
pub struct Setup {
    #[doc(hidden)]
    pub cframe: NameId,
    #[doc(hidden)]
    pub c0: NameId,
    #[doc(hidden)]
    pub c1: NameId,
    #[doc(hidden)]
    pub part0: NameId,
    #[doc(hidden)]
    pub part1: NameId,
    #[doc(hidden)]
    pub enabled: NameId,
    #[doc(hidden)]
    pub transform: NameId,
    #[doc(hidden)]
    pub anchored: NameId,
    #[doc(hidden)]
    pub massless: NameId,
    #[doc(hidden)]
    pub root_priority: NameId,
    #[doc(hidden)]
    pub size: NameId,
    #[doc(hidden)]
    pub material: Option<NameId>,
    #[doc(hidden)]
    pub cframe0: NameId,
    #[doc(hidden)]
    pub weld_state: NameId,
    #[doc(hidden)]
    pub base_part: ClassId,
    #[doc(hidden)]
    pub motor6d: Option<ClassId>,
    /// The legacy Motor (and Motor6D under it) and its angles ([`legacy_angle`], [`step_motors`])
    #[doc(hidden)]
    pub motor: Option<ClassId>,
    #[doc(hidden)]
    pub current_angle: Option<NameId>,
    #[doc(hidden)]
    pub desired_angle: Option<NameId>,
    #[doc(hidden)]
    pub max_velocity: Option<NameId>,
    #[doc(hidden)]
    pub world_root: ClassId,
    #[doc(hidden)]
    pub workspace: Option<ClassId>,
    #[doc(hidden)]
    pub joints_service: Option<ClassId>,
    #[doc(hidden)]
    pub seats: Vec<ClassId>,
    /// An AnimationConstraint's attachments and the switch that makes it a joint ([`Kind::Attached`]); a RigidConstraint, always one
    #[doc(hidden)]
    pub attachment0: Option<NameId>,
    #[doc(hidden)]
    pub attachment1: Option<NameId>,
    #[doc(hidden)]
    pub is_kinematic: Option<NameId>,
    #[doc(hidden)]
    pub rigid_constraint: Option<ClassId>,
    #[doc(hidden)]
    pub list_modes: Option<listed::Modes>,
    /// Whether each class is a BasePart, by class id (an attachment's parent is an attached joint's part: [`attached_parts`])
    #[doc(hidden)]
    pub parts: Vec<bool>,
    /// What each class is to an attached joint's attachment hanging from its part ([`hung`]), by class id: an Attachment, and a Bone
    #[doc(hidden)]
    pub hangs: Vec<Hang>,
    /// Kind by class id
    #[doc(hidden)]
    pub kinds: Vec<Kind>,
    /// The order a client takes each class's links in into an assembly's tree, by class id ([`turn`])
    #[doc(hidden)]
    pub ranks: Vec<u8>,
}

impl Setup {
    #[doc(hidden)]
    pub fn kind(&self, class: ClassId) -> Kind {
        self.kinds.get(class as usize).copied().unwrap_or(Kind::Other)
    }

    #[doc(hidden)]
    pub fn is_part_class(&self, class: ClassId) -> bool {
        self.parts.get(class as usize).copied().unwrap_or(false)
    }

    #[doc(hidden)]
    pub fn hang(&self, class: ClassId) -> Hang {
        self.hangs.get(class as usize).copied().unwrap_or(Hang::None)
    }

    /// Where a joint of `class` comes in [`turn`]'s order: a Weld, ManualWeld, Snap, Glue or ManualGlue 0, a RigidConstraint 1, a
    /// WeldConstraint 2, a Motor 3, a Motor6D 4, an AnimationConstraint 5.
    #[doc(hidden)]
    pub fn union_rank(&self, class: ClassId) -> u8 {
        self.ranks.get(class as usize).copied().unwrap_or(0)
    }
}

/// The assembly state of one engine (in [`State`]).
#[derive(Default)]
pub struct Joints {
    #[doc(hidden)]
    pub setup: Option<Rc<Setup>>,
    /// Joints the index keeps (rigid ones and WeldConstraints) made in this engine: none, and every entry
    /// point returns at once
    #[doc(hidden)]
    pub created: u32,
    /// The attached joints among them ([`Kind::Attached`]): none, and no joint is asked whether it is one (the walks of an engine
    /// without AnimationConstraints cost what they did)
    attached_made: u32,
    /// Whether the joints made before the index existed have been indexed
    #[doc(hidden)]
    pub scanned: bool,
    /// Those joints by the parts they named when last indexed (candidates: a joint's current Part0
    /// and Part1 are checked when it is used), each part's in the order they were indexed under it
    #[doc(hidden)]
    pub by_part: FxHashMap<InstanceId, PartJoints>,
    /// Sequence of observed releases of welded parts while physics is enabled.
    release_sequence: u64,
    /// Each indexed joint's parts and its place in each one's list
    #[doc(hidden)]
    pub indexed: FxHashMap<InstanceId, Indexed>,
    /// How many times the dom's log of homes was taken ([`take_homes`])
    takes: u64,
    /// The last number given to a joint's naming of a part ([`Indexed::named`])
    naming: u64,
    /// Each part's active joints of the kinds UnjoinFromOutsiders takes out ([`Kind::unjoined`]), in the order a client keeps
    /// them: a joint goes to the end of each of its parts' lists when it becomes active or its parts change while it is, and
    /// leaves by the list's last joint taking its place ([`refresh_attached`]; Studio 0.748, through UnjoinFromOutsiders' order)
    #[doc(hidden)]
    pub attached: FxHashMap<InstanceId, Vec<InstanceId>>,
    /// The parts whose lists each of those joints is in, with its place in each (so a joint leaves a list without a search)
    #[doc(hidden)]
    pub attached_parts: FxHashMap<InstanceId, [(InstanceId, u32); 2]>,
    /// Each part's active joints of every kind the index keeps ([`listed_now`]: the rigid JointInstances, WeldConstraints,
    /// AnimationConstraints and RigidConstraints, and in a playing session the constraints and Rotate joints too), kept as
    /// [`Joints::attached`] is, in the one list a client keeps them in: BasePart:GetJoints and GetConnectedParts read it
    /// (world/parts.rs; Studio 0.747, a playing client and its server, tools/parity/probes/part_joints.luau, part_joint_lists.luau)
    #[doc(hidden)]
    pub listed: FxHashMap<InstanceId, Vec<InstanceId>>,
    #[doc(hidden)]
    pub listed_parts: FxHashMap<InstanceId, [(InstanceId, u32); 2]>,
    /// How many one-ended constraints head each part's list: they fill `[0, count)` and none sits past it (listed.rs add_listed,
    /// detach_listed; check_index)
    #[doc(hidden)]
    pub single_count: FxHashMap<InstanceId, usize>,
    /// When each listed joint was listed, and what it was then ([`listed::Listing`]: a newer joint is the later listed)
    #[doc(hidden)]
    pub listed_stamps: FxHashMap<InstanceId, listed::Listing>,
    /// A count of the listings, and one of them and of the joints that left the lists: the order of both
    #[doc(hidden)]
    pub listings: u64,
    pub(crate) list_changes: u64,
    /// A count of the writes of a part's Anchored and of its rank as a root ([`part_input`]), and of the parts of `left_ends` that were
    /// freed
    pub(crate) rank_changes: u64,
    /// A count of what can change a mechanism of assemblies (mechanism.rs): a constraint that holds two together listed or no longer
    /// listed, the links and the ranks of the parts of an assembly that has one. Not what leaves every mechanism but its own as it was:
    /// a constraint to an assembly that has no other ([`hold`]), a weld to a part without one ([`Component::held`])
    #[doc(hidden)]
    pub mechanism_changes: u64,
    /// The same, and each change that left one mechanism alone out of date ([`Joints::outdate_at`]) or one of its assemblies ([`Joints::leaf`])
    #[doc(hidden)]
    pub outdated: u64,
    /// How many assemblies were kept in mechanisms since all of these were last out of date, less the steps that [`Joints::outdate_at`] took since
    spare: usize,
    /// The best ranked part of each mechanism kept since then: all of its kept assemblies name it by its place here ([`Component::held`]),
    /// so that a better one which joins changes it for each of them at once
    #[doc(hidden)]
    pub bests: Vec<Mechanism>,
    /// The place of each there, for the next mechanism that ends at the same anchored part
    #[doc(hidden)]
    pub best_places: FxHashMap<InstanceId, u32>,
    /// [`Component::held`] of the loose parts that no joint links to another
    #[doc(hidden)]
    pub lone: FxHashMap<InstanceId, (u32, InstanceId)>,
    /// Parts whose assembly changed where the rest of its mechanism stays as it was: what is kept of it is put right from the one constraint
    /// that holds it, before anything reads a mechanism (mechanism.rs settle_leaves). With whether it was in none before
    #[doc(hidden)]
    pub leaves: Vec<(InstanceId, bool)>,
    /// One of them was split from the best ranked part of its mechanism
    #[doc(hidden)]
    pub best_lost: bool,
    /// A joint that is listed at its parts and about to join them: until it does, no walk goes over it ([`edges`]), so what is read, settled
    /// and kept in between is as before it, and the join adds it once
    #[doc(hidden)]
    pub unmade: Option<InstanceId>,
    /// By part, the exclusive or of [`way_mark`] of each constraint in `holding`
    #[doc(hidden)]
    pub way_marks: FxHashMap<InstanceId, u128>,
    /// The latest joints that left each part's list while it kept others: the order an assembly's tree lists a part's children in
    /// depends on them (world/parts.rs assembly_tree)
    #[doc(hidden)]
    pub left: FxHashMap<InstanceId, std::collections::VecDeque<listed::Link>>,
    /// The parts that such joints name or named, until they are freed: from then on they rank last in the trees `left` tells of
    /// ([`forget`](super::forget))
    pub(crate) left_ends: FxHashSet<InstanceId>,
    /// The listed constraints that hold the assemblies of their two parts together (mechanism.rs), an AnimationConstraint that is not
    /// kinematic among them; not an AlignPosition or another that holds nothing
    #[doc(hidden)]
    pub pair_constraints: FxHashSet<InstanceId>,
    /// The same, by each of their parts
    #[doc(hidden)]
    pub holding: FxHashMap<InstanceId, FxHashSet<InstanceId>>,
    /// Where a mechanism changed since [`unread::put_back`] last looked, and how far from there an assembly may be held at another part
    /// now: noted while that can move a part ([`Joints::rehold`])
    #[doc(hidden)]
    pub reheld: Vec<(InstanceId, Reach)>,
    /// The Motors whose CurrentAngle last placed a part: such a joint turns the part on either side of it the same way, so an assembly
    /// placed from one part isn't where another would put it
    #[doc(hidden)]
    pub angled: RefCell<FxHashSet<InstanceId>>,
    /// Reused for the nodes between an assembly's root and the one its parts are placed from
    #[doc(hidden)]
    pub path: RefCell<Vec<usize>>,
    /// Indexed joints whose links must be worked out again before the next walk ([`relink`]): their homes or their parts' changed,
    /// or a part they name was freed
    #[doc(hidden)]
    pub relinks: Vec<InstanceId>,
    /// The same joints, whose place in the lists of active joints must be worked out again ([`list_logged`]): a Parent write's walk
    /// puts its own in order first ([`reparented`]), and these catch the moves the engine makes in the dom without one
    unlisted: Vec<InstanceId>,
    /// How many Parent writes' walks changed the lists ([`relist_moved`]); the last marks the joints it took up ([`Indexed::listed`])
    #[doc(hidden)]
    pub walks: u64,
    /// While positive, a link change that ends a single link charges no flat link-change price ([`charge_link`]: LINK_CHANGED,
    /// LINK_SPLIT_FIRST, LINK_SPLIT_AGAIN, LINK_REJOINED), its frame's and assemblies' prices as ever:
    /// Workspace:UnjoinFromOutsiders' removals, whose flat prices its own price covers, as a client's measured cost of the call
    /// does (cost.rs UNJOIN_REMOVED; [`Unpriced`] holds it up). A removal that ends several links at once (a joint carrying others)
    /// pays every link price.
    #[doc(hidden)]
    pub unpriced: u32,
    /// The components found, by each of their parts ([`component`]), kept until something they depend on changes ([`stored`],
    /// [`drop_component`])
    #[doc(hidden)]
    pub components: FxHashMap<InstanceId, Rc<Component>>,
    /// Reused while reducing one assembly's member masses through its joint tree.
    compound: RefCell<super::super::gravity::CompoundMass>,
    /// What a property written to a part means to its kept component ([`stored`]), by name id: [`Watch`]
    #[doc(hidden)]
    pub watch: Vec<u8>,
    /// The assemblies an Anchored write took out of its part's kept component, with the part and whether the component was
    /// settled ([`stored`], [`reanchored`])
    #[doc(hidden)]
    pub before_anchor: Option<(InstanceId, Option<Rc<Assemblies>>, bool)>,
    /// The part whose rank as a root was written last, and the root its assembly had ([`stored`], [`ranked_again`])
    #[doc(hidden)]
    pub before_rank: Option<(InstanceId, InstanceId)>,
    /// How many anchored parts the kept component of the part whose rank as a root was written last held, if one was kept
    /// ([`stored`]; world/broadphase.rs rank_written)
    pub(crate) rank_anchored: Option<usize>,
    /// While positive, the parts' CFrame writes are the assembly code's own placing ([`settle`]), which leaves a component settled
    #[doc(hidden)]
    pub placing: u32,
    /// Part currently being placed by [`settle_with_skip`] when its component has no cached centres of mass: [`stored`] skips the
    /// `components` lookup and `memo` borrow for this part's CFrame write and bumps `memo.placed` once at the end of the settle
    #[doc(hidden)]
    pub placing_skip_part: Option<InstanceId>,
    /// Bumped whenever any joint's C0, C1, Attachment0 or Attachment1 is stored ([`stored`], `watch::C01`): validates cached
    /// `(c0, inverse(c1))` on [`Edge`] without re-reading or inverting C1 every frame
    c01_version: u64,
    /// The part whose CFrame write last unsettled its component, which was settled until then ([`stored`]; [`part_moved`] settles
    /// the moved assembly again)
    #[doc(hidden)]
    pub unsettled: Option<InstanceId>,
    /// The frame of the last priced link change ([`charge_link`]), and the parts of the assemblies whose first link change of that
    /// frame was charged, each with whether its assembly held an anchored part: each assembly's parts are marked together
    #[doc(hidden)]
    pub link_frame: Option<u64>,
    #[doc(hidden)]
    pub marked: FxHashMap<InstanceId, bool>,
    /// The joints that link each pair of parts now (the pair in id order), by the order they first named the pair ([`pair_order`]),
    /// kept as their marks change ([`Joints::sync_pair`]): a single link change finds the other joints of its pair here
    /// ([`parallel_links`]) at the same cost however many joints its parts hold
    #[doc(hidden)]
    pub pairs: FxHashMap<[InstanceId; 2], PairLinks>,
    /// That frame's priced link changes that ended links and that started links, and whether one that started a link after one
    /// that ended one was charged ([`charge_link`])
    #[doc(hidden)]
    pub splits: u32,
    #[doc(hidden)]
    pub joins: u32,
    #[doc(hidden)]
    pub rejoined: bool,
    /// The parts of that frame's link changes whose assemblies no read has paid for working their bodies out again since
    /// ([`pay_body`])
    #[doc(hidden)]
    pub owed: FxHashSet<InstanceId>,
    /// While positive, the parts' CFrame writes are BulkMoveTo's, which pay nothing for the joints between assemblies ([`bulk_moves`])
    #[doc(hidden)]
    pub bulk: u32,
    /// The attached joints ([`Kind::Attached`]) indexed with each attachment they name (in a playing session the constraints too:
    /// Attachment:GetConstraints reads it, [`naming_attachment`]), and the attachments each names: an
    /// attachment's move to another part re-points them, its CFrame write places them with the simulation step ([`attachment_changed`])
    #[doc(hidden)]
    pub by_attachment: FxHashMap<InstanceId, Vec<InstanceId>>,
    #[doc(hidden)]
    pub attachments_of: FxHashMap<InstanceId, [Option<InstanceId>; 2]>,
    /// The Bones and Attachments that each attached joint's attachments hang from below their parts ([`hung`]), and the joints each
    /// carries so: a Bone's Transform write, or a CFrame write to one of them, places those joints' parts with the simulation step,
    /// and moving one re-points them ([`carrier_changed`], [`track_carriers`])
    #[doc(hidden)]
    pub by_carrier: FxHashMap<InstanceId, Vec<InstanceId>>,
    #[doc(hidden)]
    pub carriers_of: FxHashMap<InstanceId, Vec<InstanceId>>,
    /// Motor6Ds and attached joints whose Transform (or attachments' CFrame, or IsKinematic) changed since the last simulation step
    #[doc(hidden)]
    pub pending: Vec<InstanceId>,
    /// For each of `pending`, the Transform its joint had before the first write since then, by which its parts are placed until the
    /// step applies the written one ([`write_transform`], [`applied_transform`])
    #[doc(hidden)]
    pub applied: Vec<Option<Affine3A>>,
    /// Per-slot epoch stamp deduplicating [`Joints::pending`] in O(1) instead of `pending.contains`, with the joint's place there
    pub pending_mark: Vec<[u32; 2]>,
    pending_epoch: u32,
    /// Joints the simulation step passed over with a written Transform, being outside every world or disabled, with the one that places
    /// their parts until the first step they take part in again applies it ([`step_transforms`], [`stepped_again`])
    #[doc(hidden)]
    pub waiting: FxHashMap<InstanceId, Affine3A>,
    /// Motor6Ds a simulation step applied a written Transform to, by slot (`((generation as u64) << 1) | 1`): their CurrentAngle no longer turns them ([`legacy_angle`])
    #[doc(hidden)]
    pub transformed: Vec<u64>,
    /// Motors whose CurrentAngle may still turn toward their DesiredAngle ([`step_motors`])
    #[doc(hidden)]
    pub turning: FxHashSet<InstanceId>,
    /// Reusable per-slot visited marks and seed list for [`settle_from_roots`] and [`step_transforms`]
    #[doc(hidden)]
    pub visited_mark: Vec<(u32, u32)>,
    #[doc(hidden)]
    pub visited_epoch: u32,
    #[doc(hidden)]
    pub step_seeds: Vec<InstanceId>,
    /// While positive, CFrame and joint writes are the assembly code's own (already consistent)
    #[doc(hidden)]
    pub quiet: u32,
    /// While positive, a C0, C1 or CurrentAngle that was written places the parts
    #[doc(hidden)]
    pub posing: u32,
    /// Moves of many parts as one step ([`begin_batch`]): nesting depth, how they move their assemblies, the CFrame writes in order,
    /// whether those have moved the roots ([`move_roots`]), and the parts of the joints that changed
    #[doc(hidden)]
    pub batch: u32,
    #[doc(hidden)]
    pub batch_moves: Moves,
    #[doc(hidden)]
    pub batch_writes: Vec<Written>,
    #[doc(hidden)]
    pub batch_rooted: bool,
    /// The roots [`move_roots`] moved for the batch's CFrame writes
    #[doc(hidden)]
    pub batch_moved: FxHashSet<InstanceId>,
    /// The pivots the batch stores, each with how many CFrame writes come before it ([`store_pivot`])
    #[doc(hidden)]
    pub batch_pivots: Vec<(usize, InstanceId, Value)>,
    #[doc(hidden)]
    pub batch_seeds: Vec<InstanceId>,
    /// The WeldConstraints that Model:MoveTo switched off, first to last, each with the world it did so in, until something in that
    /// world switches them on again ([`take_up`])
    #[doc(hidden)]
    pub let_go: Vec<(InstanceId, InstanceId)>,
    /// While positive, a part that is moved says `CFrame` alone, and not its Position and the others that change with it
    #[doc(hidden)]
    pub said_alone: u32,
    /// While some part moves (world/gravity.rs `moving`: a velocity, a spin or its body's motion not zero), the parts whose assemblies a
    /// change may have joined, split or rooted elsewhere since gravity last looked ([`Joints::regroup`]), which then take their roots'
    /// motion (gravity::assemblies_changed, after each write: [`property_changed`], [`reparented`])
    #[doc(hidden)]
    pub motion: bool,
    /// While a script has set some assembly's network owner, or a player has one, and rigid physics is on: the parts of `regrouped` are
    /// noted for that too (joints/in_world.rs `bodies_held`)
    #[doc(hidden)]
    pub owned: bool,
    #[doc(hidden)]
    pub regrouped: Vec<InstanceId>,
    /// Server: the bodies that keep the owner a script set though they are held, for when they are loose again: their mechanism has another
    /// assembly. Maybe ones that no longer do.
    #[doc(hidden)]
    pub keepers: FxHashSet<InstanceId>,
    /// While there are such: the two parts of each joint that left the parts' lists, since `bodies_held` (joints/in_world.rs) asked last
    #[doc(hidden)]
    pub parted: Vec<InstanceId>,
    /// Each part's share of [`Beyond::mark`], if it isn't 0. None until something asks for the first one.
    #[doc(hidden)]
    pub marks: Option<FxHashMap<InstanceId, u64>>,
    /// Where the parts that joints moved stood, while nothing has read them since ([`unread`]); the parts of `regrouped` are noted
    /// for these too
    #[doc(hidden)]
    pub unread: unread::Unread,
    /// Kept by a server with clients: what they have to be told of the parts whose joints went
    #[doc(hidden)]
    pub loose: Option<unread::Loose>,
    /// The links that started or ended since the spatial grid last took them, in the order they did, each with its joint, its two
    /// parts (Part0's first) and whether it started (world/broadphase.rs settle: a client files each rigid assembly as one unit)
    #[doc(hidden)]
    pub grid_links: Vec<(InstanceId, InstanceId, InstanceId, bool)>,
    /// Endpoints whose rigid membership changed since the enabled solver last stepped.
    #[doc(hidden)]
    pub physics_links: Option<Vec<InstanceId>>,
}

impl Joints {
    fn link_event(&mut self, joint: InstanceId, a: InstanceId, b: InstanceId, enabled: bool) {
        self.grid_links.push((joint, a, b, enabled));
        self.unread.assembly_changed(a);
        self.unread.assembly_changed(b);
        if let Some(parts) = &mut self.physics_links { parts.extend([a, b]); }
        if !enabled {
            self.turns(joint, false);
            if let Some(loose) = &mut self.loose {
                loose.ended.push([a, b]);
            }
        }
    }

    /// A joint placed `part`: once that joint goes, a server with clients says where the part stands ([`unread::Loose`]).
    #[inline]
    #[doc(hidden)]
    pub fn joint_placed(&mut self, part: InstanceId) {
        if let Some(loose) = &mut self.loose {
            loose.placed.push(part);
        }
    }

    /// Server: whether joints placed anything in this frame
    #[doc(hidden)]
    pub fn placed_any(&self) -> bool { self.loose.as_ref().is_some_and(|loose| !loose.placed.is_empty()) }

    /// Something other than a joint keeps `part` where it is from now on, its anchoring or a write: if a joint placed it in this frame, a server
    /// with clients says where it stands, as if that joint had gone.
    #[doc(hidden)]
    pub fn stands(&mut self, part: InstanceId) {
        if let Some(loose) = &mut self.loose {
            loose.ended.push([part, part]);
        }
    }

    #[inline]
    pub(crate) fn has_components(&self) -> bool {
        !self.components.is_empty()
    }

    #[inline]
    #[doc(hidden)]
    pub fn has_property_work(&self, name: NameId) -> bool {
        self.created != 0 || !self.regrouped.is_empty() || self.setup.as_deref().is_some_and(|setup| name == setup.anchored)
    }

    #[inline]
    #[doc(hidden)]
    pub fn is_transformed(&self, id: InstanceId) -> bool {
        self.transformed.get(id.index as usize).copied() == Some(((id.generation as u64) << 1) | 1)
    }

    #[inline]
    #[doc(hidden)]
    pub fn mark_transformed(&mut self, id: InstanceId) {
        let slot = id.index as usize;
        if self.transformed.len() <= slot {
            self.transformed.resize(slot + 1, 0);
        }
        self.transformed[slot] = ((id.generation as u64) << 1) | 1;
        self.turns(id, false);
    }

    #[inline]
    #[doc(hidden)]
    pub fn push_pending(&mut self, joint: InstanceId) {
        if self.pending_epoch == 0 {
            self.pending_epoch = 1;
        }
        let slot = joint.index as usize;
        if self.pending_mark.len() <= slot {
            self.pending_mark.resize(slot + 1, [0; 2]);
        }
        if self.pending_mark[slot][0] != self.pending_epoch {
            self.pending_mark[slot] = [self.pending_epoch, self.pending.len() as u32];
            self.pending.push(joint);
            self.applied.push(None);
        }
    }

    /// The place of a joint among those waiting for the simulation step ([`Joints::pending`])
    #[inline]
    #[doc(hidden)]
    pub fn pending_place(&self, joint: InstanceId) -> Option<usize> {
        if self.pending.is_empty() {
            return None;
        }
        self.pending_mark.get(joint.index as usize).filter(|mark| mark[0] == self.pending_epoch).map(|mark| mark[1] as usize)
    }

    /// `joint`, waiting for the simulation step, places its parts by `transform` until then: from its first write on, or anew
    #[inline]
    #[doc(hidden)]
    pub fn hold(&mut self, joint: InstanceId, transform: Affine3A, anew: bool) {
        if let Some(place) = self.pending_place(joint) {
            let applied = &mut self.applied[place];
            if anew || applied.is_none() {
                *applied = Some(transform);
            }
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn clear_pending_marks(&mut self) {
        self.applied.clear();
        self.pending_epoch = self.pending_epoch.wrapping_add(1);
        if self.pending_epoch == 0 {
            self.pending_epoch = 1;
            self.pending_mark.fill([0; 2]);
        }
    }
}

/// One assembly: its parts as a tree, the root first, each after its parent.
#[doc(hidden)]
pub struct Assembly {
    #[doc(hidden)]
    pub nodes: Vec<Node>,
}

#[doc(hidden)]
pub struct Node {
    #[doc(hidden)]
    pub part: InstanceId,
    /// Parent edge in the assembly tree (none for the root)
    #[doc(hidden)]
    pub parent: Option<Edge>,
}

impl Node {
    #[doc(hidden)]
    pub fn parent_frame(&self, state: &State, setup: &Setup) -> Option<(usize, Affine3A)> {
        self.parent.as_ref().map(|edge| (edge.parent, across_edge(state, setup, edge)))
    }
}

/// The parts linked to each other now, as a walk from one of them found them ([`component`]), kept for each of its parts until
/// something it depends on changes: a link among them (a joint's parts, home, a part's world or class, one freed: [`relink`]).
/// So reading an assembly, or moving it, walks no joint while nothing changed, as a playing client keeps its assemblies (a read
/// costs it the same at any joint count). A joint enabled, disabled or freed, which links or unlinks two parts, splits or joins the
/// kept components instead ([`link_changed`], [`Joints::unlink`], [`Joints::join`]), and a write of a part's Anchored, Massless,
/// RootPriority, Size or Name changes its assemblies alone ([`stored`]).
#[doc(hidden)]
pub struct Component {
    /// Each part (the keys: its parts, in no order that matters; a walk's order is worked out from the lists: [`order_from`]) and
    /// its joints that link it to another part, with that part, in the order its list holds them ([`edges`]' answer)
    #[doc(hidden)]
    pub links: RefCell<FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>>>,
    /// Its anchored parts
    #[doc(hidden)]
    pub anchored: RefCell<FxHashSet<InstanceId>>,
    /// Its root when none of its parts is anchored, once known: the best ranked part (its tree's root: [`assemblies_of`]; kept as
    /// links join or split it)
    #[doc(hidden)]
    pub best: Cell<Option<InstanceId>>,
    /// Every part is where its assemblies' joints put it from their roots (or from `about`), to the bit, as the last settle
    /// of all of them left it, and nothing has moved one since: a link change that leaves a part's path from its root as it was has
    /// nothing to place there ([`link_changed`])
    #[doc(hidden)]
    pub settled: Cell<bool>,
    /// The part its joints last placed the others from, where that isn't its root: a constraint to another assembly held it there
    /// (mechanism.rs placing_root)
    #[doc(hidden)]
    pub about: Cell<Option<InstanceId>>,
    /// Its parts that a constraint holds ([`Joints::holding`]), once something asked ([`Joints::held_parts`]): kept as links join or
    /// split it, so asking again walks none of its parts
    #[doc(hidden)]
    pub ways: RefCell<Option<FxHashSet<InstanceId>>>,
    /// The exclusive or of [`Joints::way_marks`] of those: a constraint between two of its parts cancels itself out, so this is 0 when none leads
    /// out of it, and the mark of the one that does when there is only one
    #[doc(hidden)]
    pub way_mark: Cell<u128>,
    /// The best ranked part of the mechanism its one free assembly is in, by its place in [`Joints::bests`], and the part that the
    /// mechanism's tree enters it at (its own root twice where nothing holds it), with the count they were worked out at
    /// ([`Joints::mechanism_changes`]; mechanism.rs mechanism_of)
    #[doc(hidden)]
    pub held: Cell<Option<(u64, u32, InstanceId)>>,
    /// No WeldConstraint among its links waits to take its parts' relative CFrame (a walk that reads a root makes them take it:
    /// [`assemblies_of`]), so a root read from [`Component::single_root`] skips nothing a tree's would do
    #[doc(hidden)]
    pub derived: Cell<bool>,
    /// Its best ranked part, whether or not one is anchored, once a link change's price worked it out ([`Side::best`]): kept while its
    /// parts stay (a join or split forgets it; the price code gives each side it knows of its best again)
    #[doc(hidden)]
    pub ranked: Cell<Option<InstanceId>>,
    /// Its assemblies, once worked out ([`assemblies_of`])
    #[doc(hidden)]
    pub tree: RefCell<Option<Rc<Assemblies>>>,
    /// Each part's assembly, kept from its last tree through the link changes since that left the paths from their roots as they
    /// were ([`KeptRoots`]), while it has no tree
    #[doc(hidden)]
    pub roots: RefCell<Option<KeptRoots>>,
    /// What was worked out from its parts ([`Memo`])
    #[doc(hidden)]
    pub memo: RefCell<Memo>,
    /// Once asked for ([`beyond`]), and kept as links and joints come and go
    #[doc(hidden)]
    pub beyond: RefCell<Option<Beyond>>,
    /// Whether a link, an anchored part or its root changed since `bodies_held` (joints/in_world.rs) went through the owners of its bodies
    #[doc(hidden)]
    pub owners_due: Cell<bool>,
}

/// What the owners of held bodies go by, for some parts: a component's, or a part's alone. For parts put together it is that of both, so a
/// link that joins or splits a component costs the smaller side, and a joint that leads out of it one step.
#[derive(Clone, Debug, Default, PartialEq)]
#[doc(hidden)]
pub struct Beyond {
    /// Of each joint at one of them a random number, taken with exclusive or. One between two of them cancels itself out, so this is 0
    /// when no joint leads to another part (else by chance, once in 2^64).
    #[doc(hidden)]
    pub mark: u64,
    /// Which of them are [`Joints::keepers`]
    #[doc(hidden)]
    pub keepers: FxHashSet<InstanceId>,
}

/// Each part's assembly in a component, read from a tree worked out before the link changes since, which each left the paths of the
/// component's parts from their roots as they were: a side that held no root split off ([`Joints::unlink`]: its parts were all in
/// the assembly of its end of the link, below it), or a side that held no anchored part hung from a part of it ([`attach`]). So
/// AssemblyRootPart and its size, and the path a join hangs its other side from, are read without a tree after such changes, as a
/// client's root read after a link change costs the same at any size (Studio 0.747: 2.1 us with 10,000 parts and two anchored).
#[doc(hidden)]
pub struct KeptRoots {
    tree: Rc<Assemblies>,
    /// The parts that joined since, each with its assembly in `tree`
    #[doc(hidden)]
    pub joined: FxHashMap<InstanceId, u32>,
    /// Each assembly's parts now less its parts in `tree`
    #[doc(hidden)]
    pub sizes: Vec<isize>,
}

impl KeptRoots {
    fn of(tree: Rc<Assemblies>) -> Self {
        let sizes = vec![0; tree.list.len()];
        KeptRoots { tree, joined: FxHashMap::default(), sizes }
    }

    /// The assembly `part` (one of the component's parts) is in
    #[doc(hidden)]
    pub fn assembly(&self, part: InstanceId) -> Option<u32> {
        self.joined.get(&part).copied().or_else(|| self.tree.place.get(&part).map(|&(assembly, _)| assembly))
    }

    /// The root of the assembly `part` is in
    #[doc(hidden)]
    pub fn root(&self, part: InstanceId) -> Option<InstanceId> {
        self.assembly(part).map(|assembly| self.tree.list[assembly as usize].nodes[0].part)
    }

    /// How many parts the assembly `part` is in holds
    #[doc(hidden)]
    pub fn size(&self, part: InstanceId) -> Option<usize> {
        let assembly = self.assembly(part)? as usize;
        Some((self.tree.list[assembly].nodes.len() as isize + self.sizes[assembly]) as usize)
    }

    /// `count` parts left (`count` negative) or joined the assembly of `part`
    #[doc(hidden)]
    pub fn resize(&mut self, part: InstanceId, count: isize) -> Option<()> {
        let assembly = self.assembly(part)? as usize;
        self.sizes[assembly] += count;
        Some(())
    }
}

/// The joints from its root to `part` in `tree`, each with the part it hangs from, the root's first (a part of the tree that joined
/// nothing since: its path is the tree's).
#[doc(hidden)]
pub fn tree_path(tree: &Assemblies, part: InstanceId) -> Option<Vec<(InstanceId, InstanceId)>> {
    let (assembly, _, node) = tree.of(part)?;
    let mut path = Vec::new();
    let mut at = node;
    while let Some(edge) = assembly.nodes[at].parent.as_ref() {
        path.push((edge.joint, assembly.nodes[edge.parent].part));
        at = edge.parent;
    }
    path.reverse();
    Some(path)
}

impl Component {
    #[doc(hidden)]
    pub fn new(links: FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>>, anchored: FxHashSet<InstanceId>) -> Self {
        Component {
            links: RefCell::new(links),
            anchored: RefCell::new(anchored),
            best: Cell::new(None),
            settled: Cell::new(false),
            about: Cell::new(None),
            ways: RefCell::default(),
            way_mark: Cell::new(0),
            held: Cell::new(None),
            derived: Cell::new(false),
            ranked: Cell::new(None),
            tree: RefCell::default(),
            roots: RefCell::default(),
            memo: RefCell::default(),
            beyond: RefCell::default(),
            owners_due: Cell::new(true),
        }
    }

    /// Its parts' assemblies as kept: from its tree, else as [`KeptRoots`] kept them (taken: a link change gives them to the side
    /// whose paths stay)
    #[doc(hidden)]
    pub fn take_roots(&self) -> Option<KeptRoots> {
        match self.tree.borrow_mut().take() {
            Some(tree) => Some(KeptRoots::of(tree)),
            None => self.roots.borrow_mut().take(),
        }
    }

    /// The root of the assembly `part` is in, when known without working a tree out: its tree's, else the kept roots'
    #[doc(hidden)]
    pub fn kept_root(&self, part: InstanceId) -> Option<InstanceId> {
        if let Some(tree) = self.tree.borrow().as_ref() {
            return tree.of(part).map(|(assembly, ..)| assembly.nodes[0].part);
        }
        self.roots.borrow().as_ref().and_then(|roots| roots.root(part))
    }

    /// The joints from its root to `part` ([`tree_path`]), when known without working a tree out
    #[doc(hidden)]
    pub fn kept_path(&self, part: InstanceId) -> Option<Vec<(InstanceId, InstanceId)>> {
        if let Some(tree) = self.tree.borrow().as_ref() {
            return tree_path(tree, part);
        }
        let roots = self.roots.borrow();
        let roots = roots.as_ref()?;
        if roots.joined.contains_key(&part) {
            return None;
        }
        tree_path(&roots.tree, part)
    }

    /// How many parts it holds
    #[doc(hidden)]
    pub fn size(&self) -> usize {
        self.links.borrow().len()
    }

    /// Its parts
    #[doc(hidden)]
    pub fn parts(&self) -> Vec<InstanceId> {
        self.links.borrow().keys().copied().collect()
    }

    /// The root of all its parts when it is one assembly whose root is known without its tree: its one anchored part, or the best
    /// ranked when none is anchored
    #[doc(hidden)]
    pub fn single_root(&self) -> Option<InstanceId> {
        let anchored = self.anchored.borrow();
        match anchored.len() {
            0 => self.best.get(),
            1 => anchored.iter().next().copied(),
            _ => None,
        }
    }

    /// Its joints placed every part from the assemblies' roots, or from `about`
    #[doc(hidden)]
    pub fn settle(&self, about: Option<InstanceId>) {
        self.settled.set(true);
        self.about.set(about);
    }

    /// Its root was moved and its joints placed every part from there, or, with an `about`, that one went along with the root and they
    /// placed the others from it, which leaves the root where it was moved and not quite where they have it
    #[doc(hidden)]
    pub fn carried(&self, about: Option<InstanceId>) {
        self.settled.set(about.is_none());
        self.about.set(about);
    }

    /// Forgets what was worked out from its links: its assemblies and what its reads kept
    #[doc(hidden)]
    pub fn relinked(&self) {
        *self.tree.borrow_mut() = None;
        *self.roots.borrow_mut() = None;
        *self.memo.borrow_mut() = Memo::default();
        self.owners_due.set(true);
    }

    /// Forgets what was worked out from its parts' ranks as a root. (Whether the root is another one isn't known yet: [`Joints::root_stays`]; the
    /// part it was placed from, if a constraint held it, is still where a read of one that is unread goes up to)
    fn reranked(&self) {
        let due = self.owners_due.get();
        self.relinked();
        self.owners_due.set(due);
        self.best.set(None);
        self.ranked.set(None);
        self.held.set(None);
        self.settled.set(false);
    }
}

/// A component's assemblies (several when more than one part is anchored), the same from any of its parts.
#[doc(hidden)]
pub struct Assemblies {
    #[doc(hidden)]
    pub list: Vec<Assembly>,
    /// Each part's assembly and node in it
    #[doc(hidden)]
    pub place: FxHashMap<InstanceId, (u32, u32)>,
    /// Each assembly's joints to another assembly ([`crate::cost::JOINT_ACROSS`])
    #[doc(hidden)]
    pub across: Vec<u32>,
    /// The part the one assembly was placed from when something last read where its parts are, and the nodes below the root down to it
    /// ([`unread::in_engine::read_up`]): worked out once for all the parts that are read
    #[doc(hidden)]
    pub down: RefCell<(Option<InstanceId>, Vec<usize>)>,
}

impl Assemblies {
    /// The assembly `part` is in and its node there
    #[doc(hidden)]
    pub fn of(&self, part: InstanceId) -> Option<(&Assembly, usize, usize)> {
        let &(assembly, node) = self.place.get(&part)?;
        Some((&self.list[assembly as usize], assembly as usize, node as usize))
    }

    /// The root `part` hangs from and whether that root is anchored now (`flipped`: the part whose Anchored reads the other way)
    #[doc(hidden)]
    pub fn root_of(&self, state: &State, setup: &Setup, part: InstanceId, flipped: Option<InstanceId>) -> Option<(InstanceId, bool)> {
        let (assembly, ..) = self.of(part)?;
        let root = assembly.nodes[0].part;
        Some((root, anchored(state, setup, root) != (flipped == Some(root))))
    }
}

/// The mass of `points` (each part's position and mass as its assembly counts it, the root first, as [`members`] orders them) and
/// its centre of mass's offset from the first point: each part's offset from the root times its mass, summed, times the inverse of
/// the mass, as a client works it out (Studio 0.747, tools/parity/probes/assembly_mass.luau: a velocity written and an angular one
/// after it read back 1.99999988 for 2, which a quotient does not round to). About the root, so far from the origin the float's step
/// does not show (3e-5 studs at 400 up) and every part of an assembly reads the same centre; the plain average when the parts weigh
/// nothing. World/gravity.rs body_of works the same out, from the same points.
#[doc(hidden)]
pub fn mass_centre<I: Iterator<Item = (glam::Vec3, f32)> + Clone>(state: &State, points: I) -> (f32, glam::Vec3) {
    let mass: f32 = points.clone().map(|(_, mass)| mass).sum();
    let origin = points.clone().next().map(|(at, _)| at).unwrap_or(glam::Vec3::ZERO);
    let offset = if mass > 0.0 {
        // A Massless follower's saved centre can be NaN. Its zero weight contributes no offset.
        points.map(|(at, part_mass)| {
            if part_mass == 0.0 && state.mesh_collision.is_some() { glam::Vec3::ZERO } else { (at - origin) * part_mass }
        }).sum::<glam::Vec3>() * (1.0 / mass)
    } else if mass.is_nan() && state.mesh_collision.is_some() {
        // Both welded members report the root's centre before an invalid assembly leaves its world.
        glam::Vec3::ZERO
    } else {
        let count = points.clone().count();
        points.map(|(at, _)| at - origin).sum::<glam::Vec3>() / count.max(1) as f32
    };
    (mass, offset)
}

/// How the CFrame writes of a batch ([`begin_batch`]) move their assemblies, and what is said of them (Roblox 0.751, a client and a
/// server alike: tools/parity/probes/weld_writes.luau, weld_writes_shapes.luau, weld_model_moves.luau,
/// weld_model_moves_more.luau).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[doc(hidden)]
pub enum Moves {
    /// PivotTo of a model, or of a part with parts below it: each part it writes moves its assembly's root, which says `CFrame` alone,
    /// and once
    #[default]
    Model,
    /// PivotTo of a part with none below it: as a CFrame write
    Part,
    /// TranslateBy, SetPrimaryPartCFrame: the roots among the parts move; every part that has another CFrame then says what one that is
    /// moved says
    Each,
    /// MoveTo: as [`Moves::Each`], and a part that is where it was says so too
    /// Model:move also rejoins the parts to those outside before the client sees the move.
    To { rejoin: bool },
    /// ScaleTo: the roots among the parts move, and say `CFrame` alone
    Roots,
}

/// A CFrame write of a batch
#[doc(hidden)]
pub struct Written {
    #[doc(hidden)]
    pub part: InstanceId,
    #[doc(hidden)]
    pub before: Affine3A,
    #[doc(hidden)]
    pub target: Affine3A,
}

impl Joints {
    /// Whether a bulk move is placing parts (Model:PivotTo, ScaleTo, BulkMoveTo): the spatial grid files the units it moved once it
    /// ends (world/broadphase.rs settle).
    #[doc(hidden)]
    pub fn bulk_placing(&self) -> bool {
        self.batch > 0 || self.bulk > 0
    }

    /// Whether a write of property `name` may be one of a part's place that [`place_written`] takes: not the assembly code's own.
    #[inline]
    #[doc(hidden)]
    pub fn takes_places(&self, name: NameId) -> bool {
        self.watch.get(name as usize) == Some(&watch::PLACE) && self.quiet == 0 && self.placing == 0 && (self.created != 0 || self.batch > 0)
    }

    /// Whether the assembly code is placing parts where their joints put them ([`settle`]): each side of a loopback pair works
    /// those out for itself (loopback/replicate.rs)
    #[inline]
    #[doc(hidden)]
    pub fn placing(&self) -> bool {
        self.placing > 0
    }

    /// An instance of `class` was made (instance::create).
    #[inline]
    pub fn note_created(&mut self, class: ClassId) {
        if let Some(setup) = &self.setup {
            let kind = setup.kind(class);
            if kind != Kind::Other {
                self.created += 1;
                self.attached_made += u32::from(kind.attachments());
            }
        }
    }

    /// Takes `joint` out of the lists of the parts it was indexed under, from its places in them. The components of the parts it
    /// linked go; `keep_up`: a joint that linked its two parts leaves their kept component instead, which splits when nothing else
    /// links its two sides ([`Joints::unlink`]).
    #[doc(hidden)]
    pub fn unindex(&mut self, joint: InstanceId, old: &Indexed, keep_up: bool) {
        if let [Some(first), Some(second)] = old.parts {
            self.pair_remove([first, second], pair_order(old), joint);
        }
        let linking = |side: usize| {
            let part = old.parts[side]?;
            let place = old.places[side] as usize;
            self.by_part.get(&part).filter(|list| list.slots.get(place) == Some(&Some(joint)) && list.is_linking(place)).map(|_| part)
        };
        let ended = match (linking(0), linking(1)) {
            (Some(a), Some(b)) if a != b => Some([a, b]),
            _ => None,
        };
        if let Some([a, b]) = ended {
            self.link_event(joint, a, b, false);
        }
        let kept_up = keep_up && ended.is_some_and(|parts| self.unlink(joint, parts, old.places).is_some());
        for side in 0..2 {
            let Some(part) = old.parts[side] else { continue };
            if side == 1 && old.parts[0] == Some(part) {
                continue;
            }
            // (a freed part's list went with it)
            let Some(list) = self.by_part.get_mut(&part) else { continue };
            let place = old.places[side] as usize;
            let there = list.slots.get(place) == Some(&Some(joint));
            debug_assert!(there, "a joint is at its place in its part's list");
            if !there {
                continue;
            }
            let linked = list.remove_at(place);
            if list.live == 0 {
                self.by_part.remove(&part);
            } else if list.slots.len() > 2 * list.live {
                list.close_holes(part, &mut self.indexed);
            }
            if linked && !kept_up {
                self.drop_component(part);
            }
        }
    }

    /// Takes `joint` out of its parts' lists of active joints: the last joint of each list takes its place (whose stored place
    /// follows), at the same cost however long the lists are.
    #[doc(hidden)]
    pub fn detach(&mut self, joint: InstanceId) {
        let Some(places) = self.attached_parts.remove(&joint) else { return };
        for (part, place) in places {
            let Some(list) = self.attached.get_mut(&part) else { continue };
            let place = place as usize;
            debug_assert_eq!(list.get(place), Some(&joint), "a joint's stored place in its part's list");
            step();
            list.swap_remove(place);
            if let Some(&moved) = list.get(place)
                && let Some(entry) = self.attached_parts.get_mut(&moved)
            {
                step();
                for slot in entry.iter_mut().filter(|slot| slot.0 == part) {
                    slot.1 = place as u32;
                }
            }
            if list.is_empty() {
                self.attached.remove(&part);
            }
        }
    }

    /// Whether a change notes the parts whose assemblies it may change ([`Joints::regrouped`]): while a part moves, one that a
    /// joint moved is unread, or a script has set an owner
    #[inline]
    #[doc(hidden)]
    pub fn regroups(&self) -> bool {
        self.owned || self.stirs()
    }

    /// Whether it does because of what moves, and not for the owners of bodies alone
    #[inline]
    #[doc(hidden)]
    pub fn stirs(&self) -> bool {
        self.motion || !self.unread.is_empty()
    }

    /// Whether `part`'s assembly has the root `was` still, or is held as before, after a write of `part`'s property `name`, one that changes its
    /// mass or its rank as a root. False too while that isn't known.
    #[doc(hidden)]
    pub fn root_stays(&self, part: InstanceId, name: NameId, was: Option<(InstanceId, InstanceId)>) -> bool {
        match self.watch.get(name as usize) {
            Some(&watch::MASS) => true,
            Some(&watch::ROOTS) => self.components.get(&part).is_some_and(|found| {
                !found.anchored.borrow().is_empty() || found.best.get().is_some_and(|root| was == Some((part, root)))
            }),
            _ => false,
        }
    }

    /// After a write of `part`'s property `name` that may have given its assembly another root: its bodies' owners are gone through again.
    #[doc(hidden)]
    pub fn may_reroot(&self, part: InstanceId, name: NameId) {
        if self.watch.get(name as usize) == Some(&watch::ROOTS) && let Some(found) = self.components.get(&part) { found.owners_due.set(true); }
    }

    /// Notes that `part`'s assembly may have changed ([`Joints::regroups`]).
    #[doc(hidden)]
    pub fn regroup(&mut self, part: InstanceId) {
        if self.regroups() {
            self.regrouped.push(part);
        }
    }

    /// [`Beyond`] of `parts`, if anything asked for one yet
    #[doc(hidden)]
    pub fn beyond_of<'a>(&self, parts: impl Iterator<Item = &'a InstanceId>) -> Option<Beyond> {
        let marks = self.marks.as_ref()?;
        let mut beyond = Beyond::default();
        for part in parts {
            step();
            beyond.mark ^= marks.get(part).copied().unwrap_or(0);
            if self.keepers.contains(part) { beyond.keepers.insert(*part); }
        }
        Some(beyond)
    }

    /// A joint came to the lists of these two parts or left them: the `listed`th change of them took it up.
    #[doc(hidden)]
    pub fn mark(&mut self, parts: [InstanceId; 2], listed: u64) {
        let Some(marks) = self.marks.as_mut().filter(|_| parts[0] != parts[1]) else { return };
        let mark = mark_of(listed);
        for part in parts {
            let share = marks.entry(part).or_default();
            *share ^= mark;
            if *share == 0 { marks.remove(&part); }
            if let Some(beyond) = self.components.get(&part).map(|found| found.beyond.borrow_mut()).as_deref_mut().and_then(Option::as_mut) { beyond.mark ^= mark; }
        }
    }

    /// `part` is one of [`Joints::keepers`] from now on, or none any more.
    #[doc(hidden)]
    pub fn keeps_set_owner(&mut self, part: InstanceId, keeps: bool) {
        if !(if keeps { self.keepers.insert(part) } else { self.keepers.remove(&part) }) { return; }
        if let Some(beyond) = self.components.get(&part).map(|found| found.beyond.borrow_mut()).as_deref_mut().and_then(Option::as_mut) {
            if keeps { beyond.keepers.insert(part); } else { beyond.keepers.remove(&part); }
        }
    }

    /// The parts of `found` that a constraint holds ([`Component::ways`]), worked out now if nothing asked before.
    #[doc(hidden)]
    pub fn held_parts<'a>(&self, found: &'a Component) -> std::cell::Ref<'a, Option<FxHashSet<InstanceId>>> {
        let known = found.ways.borrow().is_some();
        if !known {
            let links = found.links.borrow();
            // (over its parts or over those that constraints hold, whichever are fewer)
            let held = if links.len() <= self.holding.len() {
                links.keys().inspect(|_| step()).filter(|part| self.holding.contains_key(part)).copied().collect()
            } else {
                self.holding.keys().inspect(|_| step()).filter(|part| links.contains_key(part)).copied().collect()
            };
            found.way_mark.set(self.way_marks_of(&held));
            *found.ways.borrow_mut() = Some(held);
        }
        found.ways.borrow()
    }

    #[doc(hidden)]
    pub fn way_marks_of(&self, parts: &FxHashSet<InstanceId>) -> u128 {
        parts.iter().inspect(|_| step()).fold(0, |mark, part| mark ^ self.way_marks.get(part).copied().unwrap_or(0))
    }

    /// `joint` holds the assemblies of `parts` together from now on, or no longer.
    #[doc(hidden)]
    pub fn mark_way(&mut self, joint: InstanceId, parts: [InstanceId; 2]) {
        let mark = way_mark(joint);
        for part in parts {
            let own = self.way_marks.entry(part).or_default();
            *own ^= mark;
            if *own == 0 {
                self.way_marks.remove(&part);
            }
            if let Some(found) = self.components.get(&part).filter(|found| found.ways.borrow().is_some()) {
                found.way_mark.set(found.way_mark.get() ^ mark);
            }
        }
    }

    fn way_mark_at(&self, part: InstanceId) -> u128 {
        match self.components.get(&part) {
            Some(found) => {
                drop(self.held_parts(found));
                found.way_mark.get()
            }
            None => self.way_marks.get(&part).copied().unwrap_or(0),
        }
    }

    /// Whether a constraint leads out of the parts linked to `part`, however many parts there are or constraints between them
    #[doc(hidden)]
    pub fn leads_out(&self, part: InstanceId) -> bool {
        !self.pair_constraints.is_empty() && self.way_mark_at(part) != 0
    }

    /// The one constraint that leads out of the parts linked to `part`, by its part there and the one outside; none if several do
    #[doc(hidden)]
    pub fn only_way(&self, part: InstanceId) -> Option<(InstanceId, InstanceId)> {
        let mark = self.way_mark_at(part);
        let joint = InstanceId { index: mark as u32, generation: (mark >> 32) as u32 };
        let &[(a, _), (b, _)] = self.listed_parts.get(&joint).filter(|_| mark == way_mark(joint))?;
        Some(if a == part || self.kept_together([a, part]) { (a, b) } else { (b, a) })
    }

    /// Whether a constraint holds `part` or one its kept component links to it, wherever it leads.
    #[doc(hidden)]
    pub fn is_held(&self, part: InstanceId) -> bool {
        !self.pair_constraints.is_empty()
            && match self.components.get(&part) {
                Some(found) => self.held_parts(found).as_ref().is_some_and(|held| !held.is_empty()),
                None => self.holding.contains_key(&part),
            }
    }

    /// What is kept of the mechanism `found` is in, if it still holds: the place of its best ranked part in [`Joints::bests`], that part, and
    /// the one its tree enters `found` at
    #[doc(hidden)]
    pub fn mechanism(&self, found: &Component) -> Option<(u32, InstanceId, InstanceId)> {
        let (_, kept, entered) = found.held.get().filter(|&(at, ..)| at == self.mechanism_changes)?;
        Some((kept, self.best_at(kept, entered)?, entered))
    }

    /// [`Joints::mechanism`] of the assembly that `part` is in, or of `part` alone
    #[doc(hidden)]
    pub fn mechanism_at(&self, part: InstanceId) -> Option<(u32, InstanceId, InstanceId)> {
        match self.components.get(&part) {
            Some(found) => self.mechanism(found),
            None => self.lone.get(&part).and_then(|&(kept, entered)| Some((kept, self.best_at(kept, entered)?, entered))),
        }
    }

    /// The assembly that `part` is in, a loose one, or `part` alone is entered at a part of it by the tree of a mechanism, kept at a place
    /// in [`Joints::bests`]; none: it is in no mechanism.
    #[doc(hidden)]
    pub fn keep_held(&mut self, part: InstanceId, held: Option<(u32, InstanceId)>) {
        self.spare += usize::from(held.is_some());
        match (self.components.get(&part), held) {
            (Some(found), _) => found.held.set(held.map(|(kept, entered)| (self.mechanism_changes, kept, entered))),
            (None, Some(held)) => {
                self.lone.insert(part, held);
            }
            (None, None) => {
                self.lone.remove(&part);
            }
        }
    }

    /// In place of one in [`Joints::bests`]: nothing leads out of the assembly, whose own root is the best part
    #[doc(hidden)]
    pub const ALONE: u32 = u32::MAX;

    fn best_at(&self, kept: u32, entered: InstanceId) -> Option<InstanceId> {
        if kept == Self::ALONE { Some(entered) } else { self.bests[kept as usize].best }
    }

    /// A place for the mechanism of `best` in [`Joints::bests`].
    #[doc(hidden)]
    pub fn keep_best(&mut self, best: InstanceId) -> u32 {
        self.spare += 1;
        *self.best_places.entry(best).or_insert_with(|| {
            self.bests.push(Mechanism { best: Some(best), ..Mechanism::default() });
            self.bests.len() as u32 - 1
        })
    }

    /// `root` is the root of an assembly of the mechanism at `place`, one that was in none before if `fresh`; none: an assembly left it.
    #[doc(hidden)]
    pub fn root_changed(&mut self, place: u32, root: Option<Ranked>, fresh: bool) {
        let Some(kept) = self.bests.get_mut(place as usize).filter(|kept| !kept.roots.is_empty()) else { return };
        kept.roots.extend(root);
        kept.changes += usize::from(!fresh);
        // (so those that are none any more or came twice are never more than three times those that are, and a few)
        if kept.changes * 4 > kept.roots.len() * 3 + 64 {
            self.outdate(place);
        }
    }

    /// `best` is the best ranked part of the mechanism at `place` now. (It isn't found there by that part: an anchored one may have
    /// another place, for other mechanisms that end at it.)
    #[doc(hidden)]
    pub fn set_best(&mut self, place: u32, best: InstanceId) {
        if let Some(was) = self.bests[place as usize].best.replace(best)
            && self.best_places.get(&was) == Some(&place)
        {
            self.best_places.remove(&was);
        }
    }

    /// The assembly of `part` joined others, lost some of its parts or changed its rank, or (`fresh`) a constraint holds it now and none did
    /// before.
    #[doc(hidden)]
    pub fn leaf(&mut self, part: InstanceId, fresh: bool) {
        self.outdated += 1;
        // (a script that changes more than it reads, and places of mechanisms that are gone: there are no more mechanisms than constraints)
        if self.leaves.len() > self.pair_constraints.len() + 8 || self.many_gone() {
            self.outdate_mechanisms();
        }
        self.leaves.push((part, fresh));
        self.rehold(part, Reach::Assembly);
    }

    /// Whether more of the places in [`Joints::bests`] are those of mechanisms that are gone than there can be mechanisms, and a few: as many
    /// have been found anew since then
    fn many_gone(&self) -> bool {
        self.bests.len() > self.pair_constraints.len() + self.pair_constraints.len().max(8)
    }

    /// What is kept of the mechanism at `place` is out of date.
    fn outdate(&mut self, place: u32) {
        let Some(best) = self.bests.get_mut(place as usize).and_then(|kept| std::mem::take(kept).best) else { return };
        if self.best_places.get(&best) == Some(&place) {
            self.best_places.remove(&best);
        }
    }

    /// Something changed at `part` that can change the mechanisms its constraints lead to: what is kept of them is out of date. That takes a
    /// step for each of those constraints, however many there are and whatever else is kept; but once that is more steps than it took to find all
    /// that is kept, all of it is out of date, and found again in no more.
    #[doc(hidden)]
    pub fn outdate_at(&mut self, part: InstanceId) {
        self.outdated += 1;
        let mut near = vec![part];
        if self.leads_out(part) {
            let held = self.components.get(&part).map(|found| self.held_parts(found));
            let parts = held.iter().flat_map(|held| held.iter().flatten()).copied().chain(held.is_none().then_some(part));
            near.extend(parts.flat_map(|part| self.holding.get(&part).into_iter().flatten()).take(self.spare + 1).inspect(|_| step()).filter_map(|joint| self.listed_parts.get(joint)).flatten().map(|&(part, _)| part));
        }
        let steps = near.len() / 2;
        if steps > self.spare || self.many_gone() {
            return self.outdate_mechanisms();
        }
        self.spare -= steps;
        for part in near {
            match self.mechanism_at(part) {
                Some((Self::ALONE, ..)) => self.keep_held(part, None),
                Some((place, ..)) => self.outdate(place),
                None => {}
            }
        }
    }

    /// The constraint between the assemblies of `parts` is gone. Whether one of them hung from the other by it alone, without the
    /// mechanism's best part: then it is in none now, and every other assembly stays held as it was.
    #[doc(hidden)]
    pub fn let_go(&mut self, parts: [InstanceId; 2]) -> bool {
        if self.best_lost {
            return false;
        }
        let bare = parts.map(|part| !self.leads_out(part));
        let kept = parts.iter().find_map(|&part| self.mechanism_at(part));
        let best = kept.map(|(_, best, _)| best);
        let leaves = |side: usize| {
            bare[side]
                && (self.components.get(&parts[1 - side]).is_some_and(|stem| !stem.anchored.borrow().is_empty())
                    || best.is_some_and(|best| best != parts[side] && !self.kept_together([best, parts[side]])))
        };
        if bare != [true, true] && !leaves(0) && !leaves(1) {
            return false;
        }
        // (a mechanism of these two alone, as one made last and gone at once)
        if bare == [true, true]
            && let Some(Mechanism { best: Some(last), .. }) = self.bests.pop_if(|last| best.is_some() && best == last.best)
        {
            self.best_places.remove(&last);
        }
        for side in 0..2 {
            if bare[side] {
                self.keep_held(parts[side], None);
                self.rehold(parts[side], Reach::Assembly);
            }
        }
        if let Some((place, ..)) = kept {
            self.root_changed(place, None, false);
        }
        true
    }

    /// The link between the assemblies of `ends` is gone, which the mechanism's tree entered as one (`held`: [`Component::held`]), and
    /// constraints hold both. Whether the one it didn't enter hangs straight from the best part's assembly by one constraint alone: then
    /// that holds it, and every other assembly stays held as it was.
    fn hung_apart(&mut self, held: Option<(u64, u32, InstanceId)>, ends: [InstanceId; 2]) -> bool {
        let Some((_, kept, entered)) = held.filter(|&(_, kept, _)| kept != Self::ALONE) else { return false };
        let Some(best) = self.best_at(kept, entered) else { return false };
        let with = |a: InstanceId, b: InstanceId| a == b || self.kept_together([a, b]);
        // (of several anchored parts each roots an assembly of its own)
        let single = self.components.get(&best).is_none_or(|found| found.single_root() == Some(best));
        if !single || ends.iter().any(|&end| with(end, best)) {
            return false;
        }
        let (leaf, stem) = if with(ends[0], entered) { (ends[1], ends[0]) } else { (ends[0], ends[1]) };
        let Some((here, _)) = self.only_way(leaf).filter(|&(_, there)| with(there, best)) else { return false };
        self.keep_held(leaf, Some((kept, here)));
        self.keep_held(stem, Some((kept, entered)));
        self.rehold(leaf, Reach::Assembly);
        true
    }

    /// Something changed at `part` that can change a mechanism.
    #[doc(hidden)]
    pub fn mechanism_changed(&mut self, part: InstanceId, reach: Reach) {
        self.outdate_at(part);
        self.rehold(part, reach);
    }

    #[doc(hidden)]
    pub fn outdate_mechanisms(&mut self) {
        self.mechanism_changes += 1;
        self.outdated += 1;
        self.spare = 0;
        self.bests.clear();
        self.best_places.clear();
        self.lone.clear();
        self.leaves.clear();
        self.best_lost = false;
    }

    /// Notes that what changed at `part` may have left assemblies held at another part than before. That moves a part only where one is
    /// unread, or a joint turns both of its sides the same way.
    #[doc(hidden)]
    pub fn rehold(&mut self, part: InstanceId, reach: Reach) {
        if self.reholds() {
            self.reheld.push((part, reach));
        }
    }

    #[inline]
    #[doc(hidden)]
    pub fn reholds(&self) -> bool {
        !self.unread.is_empty() || self.is_angled()
    }

    /// Whether `motor`, whose CurrentAngle was read, turns its parts ([`Joints::angled`]).
    #[doc(hidden)]
    pub fn turns(&self, motor: InstanceId, turns: bool) {
        if turns {
            self.angled.borrow_mut().insert(motor);
        } else if self.is_angled() {
            self.angled.borrow_mut().remove(&motor);
        }
    }

    #[doc(hidden)]
    pub fn is_angled(&self) -> bool {
        !self.angled.borrow().is_empty()
    }

    /// Forgets the kept component of `part`, for each of its parts.
    #[doc(hidden)]
    pub fn drop_component(&mut self, part: InstanceId) {
        let Some(found) = self.components.get(&part).cloned() else {
            // (one alone whose links join it to others with this write)
            if self.leads_out(part) {
                self.keep_held(part, None);
                self.leaf(part, false);
            }
            return;
        };
        // (parts that no constraint holds are in no mechanism: they come and go all the time)
        if self.is_held(part) {
            self.mechanism_changed(part, Reach::Component);
        }
        self.components.remove(&part);
        self.unsettled = None;
        for other in found.parts() {
            if self.components.get(&other).is_some_and(|kept| Rc::ptr_eq(kept, &found)) {
                self.components.remove(&other);
            }
        }
    }

    /// The place `joint` holds in `part`'s list (`known`: the place of the joint being taken out, which may no longer be indexed).
    fn place_under(&self, joint: InstanceId, part: InstanceId, known: (InstanceId, u32)) -> u32 {
        if joint == known.0 {
            return known.1;
        }
        self.indexed_place(joint, part)
    }

    /// The place an indexed `joint` holds in `part`'s list.
    #[doc(hidden)]
    pub fn indexed_place(&self, joint: InstanceId, part: InstanceId) -> u32 {
        let entry = &self.indexed[&joint];
        if entry.parts[0] == Some(part) { entry.places[0] } else { entry.places[1] }
    }

    /// Where `joint` (at `place` in `part`'s list) goes among `list`, a kept component's links of `part` in its list's order.
    #[doc(hidden)]
    pub fn link_at(&self, list: &[(InstanceId, InstanceId)], part: InstanceId, joint: InstanceId, place: u32) -> usize {
        list.partition_point(|&(other, _)| self.place_under(other, part, (joint, place)) < place)
    }

    /// The link of `joint` between `parts` (at `places` in their lists) stopped: their kept component (both are in the same one, or
    /// None: nothing is changed) drops it from both parts' links and, when nothing else links its two sides, the side found first
    /// to end leaves it as a component of its own (none for one part), each side then walked one link at a time in turn: it costs
    /// the smaller side, not the whole component, as a client's link change does not walk its assembly. Its assemblies and what
    /// its reads kept go; its anchored parts and best ranked part go with their sides.
    #[doc(hidden)]
    pub fn unlink(&mut self, joint: InstanceId, parts: [InstanceId; 2], places: [u32; 2]) -> Option<()> {
        let found = self.components.get(&parts[0])?.clone();
        if !self.components.get(&parts[1]).is_some_and(|other| Rc::ptr_eq(other, &found)) {
            return None;
        }
        let at = {
            let links = found.links.borrow();
            let mut at = [0; 2];
            for side in 0..2 {
                let list = links.get(&parts[side])?;
                at[side] = self.link_at(list, parts[side], joint, places[side]);
                if list.get(at[side]).map(|&(other, _)| other) != Some(joint) {
                    return None;
                }
            }
            at
        };
        {
            let mut links = found.links.borrow_mut();
            for side in 0..2 {
                links.get_mut(&parts[side]).expect("listed").remove(at[side]);
            }
        }
        self.unlinked(&found, joint, parts, places, &Pending::default());
        Some(())
    }

    /// The links of `ended` (each joint with its two parts, Part0's first, and its places in their lists: the links one write
    /// ended, in turn) stopped: as [`Joints::unlink`] for each in turn, with the same components, splits and kept assemblies, but
    /// each part's kept list loses all of its links that ended at once, so what a write's link changes cost grows with the links,
    /// however many of them one part has (each link taken out of a list moved the rest of the list: a part with 30,000 welds to one
    /// other part taken out of its world took 0.2 to 0.5 s of host time, 30 parts with 1,000 each 0.05). The links not unlinked yet
    /// still link their parts for each split ([`Pending`], [`sides`]). Whether each was unlinked: not when its parts are not both in
    /// one kept component, or it is not at its places in their lists; the components of the parts of those go first, each whole.
    fn unlink_all(&mut self, ended: &[(InstanceId, [InstanceId; 2], [u32; 2])]) -> Vec<bool> {
        if let &[(joint, parts, places)] = ended {
            return vec![self.unlink(joint, parts, places).is_some()];
        }
        // (where each is in its parts' lists, as they are before any leaves: the others leaving moves none of them out)
        let placed = |joints: &Joints, (joint, parts, places): (InstanceId, [InstanceId; 2], [u32; 2])| -> Option<(Rc<Component>, [usize; 2])> {
            let found = joints.components.get(&parts[0])?;
            if !joints.components.get(&parts[1]).is_some_and(|other| Rc::ptr_eq(other, found)) {
                return None;
            }
            let links = found.links.borrow();
            let mut at = [0; 2];
            for side in 0..2 {
                let list = links.get(&parts[side])?;
                at[side] = joints.link_at(list, parts[side], joint, places[side]);
                if list.get(at[side]).map(|&(other, _)| other) != Some(joint) {
                    return None;
                }
            }
            Some((found.clone(), at))
        };
        let mut located: Vec<Option<(Rc<Component>, [usize; 2])>> = ended.iter().map(|&link| placed(self, link)).collect();
        if located.iter().any(Option::is_none) {
            for (&(_, parts, _), at) in ended.iter().zip(&located) {
                if at.is_none() {
                    self.drop_component(parts[0]);
                    self.drop_component(parts[1]);
                }
            }
            for (&(_, parts, _), at) in ended.iter().zip(located.iter_mut()) {
                if at.as_ref().is_some_and(|(found, _)| !self.components.get(&parts[0]).is_some_and(|kept| Rc::ptr_eq(kept, found))) {
                    *at = None;
                }
            }
        }
        // (each part's links that ended, in turn, with their places in its list)
        let mut taken: Vec<(InstanceId, u32, u32)> = Vec::with_capacity(2 * ended.len());
        for (index, at) in located.iter().enumerate() {
            if let Some((_, at)) = at {
                let parts = ended[index].1;
                taken.extend([(parts[0], index as u32, at[0] as u32), (parts[1], index as u32, at[1] as u32)]);
            }
        }
        taken.sort_unstable();
        let mut pending = Pending { ranges: FxHashMap::with_capacity_and_hasher(taken.len(), Default::default()), links: Vec::with_capacity(taken.len()) };
        let mut places: Vec<usize> = Vec::new();
        let mut first = 0;
        while first < taken.len() {
            let part = taken[first].0;
            let last = first + taken[first..].iter().take_while(|&&(other, ..)| other == part).count();
            let found = &located[taken[first].1 as usize].as_ref().expect("located").0;
            let mut links = found.links.borrow_mut();
            let list = links.get_mut(&part).expect("listed");
            // (the list closes up once over its links that left, from the first)
            places.clear();
            places.extend(taken[first..last].iter().map(|&(.., at)| at as usize));
            places.sort_unstable();
            let (mut kept, mut next) = (places[0], 0);
            for place in places[0]..list.len() {
                if places.get(next) == Some(&place) {
                    next += 1;
                    continue;
                }
                list[kept] = list[place];
                kept += 1;
            }
            list.truncate(kept);
            pending.ranges.insert(part, (first as u32, last as u32));
            pending.links.extend(taken[first..last].iter().map(|&(_, index, _)| {
                let (joint, parts, _) = ended[index as usize];
                (joint, if parts[0] == part { parts[1] } else { parts[0] })
            }));
            first = last;
        }
        for (index, &(joint, parts, places)) in ended.iter().enumerate() {
            if located[index].is_none() {
                continue;
            }
            pending.pop(parts[0]);
            pending.pop(parts[1]);
            // (the component both parts are in now: a split before this link leaves them together, as it still linked them)
            let found = self.components.get(&parts[0]).cloned().expect("kept");
            debug_assert!(self.components.get(&parts[1]).is_some_and(|other| Rc::ptr_eq(other, &found)), "both parts of a link not yet unlinked are in one component");
            self.unlinked(&found, joint, parts, places, &pending);
        }
        located.iter().map(Option::is_some).collect()
    }

    /// The link of `joint` between `parts` (at `places` in their lists) left their lists in `found`, their kept component
    /// ([`Joints::unlink`]; `pending`: links that left them too but still link their parts, [`Joints::unlink_all`]): the component
    /// splits when nothing else links its two sides.
    fn unlinked(&mut self, found: &Rc<Component>, joint: InstanceId, parts: [InstanceId; 2], places: [u32; 2], pending: &Pending) {
        let (anchored_before, best_before) = (found.anchored.borrow().len(), found.best.get());
        let settled = found.settled.get();
        let roots = found.take_roots();
        let bodies = std::mem::take(&mut found.memo.borrow_mut().bodies);
        self.unsettled = None;
        // (known from here on, by both of its sides)
        drop(self.held_parts(found));
        let apart = sides(&found.links.borrow(), pending, parts);
        found.relinked();
        // (a side that keeps every root keeps its paths from them, and stays settled, its parts' assemblies kept, unless they were
        // placed from a part that goes with the other side; the others, and both sides while something else links them, which may
        // change the paths, are not known to be)
        found.settled.set(false);
        let Some(apart) = apart else {
            // (of several anchored parts each roots an assembly of its own, and a part may hang from another one of them now)
            if anchored_before > 1 && self.held_parts(found).as_ref().is_some_and(|held| !held.is_empty()) {
                self.mechanism_changed(parts[0], Reach::Component);
            }
            return;
        };
        found.ranked.set(None);
        let mut moved_beyond = None;
        if let Some(rest) = found.beyond.borrow_mut().as_mut()
            && let Some(beyond) = self.beyond_of(apart.iter()) {
            rest.mark ^= beyond.mark;
            for part in &beyond.keepers { rest.keepers.remove(part); }
            moved_beyond = Some(beyond);
        }
        // (the side that leaves: its links, anchored parts and best ranked part go with it)
        let mut moved: FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>> = FxHashMap::default();
        let mut moved_anchored: FxHashSet<InstanceId> = FxHashSet::default();
        {
            let mut links = found.links.borrow_mut();
            let mut anchored = found.anchored.borrow_mut();
            for part in &apart {
                if let Some(list) = links.remove(part) {
                    moved.insert(*part, list);
                }
                if anchored.remove(part) {
                    moved_anchored.insert(*part);
                }
            }
        }
        let best = found.best.get();
        if best.is_some_and(|best| moved.contains_key(&best)) {
            found.best.set(None);
        }
        let about = found.about.get();
        let about_apart = about.filter(|about| moved.contains_key(about));
        if about_apart.is_some() {
            found.about.set(None);
        }
        let ways_apart = found.ways.borrow_mut().as_mut().map(|ways| -> FxHashSet<InstanceId> {
            if ways.is_empty() { Default::default() } else { apart.iter().copied().filter(|part| ways.remove(part)).collect() }
        });
        let mark_apart = ways_apart.as_ref().map_or(0, |ways| self.way_marks_of(ways));
        found.way_mark.set(found.way_mark.get() ^ mark_apart);
        // (a side that no constraint leads out of leaves the mechanism as it was, unless its best part was the mechanism's)
        let held = found.held.take().filter(|&(at, kept, entered)| at == self.mechanism_changes && self.best_at(kept, entered).is_some());
        let bare = [found.way_mark.get(), mark_apart].map(|mark| mark == 0);
        let steady = match bare {
            [true, true] => true,
            [false, false] => false,
            [bare_kept, _] => {
                let anchored = [!found.anchored.borrow().is_empty(), !moved_anchored.is_empty()];
                let (bare, other) = if bare_kept { (0, 1) } else { (1, 0) };
                let has_best = |best: InstanceId| if bare_kept { found.links.borrow().contains_key(&best) } else { moved.contains_key(&best) };
                !anchored[bare] && (anchored[other] || held.is_some_and(|(_, kept, entered)| !self.best_at(kept, entered).is_some_and(has_best)))
            }
        };
        let fixed = !found.anchored.borrow().is_empty() && !moved_anchored.is_empty();
        // (the mass reads' walks of the staying side's parts, the side split off marked gone in them)
        let side = usize::from(moved.contains_key(&parts[1]));
        let bodies: FxHashMap<InstanceId, Body> = bodies
            .into_iter()
            .filter(|(part, _)| !moved.contains_key(part))
            .filter_map(|(part, mut body)| body.cut(&moved, parts[side], joint, places[1 - side]).then_some((part, body)))
            .collect();
        found.memo.borrow_mut().bodies = bodies;
        // (which side holds every root: all the anchored parts, else the best ranked; the other side's parts were all in the
        // assembly of the root side's end of the link, below it)
        let (roots_apart, roots_kept) = if anchored_before > 0 {
            (found.anchored.borrow().is_empty(), moved_anchored.is_empty())
        } else {
            (best_before.is_some_and(|best| moved.contains_key(&best)), best_before.is_some_and(|best| found.links.borrow().contains_key(&best)))
        };
        let (end_apart, end_kept) = if moved.contains_key(&parts[0]) { (parts[0], parts[1]) } else { (parts[1], parts[0]) };
        let kept_size = found.size() as isize;
        let mut roots = roots;
        if apart.len() > 1 {
            let piece = Rc::new(Component::new(moved, moved_anchored));
            piece.best.set(best.filter(|best| apart.contains(best)));
            piece.settled.set(settled && roots_apart && about == about_apart);
            piece.about.set(about_apart);
            *piece.ways.borrow_mut() = ways_apart;
            piece.way_mark.set(mark_apart);
            piece.held.set(held.filter(|_| steady && !bare[1]));
            piece.derived.set(found.derived.get());
            *piece.beyond.borrow_mut() = moved_beyond;
            if roots_apart && let Some(mut kept) = roots.take() && kept.resize(end_apart, -kept_size).is_some() {
                *piece.roots.borrow_mut() = Some(kept);
            }
            for part in &apart {
                self.components.insert(*part, piece.clone());
            }
        } else {
            self.components.remove(&apart[0]);
            self.keep_held(apart[0], held.filter(|_| steady && !bare[1]).map(|(_, kept, entered)| (kept, entered)));
        }
        found.settled.set(settled && roots_kept && about_apart.is_none());
        found.held.set(held.filter(|_| steady && !bare[0]));
        let ends = [end_kept, end_apart];
        if steady || self.hung_apart(held, ends) {
            // (another part may be its best now)
            for end in ends {
                if self.mechanism_at(end).is_some_and(|(kept, ..)| kept != Self::ALONE) {
                    self.leaf(end, false);
                }
            }
        } else if let (Some(side), 0..=1) = (bare.iter().position(|bare| !bare).filter(|_| bare[0] != bare[1]), anchored_before) {
            let best = self.only_way(ends[side]).and_then(|(_, there)| self.mechanism_at(there)).map(|(_, best, _)| best);
            self.best_lost |= best.is_some_and(|best| best == ends[1 - side] || self.kept_together([best, ends[1 - side]]));
            self.leaf(ends[side], false);
        } else {
            // (a part that hung from an anchored one on the other side hangs from one on its own now)
            let reach = if fixed { Reach::Component } else { Reach::Mechanism };
            for end in ends {
                self.mechanism_changed(end, reach);
            }
        }
        if roots_kept && let Some(mut kept) = roots && kept.resize(end_kept, -(apart.len() as isize)).is_some() {
            *found.roots.borrow_mut() = Some(kept);
        }
        // (a side of one part is no component)
        if found.size() == 1 {
            for part in found.parts() {
                self.components.remove(&part);
                self.keep_held(part, self.mechanism(found).map(|(kept, _, entered)| (kept, entered)));
            }
        }
    }

    /// The joints [`Joints::join`] left for later go into their parts' kept lists, each at its place: each list takes its new ones
    /// in one pass from the first of them, so links joined in turn cost the links, however many of them one part has (each joint
    /// put into a list moved the rest of it).
    #[doc(hidden)]
    pub fn insert_later(&self, later: Later) {
        for (part, mut new) in later {
            let Some(found) = self.components.get(&part) else { continue };
            let mut links = found.links.borrow_mut();
            let Some(list) = links.get_mut(&part) else { continue };
            new.sort_unstable_by_key(|&(place, _)| place);
            let mut read = list.len();
            list.extend(new.iter().map(|&(_, link)| link));
            let mut write = list.len();
            for &(place, link) in new.iter().rev() {
                while read > 0 && self.indexed_place(list[read - 1].0, part) > place {
                    read -= 1;
                    write -= 1;
                    list[write] = list[read];
                }
                write -= 1;
                list[write] = link;
            }
        }
    }
}

#[doc(hidden)]
pub fn setup_of(state: &State) -> Option<Rc<Setup>> {
    if state.joints.created == 0 {
        return None;
    }
    state.joints.setup.clone()
}

#[doc(hidden)]
#[inline]
pub fn alive(state: &State, id: InstanceId) -> bool {
    state.dom.get(id).is_some()
}

#[doc(hidden)]
pub fn reference(state: &State, id: InstanceId, name: NameId) -> Option<InstanceId> {
    state.dom.raw_get(id, name).and_then(Value::as_instance).filter(|&target| alive(state, target))
}

#[inline(always)]
#[doc(hidden)]
pub fn parts_of(state: &State, setup: &Setup, joint: InstanceId) -> [Option<InstanceId>; 2] {
    // (an engine that made no attached joint asks no joint its kind: the walks cost what they did before there were any)
    if state.joints.attached_made != 0 {
        return parts_of_any(state, setup, joint);
    }
    [reference(state, joint, setup.part0), reference(state, joint, setup.part1)]
}

#[inline(never)]
fn parts_of_any(state: &State, setup: &Setup, joint: InstanceId) -> [Option<InstanceId>; 2] {
    parts_of_kind(state, setup, joint, setup.kind(state.dom.at(joint).class))
}

/// [`parts_of`] for a joint whose kind the caller has read.
#[inline]
fn parts_of_kind(state: &State, setup: &Setup, joint: InstanceId, kind: Kind) -> [Option<InstanceId>; 2] {
    if matches!(kind, Kind::Solver(_)) { return listed::parts(state, setup, joint); }
    if kind == Kind::Attached {
        return attached_parts(state, setup, joint);
    }
    [reference(state, joint, setup.part0), reference(state, joint, setup.part1)]
}

/// An AnimationConstraint's attachments (Attachment0's first), those that are alive.
#[doc(hidden)]
pub fn attachments(state: &State, setup: &Setup, joint: InstanceId) -> [Option<InstanceId>; 2] {
    [setup.attachment0, setup.attachment1].map(|name| name.and_then(|name| reference(state, joint, name)))
}

/// An attached joint's parts ([`Kind::Attached`]): the BasePart each of its attachments is parented to. It links them, when it is
/// Enabled, IsKinematic and in their world, as a Motor6D with C0 = Attachment0.CFrame and C1 = Attachment1.CFrame links its Part0
/// and Part1: Part1 = Part0 * Attachment0.CFrame * Transform * Attachment1.CFrame:Inverse() (Studio 0.747, a playing client and its
/// server, two sessions each: to 1.5e-7; tools/parity/probes/animation_constraints.luau). Measured with it:
/// - it joins one assembly, rooted as JointInstances' are (an anchored part, else the rank: a part named HumanoidRootPart before a
///   larger one); not IsKinematic (the default of one made by Instance.new: MaxForce 10000, MaxTorque 10000), or one whose two
///   attachments are under one part, or itself outside the parts' world, links nothing (each part its own assembly);
/// - made in the world, Enabled, an Attachment0 / Attachment1 written, or an attachment moved under another part: the parts are
///   placed at once, as a JointInstance's Part0 / Part1 / Enabled write places them; a Transform write, an attachment's CFrame write
///   and IsKinematic turned on (which links at once) place them after PreSimulation, in the batch that applies Motor6D.Transform
///   ([`step_transforms`]); a Transform write fires no Changed;
/// - a Position / Orientation write to one of its parts rewrites no attachment: the part moves, and the assembly settles from its
///   root at once, so a part below the root stays where the joint holds it and the root carries the rest ([`move_alone`]).
///
/// A RigidConstraint is such a joint whose Transform is the identity, always kinematic, by the same rules (Studio 0.747, a playing
/// client and its server, two sessions each: placed to 1e-6, the root, Active, each change's placing at once or after
/// PreSimulation, Position / Orientation writes, homes: tools/parity/probes/rigid_constraints.luau). An Animator does not pose it.
///
/// An attachment may be a Bone, or hang from its part through Bones and Attachments (an Attachment under a Bone): its part is the
/// part the chain hangs from, and its C0 or C1 its frame relative to that part, each Bone in the chain where its animation puts it
/// (CFrame * Transform, its own too) ([`hung`]). Roblox's announcement "Changes to Bones and Constraints" (2021-11-04,
/// https://devforum.roblox.com/t/changes-to-bones-and-constraints/1535644): "Constraints attached to Bones will use the animated
/// position of those Bones", the Bones taken "just like they were Attachments"; an Attachment under a Bone goes with the Bone's
/// animated frame as [`super::hung_from`] measured it in Studio. A Bone's Transform write, or a CFrame write to a Bone or an
/// Attachment of the chain, places the parts with the simulation step as the joint's own Transform does; moving one of them
/// re-points the joint at once ([`carrier_changed`]). Not measured: when a client places the parts after an Animator poses the
/// Bones (taken as a Motor6D's: after PreSimulation).
#[doc(hidden)]
pub fn attached_parts(state: &State, setup: &Setup, joint: InstanceId) -> [Option<InstanceId>; 2] {
    attachments(state, setup, joint).map(|attachment| hung_part(state, setup, attachment?))
}

/// The part an attached joint's attachment hangs from ([`attached_parts`]): its parent, or the parent of the chain of Bones and
/// Attachments above it; `None` when the chain ends anywhere else (an attachment in a Folder links nothing, as before).
fn hung_part(state: &State, setup: &Setup, attachment: InstanceId) -> Option<InstanceId> {
    let mut at = attachment;
    loop {
        let parent = state.dom.parent_of(at)?;
        let class = state.dom.at(parent).class;
        if setup.is_part_class(class) {
            return Some(parent);
        }
        if setup.hang(class) == Hang::None {
            return None;
        }
        at = parent;
    }
}

/// An attachment's own frame below what it hangs from ([`hung`]): a Bone's CFrame * Transform, any other's CFrame.
fn hung_local(state: &State, setup: &Setup, id: InstanceId) -> Affine3A {
    let own = cframe_of(state, setup, id);
    if setup.hang(state.dom.at(id).class) == Hang::Bone {
        own * frame::affine_of(state.dom.raw_get(id, setup.transform))
    } else {
        own
    }
}

/// Whether an attachment hangs straight from a part, its frame its CFrame (no Bone or Attachment between: [`hung`]).
fn hangs_straight(state: &State, setup: &Setup, attachment: InstanceId) -> bool {
    state.dom.parent_of(attachment).is_some_and(|parent| setup.is_part_class(state.dom.at(parent).class)) && setup.hang(state.dom.at(attachment).class) != Hang::Bone
}

/// An attached joint's attachment's frame relative to the part it hangs from ([`attached_parts`]): its own ([`hung_local`]) under
/// those of the Bones and Attachments above it, multiplied from the part down. The chain is walked up with the frames kept, the
/// first few in place, not recursed through (a script can nest attachments deeper than a stack holds frames for, as
/// [`super::hung_from`] keeps them). The identity where it hangs from no part.
#[doc(hidden)]
pub fn hung(state: &State, setup: &Setup, attachment: InstanceId) -> Affine3A {
    const INLINE: usize = 8;
    let mut inline = [Affine3A::IDENTITY; INLINE];
    let mut spill: Vec<Affine3A> = Vec::new();
    let mut count = 0;
    let mut at = attachment;
    loop {
        let own = hung_local(state, setup, at);
        if count < INLINE {
            inline[count] = own;
        } else {
            spill.push(own);
        }
        count += 1;
        let Some(parent) = state.dom.parent_of(at) else { return Affine3A::IDENTITY };
        let class = state.dom.at(parent).class;
        if setup.is_part_class(class) {
            break;
        }
        if setup.hang(class) == Hang::None {
            return Affine3A::IDENTITY;
        }
        at = parent;
    }
    let get = |index: usize| if index < INLINE { inline[index] } else { spill[index - INLINE] };
    // (from the top down, starting at the top's own frame: a lone attachment's frame is its CFrame to the bit)
    (0..count - 1).rev().fold(get(count - 1), |frame, index| frame * get(index))
}

/// Whether an attached joint is kinematic: an AnimationConstraint with IsKinematic on, a RigidConstraint always; one that is not
/// has separate assembly roots and can drive them through the enabled physics solver.
#[doc(hidden)]
pub fn kinematic(state: &State, setup: &Setup, joint: InstanceId) -> bool {
    is_rigid_constraint(state, setup, joint) || setup.is_kinematic.is_some_and(|name| state.dom.boolean(joint, name) == Some(true))
}

#[doc(hidden)]
pub fn is_rigid_constraint(state: &State, setup: &Setup, joint: InstanceId) -> bool {
    setup.rigid_constraint.is_some_and(|class| state.dom.at(joint).class == class)
}

#[doc(hidden)]
pub fn cframe_of(state: &State, setup: &Setup, id: InstanceId) -> Affine3A {
    frame::affine_of(state.dom.raw_get(id, setup.cframe))
}

#[doc(hidden)]
pub fn is_part(state: &State, reflection: &Reflection, setup: &Setup, id: InstanceId) -> bool {
    state.dom.get(id).is_some_and(|instance| reflection.class(instance.class).is_a(setup.base_part))
}

/// (Re)indexes a joint under the parts it names now: out of its old parts' lists and onto the end of its new ones', each at
/// the cost of one, however many joints name the part, marked there as linking or not.
#[doc(hidden)]
pub fn index_joint(state: &mut State, reflection: &Reflection, setup: &Setup, joint: InstanceId) {
    let flips = reindex(state, reflection, setup, joint, false);
    drop_flipped(&mut state.joints, &flips);
    note_turning(state, reflection, setup, joint);
}

/// [`index_joint`]'s work, the parts whose marks for the joint changed under its new parts returned ([`relink`]) for the caller
/// to drop or keep up. `keep_up`: a link the joint made between its old parts leaves their kept component, which splits when
/// nothing else links its sides ([`Joints::unlink`]), instead of dropping it.
#[doc(hidden)]
pub fn reindex(state: &mut State, reflection: &Reflection, setup: &Setup, joint: InstanceId, keep_up: bool) -> [Flip; 2] {
    if state.joints.attached_made != 0 && setup.kind(state.dom.at(joint).class).attachments() {
        track_attachments(state, setup, joint);
        track_carriers(state, setup, joint);
    }
    let parts = parts_of(state, setup, joint);
    let homed = joint_home(state, joint).is_some();
    let joints = &mut state.joints;
    let old = joints.indexed.get(&joint).copied();
    match old {
        Some(old) if old.parts == parts => return [None, None],
        Some(old) => joints.unindex(joint, &old, keep_up),
        None => {}
    }
    // (a side keeps its naming while its part stays; the other side's change does not name it anew)
    let named = [0, 1].map(|side| match old {
        Some(old) if old.parts[side] == parts[side] => old.named[side],
        _ => {
            joints.naming += 1;
            joints.naming
        }
    });
    let mut places = [0; 2];
    for side in 0..2 {
        let Some(part) = parts[side] else { continue };
        if side == 1 && parts[0] == Some(part) {
            places[1] = places[0];
            continue;
        }
        places[side] = joints.by_part.entry(part).or_default().push(joint, homed);
    }
    joints.indexed.insert(joint, Indexed { parts, places, taken: 0, named, listed: 0 });
    relink(state, reflection, setup, joint)
}

/// Keeps [`Joints::by_attachment`] as an attached joint names its attachments now.
fn track_attachments(state: &mut State, setup: &Setup, joint: InstanceId) {
    let now = attachments(state, setup, joint);
    let joints = &mut state.joints;
    let was = joints.attachments_of.get(&joint).copied().unwrap_or_default();
    if was == now {
        return;
    }
    // Changing only the other end preserves this attachment's listing.
    let order = setup.list_modes.is_some();
    untrack_attachments(joints, joint, was.map(|a| a.filter(|a| !order || !now.contains(&Some(*a)))));
    for attachment in now.into_iter().flatten() {
        let list = joints.by_attachment.entry(attachment).or_default();
        if !list.contains(&joint) {
            list.push(joint);
        }
    }
    if now == [None, None] {
        joints.attachments_of.remove(&joint);
    } else {
        joints.attachments_of.insert(joint, now);
    }
}

#[doc(hidden)]
pub fn untrack_attachments(joints: &mut Joints, joint: InstanceId, was: [Option<InstanceId>; 2]) {
    for attachment in was.into_iter().flatten() {
        if let Some(list) = joints.by_attachment.get_mut(&attachment) {
            list.retain(|&kept| kept != joint);
            if list.is_empty() {
                joints.by_attachment.remove(&attachment);
            }
        }
    }
}

/// Keeps [`Joints::by_carrier`] as an attached joint's attachments hang from their parts now: the Bones and Attachments above each,
/// below its part ([`hung`]). Other constraints have none.
fn track_carriers(state: &mut State, setup: &Setup, joint: InstanceId) {
    let mut now: Vec<InstanceId> = Vec::new();
    if setup.kind(state.dom.at(joint).class) == Kind::Attached {
        for attachment in attachments(state, setup, joint).into_iter().flatten() {
            let mut at = attachment;
            while let Some(parent) = state.dom.parent_of(at) {
                if setup.hang(state.dom.at(parent).class) == Hang::None {
                    break;
                }
                now.push(parent);
                at = parent;
            }
        }
    }
    let joints = &mut state.joints;
    if joints.carriers_of.get(&joint).map_or(now.is_empty(), |was| *was == now) {
        return;
    }
    if let Some(was) = joints.carriers_of.remove(&joint) {
        untrack_carriers(joints, joint, &was);
    }
    for &carrier in &now {
        let list = joints.by_carrier.entry(carrier).or_default();
        if !list.contains(&joint) {
            list.push(joint);
        }
    }
    if !now.is_empty() {
        joints.carriers_of.insert(joint, now);
    }
}

#[doc(hidden)]
pub fn untrack_carriers(joints: &mut Joints, joint: InstanceId, was: &[InstanceId]) {
    for carrier in was {
        if let Some(list) = joints.by_carrier.get_mut(carrier) {
            list.retain(|&kept| kept != joint);
            if list.is_empty() {
                joints.by_carrier.remove(carrier);
            }
        }
    }
}

/// The two parts an indexed joint links now, from its marks in their lists (None when it links none, or one part to itself).
#[doc(hidden)]
pub fn linked_pair(joints: &Joints, joint: InstanceId) -> Option<[InstanceId; 2]> {
    let entry = joints.indexed.get(&joint)?;
    let side = |side: usize| {
        let part = entry.parts[side]?;
        let place = entry.places[side] as usize;
        joints.by_part.get(&part).filter(|list| list.slots.get(place) == Some(&Some(joint)) && list.is_linking(place)).map(|_| part)
    };
    match (side(0), side(1)) {
        (Some(first), Some(second)) if first != second => Some([first, second]),
        _ => None,
    }
}

/// Works out again whether an indexed joint links each part it is listed under ([`link_in`]), marking its places; the parts whose
/// mark changed (Part0's side first), whose kept components the caller drops ([`drop_flipped`]) or keeps up ([`link_changed`]).
#[doc(hidden)]
pub fn relink(state: &mut State, reflection: &Reflection, setup: &Setup, joint: InstanceId) -> [Flip; 2] {
    let mut flips = [None, None];
    let Some(entry) = state.joints.indexed.get(&joint).copied() else { return flips };
    for side in 0..2 {
        let Some(part) = entry.parts[side] else { continue };
        if side == 1 && entry.parts[0] == Some(part) {
            continue;
        }
        let place = entry.places[side] as usize;
        if !state.joints.by_part.get(&part).is_some_and(|list| list.slots.get(place) == Some(&Some(joint))) {
            continue;
        }
        let on = alive(state, part) && world_of(state, reflection, setup, part).is_some_and(|world| link_in(state, reflection, setup, joint, part, world).is_some());
        if state.joints.by_part.get_mut(&part).is_some_and(|list| list.link(place, on)) {
            flips[side] = Some((part, on));
        }
    }
    // (a link that started or ended joins or splits the spatial grid's units: world/broadphase.rs settle)
    if let Some((first, second, on)) = clean_flip(&flips) {
        state.joints.link_event(joint, first, second, on);
    }
    state.joints.sync_pair(joint);
    flips
}

impl Joints {
    /// Keeps [`Joints::pairs`] as `joint` links now: under its pair while its marks say it links its two parts, else not.
    fn sync_pair(&mut self, joint: InstanceId) {
        let Some(entry) = self.indexed.get(&joint).copied() else { return };
        let [Some(first), Some(second)] = entry.parts else { return };
        if linked_pair(self, joint).is_some() {
            let order = pair_order(&entry);
            match self.pairs.entry(pair_key([first, second])) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(PairLinks::One(order, joint));
                }
                std::collections::hash_map::Entry::Occupied(mut slot) => {
                    let links = slot.get_mut();
                    match links {
                        PairLinks::One(was, other) => {
                            if *other != joint {
                                let many = BTreeMap::from([(*was, *other), (order, joint)]);
                                *links = PairLinks::Many(many);
                            }
                        }
                        PairLinks::Many(many) => {
                            many.insert(order, joint);
                        }
                    }
                }
            }
        } else {
            self.pair_remove([first, second], pair_order(&entry), joint);
        }
    }

    /// Takes `joint` (of `order`) out of the joints of the pair `parts` link by, when it is there.
    fn pair_remove(&mut self, parts: [InstanceId; 2], order: u64, joint: InstanceId) {
        let key = pair_key(parts);
        let Some(links) = self.pairs.get_mut(&key) else { return };
        match links {
            PairLinks::One(_, other) => {
                if *other == joint {
                    self.pairs.remove(&key);
                }
            }
            PairLinks::Many(many) => {
                if many.get(&order) == Some(&joint) {
                    many.remove(&order);
                }
                if many.len() == 1 {
                    let (&was, &other) = many.iter().next().expect("one left");
                    *links = PairLinks::One(was, other);
                }
            }
        }
    }
}

/// The parts whose marks changed lose their kept components.
#[doc(hidden)]
pub fn drop_flipped(joints: &mut Joints, flips: &[Flip; 2]) {
    for &(part, _) in flips.iter().flatten() {
        joints.drop_component(part);
    }
}

/// Takes the dom's log of the indexed joints and parts whose home changed, by whatever moved them (dom.rs Dom::log_homes), marks each
/// indexed joint in its parts' lists as in a world or not, and works out again whether each such joint, and each joint of each such
/// part in a world, links its parts ([`relink`]; none of a part in no world that none links): every indexed joint when the log
/// overflowed. Then the joints [`forget`] left.
/// Each link that ended (a joint, or one of its parts, taken out of their world, destroyed or moved to nil) leaves its parts' kept
/// component, which splits when nothing else links its sides, one link after another, each list losing its links at once
/// ([`Joints::unlink_all`]); a part whose world
/// changed and that still links others, and the parts of links that started, lose their components; `started`: a Parent write
/// into a world takes the links that started instead, each joint with its two parts (Part0's first), and joins their components
/// ([`reparented`]). The parts of the links that ended, both of each, for the price of a Parent write ([`reparented`]).
#[doc(hidden)]
pub fn take_homes(state: &mut State, reflection: &Reflection, setup: &Setup, mut started: Option<&mut Vec<(InstanceId, [InstanceId; 2])>>) -> Vec<(InstanceId, [InstanceId; 2])> {
    let log = state.dom.take_home_log();
    let State { dom, joints, .. } = state;
    let mark = |by_part: &mut FxHashMap<InstanceId, PartJoints>, joint: InstanceId, entry: &Indexed| {
        let homed = dom.home(joint).is_some();
        for side in 0..2 {
            let Some(part) = entry.parts[side] else { continue };
            if side == 1 && entry.parts[0] == Some(part) {
                continue;
            }
            let place = entry.places[side] as usize;
            if let Some(list) = by_part.get_mut(&part).filter(|list| list.slots.get(place) == Some(&Some(joint))) {
                list.mark(place, homed);
            }
        }
    };
    // (whether an instance is in a WorldRoot now, from the dom's homes: world_of's walk)
    let in_world = |dom: &crate::dom::Dom, id: InstanceId| {
        let mut home = dom.home(id);
        while let Some(node) = home {
            if reflection.class(dom.at(node).class).is_a(setup.world_root) {
                return true;
            }
            home = dom.home(node);
        }
        false
    };
    let mut parts: FxHashSet<InstanceId> = FxHashSet::default();
    let overflowed = log.is_none();
    match log {
        Some(log) if !log.is_empty() => {
            joints.takes += 1;
            for id in log {
                if let Some(entry) = joints.indexed.get_mut(&id).filter(|entry| entry.taken != joints.takes) {
                    entry.taken = joints.takes;
                    mark(&mut joints.by_part, id, entry);
                    joints.relinks.push(id);
                } else if joints.by_part.contains_key(&id) && parts.insert(id) {
                    // (a part's world changed: its joints in a world may link or stop; the others' homes are logged themselves. Its
                    // component goes once its links are worked out, unless they all ended. A part in no world that none of its
                    // joints links, and that holds none in its list of active joints, has none to start or stop: its home moved
                    // between places outside every world,
                    // JointsService and ReplicatedStorage say, which costs a client nothing a joint, so none is worked out again)
                    let list = &joints.by_part[&id];
                    if list.linking > 0 || in_world(dom, id) || joints.attached.contains_key(&id) || joints.listed.contains_key(&id) {
                        joints.relinks.extend(list.homed());
                    }
                }
            }
        }
        Some(_) => {}
        None => {
            for (&joint, entry) in &joints.indexed {
                mark(&mut joints.by_part, joint, entry);
            }
            joints.relinks.extend(joints.indexed.keys().copied());
            joints.components.clear();
            joints.outdate_mechanisms();
        }
    }
    let relinks = std::mem::take(&mut state.joints.relinks);
    state.joints.unlisted.extend(relinks.iter().copied());
    let mut flipped: Vec<(InstanceId, [Flip; 2])> = Vec::new();
    for joint in relinks {
        let flips = relink(state, reflection, setup, joint);
        if flips.iter().any(Option::is_some) {
            flipped.push((joint, flips));
        }
    }
    // (each link that ended leaves its parts' kept component, which splits when nothing else links its sides: those in a row
    // together, [`Joints::unlink_all`]; the components of the parts of the other changes go)
    let mut ended = Vec::new();
    let mut ending: Vec<(InstanceId, [InstanceId; 2], [u32; 2])> = Vec::new();
    let mut ending_flips: Vec<usize> = Vec::new();
    let unlink_ending = |joints: &mut Joints, ending: &mut Vec<(InstanceId, [InstanceId; 2], [u32; 2])>, ending_flips: &mut Vec<usize>| {
        for (done, &index) in joints.unlink_all(ending).into_iter().zip(ending_flips.iter()) {
            if !done {
                drop_flipped(joints, &flipped[index].1);
            }
        }
        ending.clear();
        ending_flips.clear();
    };
    for (index, (joint, flips)) in flipped.iter().enumerate() {
        let kept = match clean_flip(flips) {
            Some((first, second, false)) => {
                ended.push((*joint, [first, second]));
                if !overflowed {
                    ending.push((*joint, [first, second], state.joints.indexed[joint].places));
                    ending_flips.push(index);
                    continue;
                }
                false
            }
            Some((first, second, true)) if !overflowed && started.is_some() => {
                started.as_deref_mut().expect("taken").push((*joint, [first, second]));
                true
            }
            _ => false,
        };
        if !kept {
            unlink_ending(&mut state.joints, &mut ending, &mut ending_flips);
            drop_flipped(&mut state.joints, flips);
        }
    }
    unlink_ending(&mut state.joints, &mut ending, &mut ending_flips);
    // (a part that changed world and still links others moved with them: their component goes)
    for part in parts {
        if state.joints.components.contains_key(&part) {
            state.joints.drop_component(part);
        }
    }
    ended
}

/// Puts the joints whose homes the dom logged ([`Joints::unlisted`]) in their parts' lists of active joints, or takes them out, as
/// they now are, in the log's order (when the log overflowed, every indexed joint, in the order of the index's hash map:
/// [`take_homes`]): a move the engine makes in the dom without a Parent write (dom.rs reparent: one a test makes to overflow the
/// log, say) is not one [`reparented`] sees, and its joints catch up here before anything reads the lists, so no active joint is
/// ever missing from them (check_index). A Parent write's own joints are already where its walk put them: `walked`, that walk
/// ([`relist_moved`], right before), whose joints are passed by.
#[doc(hidden)]
pub fn list_logged(state: &mut State, reflection: &Reflection, setup: &Setup, walked: Option<u64>) {
    for joint in std::mem::take(&mut state.joints.unlisted) {
        if walked.is_some() && state.joints.indexed.get(&joint).map(|entry| entry.listed) == walked {
            continue;
        }
        refresh_attached(state, reflection, setup, joint, None);
    }
}

/// Readies the index and the lists of active joints for a walk or a read ([`scan_and_take`], [`list_logged`]).
#[doc(hidden)]
pub fn ensure_scanned(state: &mut State, reflection: &Reflection, setup: &Setup) {
    scan_and_take(state, reflection, setup, None);
    list_logged(state, reflection, setup, None);
}

/// Readies the index for a walk: every joint the index keeps indexed, once (those made before anything needed the index), the
/// active ones put in their parts' lists in the order of their slots (the engine did not see them become active; when that first
/// look comes inside a Parent write that brings joints in, it lists them so, and the write's walk then finds them listed and neither
/// orders nor charges them: once in an engine's life), each marked as in a world or not as the dom last logged its home, and as
/// linking or not ([`take_homes`]); the parts of the links that ended since the last take (`started`: the links that started).
#[doc(hidden)]
pub fn scan_and_take(state: &mut State, reflection: &Reflection, setup: &Setup, started: Option<&mut Vec<(InstanceId, [InstanceId; 2])>>) -> Vec<(InstanceId, [InstanceId; 2])> {
    if !state.joints.scanned {
        state.joints.scanned = true;
        let joints: Vec<InstanceId> = (0..state.dom.slot_count() as u32)
            .filter_map(|slot| state.dom.id_at_slot(slot))
            .filter(|&id| setup.kind(state.dom.at(id).class) != Kind::Other)
            .collect();
        for joint in joints {
            index_joint(state, reflection, setup, joint);
            refresh_attached(state, reflection, setup, joint, None);
        }
    }
    take_homes(state, reflection, setup, started)
}

/// `id` was made where it stands, its values filled, with no Parent write taking it there (a lazy import's instance: project/plan.rs
/// make_level, make_as; an eager instantiation's in a world, a model file mounted there: plan.rs index_made_in_worlds; a manifest
/// alias's copy: model_assets.rs install_alias): a rigid joint is indexed now when the index has
/// looked at the place already ([`ensure_scanned`]; before that, that look indexes it with the rest), so it links its parts as the
/// same joint made with the place does. Nothing is placed or charged: a client has it from the place's load.
pub fn made_in_place(state: &mut State, reflection: &Reflection, id: InstanceId) {
    if !state.joints.scanned {
        return;
    }
    let Some(setup) = setup_of(state) else { return };
    if setup.kind(state.dom.at(id).class) != Kind::Other {
        index_joint(state, reflection, &setup, id);
        refresh_attached(state, reflection, &setup, id, None);
    }
}

/// The parts of `joint` while it is active, as [`active_parts`] reads it, for a joint of any kind the index keeps (a WeldConstraint
/// too, which is never active in JointsService: [`homed_in`]): the joints a part's GetJoints lists ([`Joints::listed`]). An
/// AnimationConstraint is listed whether it is kinematic or not, as a client keeps it in the one list with the joints (Studio 0.747,
/// a playing client and its server: rigid_constraints.luau; one that is not kinematic links nothing: [`JointEntry::links`]).
#[doc(hidden)]
pub fn listed_now(state: &State, reflection: &Reflection, setup: &Setup, joint: InstanceId, moving: Option<&Moving>) -> Option<[InstanceId; 2]> {
    let instance = state.dom.get(joint)?;
    let kind = setup.kind(instance.class);
    if kind == Kind::Other || state.dom.boolean(joint, setup.enabled) == Some(false) {
        return None;
    }
    let [Some(part0), other] = parts_of_kind(state, setup, joint, kind) else { return None };
    let single = matches!(kind, Kind::Solver(ends) if setup.list_modes.as_ref().is_some_and(|modes| modes.single(state, joint, setup, ends)));
    let part1 = if single { part0 } else { other? };
    if !single && part0 == part1 || !is_part(state, reflection, setup, part0) || !is_part(state, reflection, setup, part1) {
        return None;
    }
    let counted_world = |part: InstanceId| {
        let world = world_of(state, reflection, setup, part);
        moving.map_or(world, |moving| moving.place(part, world, moving.old_world))
    };
    let world = counted_world(part0)?;
    if counted_world(part1) != Some(world) {
        return None;
    }
    if let Some(moving) = moving && matches!(kind, Kind::Solver(_)) {
        // part_joint_lists: a constraint on an attachment below a Bone enters after
        // the part's direct joints. The nested attachment has its own hierarchy step.
        // A one-ended constraint's Attachment1 is no end of it: the part it is in may enter later or not at all
        for (end, part) in attachments(state, setup, joint).into_iter().zip([part0, part1]).take(if single { 1 } else { 2 }) {
            if let Some(end) = end && state.dom.parent_of(end) != Some(part)
                && moving.place(end, Some(world), moving.old_world) != Some(world) { return None; }
        }
    }
    let home = joint_home(state, joint);
    let owner = if kind == Kind::Rotate {
        state.dom.parent_of(joint).filter(|parent| (*parent == part0 || *parent == part1)
            && moving.and_then(|m| m.returning_part) != Some(*parent)).unwrap_or(joint)
    } else { joint };
    match moving.map_or(home, |moving| moving.place(owner, home, moving.old_home)) {
        Some(home) if homed_in(state, reflection, setup, kind, home, world) => Some([part0, part1]),
        _ => None,
    }
}

/// The parts a Rotate, RotateP or RotateV holds while active, as [`listed_now`] reads it (Enabled, two different parts in one world, in
/// that world or in JointsService), for the physics world, which holds the two as a free hinge (world/physics/constraints).
#[doc(hidden)]
pub fn rotate_parts(state: &State, reflection: &Reflection, joint: InstanceId) -> Option<[InstanceId; 2]> {
    let setup = state.joints.setup.as_deref()?;
    if setup.kind(state.dom.get(joint)?.class) != Kind::Rotate { return None; }
    listed_now(state, reflection, setup, joint, None)
}

/// Puts `joint` in its parts' lists of active joints, or takes it out, as it now is: one that becomes active, or is active with
/// other parts than it was (another part, the two swapped), goes to the end of each of its parts' lists; one that stops being
/// active leaves them, the last joint of each list taking its place. What a playing client and its server show through
/// Workspace:UnjoinFromOutsiders' order (Studio 0.748, unjoin_from_outsiders.luau): the order joints were parented in, or got
/// their parts while parented, not the order they were made in; one taken out and parented again (the same frame or the next),
/// disabled and enabled, or given another part and then its own back, goes last and the last one takes its old place (of four
/// joints, the second out and back leaves 1, 4, 3, 2); one moved into JointsService, or whose C0 changed, keeps its place.
/// While a subtree moves into a world, its instances count as `moving` says. Returns the parts whose lists the joint left.
#[doc(hidden)]
pub fn refresh_attached(state: &mut State, reflection: &Reflection, setup: &Setup, joint: InstanceId, moving: Option<&Moving>) -> Option<[InstanceId; 2]> {
    // (the list of every kind first, by the same rule: [`Joints::listed`])
    let listed = listed_now(state, reflection, setup, joint, moving);
    if state.joints.listed_parts.get(&joint).map(|places| places.map(|(part, _)| part)) != listed {
        state.joints.detach_listed(joint);
        if let Some(parts) = listed {
            let (class, made) = (state.dom.at(joint).class, state.dom.at(joint).serial);
            let kind = setup.kind(class);
            let order = match kind {
                Kind::Solver(_) => Some(CONSTRAINT),
                Kind::Attached if !kinematic(state, setup, joint) => Some(CONSTRAINT),
                kind if kind.rigid() => Some(setup.union_rank(class)),
                _ => None,
            };
            state.joints.add_listed(joint, parts, made, order);
            if parts[0] != parts[1] && matches!(kind, Kind::Solver(_) | Kind::Attached) {
                for part in parts {
                    state.joints.unread.assembly_changed(part);
                }
                if order == Some(CONSTRAINT) && !matches!(kind, Kind::Solver(ends) if !ends.mechanism()) {
                    hold(state, setup, joint, parts);
                }
            }
        }
    }
    let now = listed.filter(|_| setup.kind(state.dom.at(joint).class).unjoined());
    let joints = &mut state.joints;
    let was = joints.attached_parts.get(&joint).map(|places| places.map(|(part, _)| part));
    if was == now {
        return None;
    }
    joints.detach(joint);
    if let Some(parts) = now {
        let places = parts.map(|part| {
            step();
            let list = joints.attached.entry(part).or_default();
            list.push(joint);
            (part, list.len() as u32 - 1)
        });
        joints.attached_parts.insert(joint, places);
    }
    was
}

/// What is kept of a mechanism
#[derive(Default)]
#[doc(hidden)]
pub struct Mechanism {
    /// Its best ranked part; none: it is out of date
    #[doc(hidden)]
    pub best: Option<InstanceId>,
    /// The roots of its assemblies by rank, the best first, and some that are none any more or ranked so before; none where several
    /// mechanisms end at the best one, an anchored one: they all have this place
    #[doc(hidden)]
    pub roots: BinaryHeap<Ranked>,
    /// How many of them may be none any more, since a walk found them all
    #[doc(hidden)]
    pub changes: usize,
}

/// A part by its rank as a root ([`root_first`]): a better one is greater
pub type Ranked = (bool, (bool, i64, u32), u32, InstanceId);

#[doc(hidden)]
pub fn ranked(state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> Ranked {
    let (counts, priority, size) = root_rank(state, reflection, setup, part);
    (anchored(state, setup, part), (counts, priority, size.to_bits()), state.dom.at(part).serial, part)
}

/// A number for `joint`, random in its upper half, that gives it back ([`Joints::only_way`]): of several together by exclusive or the two
/// halves don't fit, but once in 2^64
#[doc(hidden)]
pub fn way_mark(joint: InstanceId) -> u128 {
    let own = u64::from(joint.generation) << 32 | u64::from(joint.index);
    let mut mixed = own.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    u128::from(mixed ^ (mixed >> 31)) << 64 | u128::from(own)
}

/// `joint`, a constraint that holds the assemblies of `parts` together, is listed from now on. Where none led out of one of them yet, that one
/// hangs from the other as a leaf ([`Joints::leaf`]): a chain made from either of its ends costs each of its assemblies the same, however
/// long it is by then.
fn hold(state: &mut State, setup: &Setup, joint: InstanceId, parts: [InstanceId; 2]) {
    let free = |state: &State, part: InstanceId| match state.joints.components.get(&part) {
        Some(found) => found.anchored.borrow().is_empty(),
        None => !anchored(state, setup, part),
    };
    let bare = parts.map(|part| !state.joints.leads_out(part));
    let side = if bare == [true, true] { Some(usize::from(!free(state, parts[0]))) } else { bare.iter().position(|&bare| bare) };
    let joints = &mut state.joints;
    joints.pair_constraints.insert(joint);
    for part in parts {
        joints.holding.entry(part).or_default().insert(joint);
        if let Some(found) = joints.components.get(&part)
            && let Some(ways) = found.ways.borrow_mut().as_mut()
        {
            ways.insert(part);
        }
    }
    joints.mark_way(joint, parts);
    // (nothing leads out of an assembly through a constraint between two of its own parts)
    if joints.kept_together(parts) {
        return;
    }
    match side {
        Some(side) => joints.leaf(parts[side], true),
        None => joints.mechanism_changed(parts[0], Reach::Mechanism),
    }
}

/// The WorldRoot an instance is in (its nearest WorldRoot ancestor), from the homes the dom keeps: no walk up the tree, however
/// deep the instance is (world/mod.rs world_root_of).
#[doc(hidden)]
pub fn world_of(state: &State, reflection: &Reflection, setup: &Setup, id: InstanceId) -> Option<InstanceId> {
    super::super::world_root_of(state, reflection, setup.world_root, id)
}

/// Where a joint works from: its WorldRoot, or JointsService (its nearest ancestor of either: the home the dom keeps, dom.rs
/// Dom::home).
#[doc(hidden)]
pub fn joint_home(state: &State, id: InstanceId) -> Option<InstanceId> {
    state.dom.home(id)
}

/// Whether a joint of `kind` at `home` (its WorldRoot or JointsService: [`joint_home`]) can link parts of `world`: one in that world,
/// or a JointInstance in JointsService when the world is the Workspace's own (Studio 0.747, a playing client and its server alike: a
/// Weld, Snap, Glue or Motor6D in JointsService links two parts of the Workspace however they came in, and no two of a WorldModel,
/// one in the Workspace too; a WeldConstraint in JointsService links nothing; tools/parity/probes/assembly_roots.luau).
fn homed_in(state: &State, reflection: &Reflection, setup: &Setup, kind: Kind, home: InstanceId, world: InstanceId) -> bool {
    home == world
        || matches!(kind, Kind::Joint | Kind::Rotate)
            && Some(state.dom.at(home).class) == setup.joints_service
            && setup.workspace.is_some_and(|workspace| reflection.class(state.dom.at(world).class).is_a(workspace))
}

/// The part `joint` links `part` (in `world`) to now, if it does: the joint is a rigid one and not disabled, names `part` and
/// another BasePart in the same world, and is itself in that world or, a JointInstance, in JointsService with the world the
/// Workspace ([`homed_in`]). A few lookups, whatever the depth of the parts and the joint in the tree.
#[doc(hidden)]
pub fn link_in(state: &State, reflection: &Reflection, setup: &Setup, joint: InstanceId, part: InstanceId, world: InstanceId) -> Option<InstanceId> {
    let instance = state.dom.get(joint)?;
    let kind = setup.kind(instance.class);
    if !kind.rigid() || state.dom.boolean(joint, setup.enabled) == Some(false) || kind == Kind::Attached && !kinematic(state, setup, joint) {
        return None;
    }
    let [Some(part0), Some(part1)] = parts_of_kind(state, setup, joint, kind) else { return None };
    let other = if part0 == part {
        part1
    } else if part1 == part {
        part0
    } else {
        return None;
    };
    if other == part || !reflection.class(state.dom.at(other).class).is_a(setup.base_part) {
        return None;
    }
    if world_of(state, reflection, setup, other) != Some(world) {
        return None;
    }
    match joint_home(state, joint) {
        Some(home) if homed_in(state, reflection, setup, kind, home, world) => Some(other),
        _ => None,
    }
}

/// The joints that link `part` to another part now, with that part, in the order its list holds them. The walk takes up the
/// places marked as linking alone ([`relink`]), each checked again ([`link_in`]), so a part's joints that cannot link cost it
/// nothing.
#[doc(hidden)]
pub fn edges(state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> Vec<(InstanceId, InstanceId)> {
    let Some(candidates) = state.joints.by_part.get(&part) else {
        return Vec::new();
    };
    if candidates.linking == 0 {
        return Vec::new();
    }
    // (a part outside every WorldRoot links to nothing)
    let Some(world) = world_of(state, reflection, setup, part) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for joint in candidates.linking() {
        if state.joints.unmade == Some(joint) {
            continue;
        }
        // (marked as linking, it links while the marks are kept: check_index)
        let Some(other) = link_in(state, reflection, setup, joint, part, world) else { continue };
        found.push((joint, other));
    }
    found
}

#[doc(hidden)]
pub fn anchored(state: &State, setup: &Setup, part: InstanceId) -> bool {
    state.dom.boolean(part, setup.anchored) == Some(true)
}

/// The joints that link `part` to another part now, in the order they were indexed under it, each with that part and when it named
/// `part` ([`Indexed::named`]: a later naming, a newer link): what the spatial grid's units are joined by (world/broadphase.rs).
#[doc(hidden)]
pub fn part_links(state: &State, part: InstanceId) -> Vec<(InstanceId, InstanceId, u64)> {
    let joints = &state.joints;
    let Some(list) = joints.by_part.get(&part) else { return Vec::new() };
    if list.linking == 0 {
        return Vec::new();
    }
    list.linking()
        .filter_map(|joint| {
            let entry = joints.indexed.get(&joint)?;
            let [Some(first), Some(second)] = entry.parts else { return None };
            let (other, side) = if first == part { (second, 0) } else { (first, 1) };
            (other != part).then_some((joint, other, entry.named[side]))
        })
        .collect()
}

/// How many joints link `part` to another part now (world/broadphase.rs: the work a search through its links has left)
#[doc(hidden)]
pub fn link_count(state: &State, part: InstanceId) -> usize {
    state.joints.by_part.get(&part).map_or(0, |list| list.linking)
}

/// The root of the assembly `part` is in now, as [`root_part`] works it out but deriving nothing (world/broadphase.rs: which unit of
/// the spatial grid a part belongs to): from its kept component's known roots when it has them, else its tree.
#[doc(hidden)]
pub fn grid_root(state: &mut State, reflection: &Reflection, part: InstanceId) -> InstanceId {
    let Some(setup) = setup_of(state) else { return part };
    if state.joints.created == 0 || anchored(state, &setup, part) {
        return part;
    }
    ensure_scanned(state, reflection, &setup);
    let Some(found) = component(state, reflection, &setup, part) else { return part };
    if let Some(root) = found.single_root().or_else(|| found.kept_root(part)) {
        return root;
    }
    let tree = assemblies_of(state, reflection, &setup, &found, part, None, false);
    tree.of(part).map_or(part, |(assembly, ..)| assembly.nodes[0].part)
}

/// Of two parts, whether `a` comes before `b` as their assembly's root would: an anchored part first, else the better ranked
/// ([`root_rank`]), of equal parts the later made (world/broadphase.rs: the unit holding the root keeps its place when two units
/// join, measured).
#[doc(hidden)]
pub fn root_first(state: &State, reflection: &Reflection, a: InstanceId, b: InstanceId) -> bool {
    let Some(setup) = state.joints.setup.clone() else { return true };
    let (anchored_a, anchored_b) = (anchored(state, &setup, a), anchored(state, &setup, b));
    if anchored_a != anchored_b {
        return anchored_a;
    }
    match root_rank(state, reflection, &setup, a).partial_cmp(&root_rank(state, reflection, &setup, b)) {
        Some(std::cmp::Ordering::Greater) => true,
        Some(std::cmp::Ordering::Less) => false,
        _ => state.dom.at(a).serial >= state.dom.at(b).serial,
    }
}

#[doc(hidden)]
pub fn sibling_order(state: &State, setup: &Setup, part: InstanceId) -> SiblingOrder {
    SiblingOrder {
        priority: root_priority(state, setup, part),
        released: state.joints.by_part.get(&part).map_or(0, |p| p.released),
    }
}

#[doc(hidden)]
pub fn root_priority(state: &State, setup: &Setup, part: InstanceId) -> i64 {
    state.dom.number(part, setup.root_priority).unwrap_or(0.0) as i64
}

/// The root a part would be among unanchored parts: (not Massless, RootPriority, size score). The score is the largest
/// face's area, not rounded, times the seats' and names' weights (measured in Studio 0.746 through AssemblyRootPart: a
/// 4 x 4.0001 face beats a 4 x 4 one, a 1 x 1 HumanoidRootPart ties a face of 10, a Torso one of 5, a Seat one of 20).
#[doc(hidden)]
pub fn root_rank(state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> (bool, i64, f32) {
    let massless = state.dom.boolean(part, setup.massless) == Some(true);
    let priority = root_priority(state, setup, part);
    let (x, y, z) = match state.dom.raw_get(part, setup.size) {
        Some(Value::Vector3(v)) => (v.x, v.y, v.z),
        _ => (0.0, 0.0, 0.0),
    };
    let face = (x * y).max(y * z).max(z * x);
    let instance = state.dom.at(part);
    let multiplier = if setup.seats.iter().any(|&seat| reflection.class(instance.class).is_a(seat)) {
        20.0
    } else if instance.name.as_bytes() == b"HumanoidRootPart" {
        10.0
    } else if instance.name.as_bytes() == b"Torso" {
        5.0
    } else {
        1.0
    };
    (!massless, priority, face * multiplier)
}

/// BasePart.AssemblyRootPart, but for an assembly a constraint holds to another ([`shown_root`]): nil for a part outside a WorldRoot (the Workspace or a WorldModel), an anchored part
/// itself, else the root of the assembly the part is in, as [`assemblies_of`] picks it (measured in a Studio 0.746 playing
/// client: the joints' kind and direction, the parts' names and the order they were parented in do not matter; of equal
/// parts the later made one is the root). Read from the part's kept component: no walk while nothing it depends on changed.
pub fn root_part(state: &mut State, reflection: &Reflection, part: InstanceId) -> Option<InstanceId> {
    let setup = state.joints.setup.clone()?;
    world_of(state, reflection, &setup, part)?;
    if state.joints.created == 0 || anchored(state, &setup, part) {
        return Some(part);
    }
    ensure_scanned(state, reflection, &setup);
    let Some(found) = component(state, reflection, &setup, part) else {
        return Some(part);
    };
    // (one assembly whose root is known, or the assemblies kept through the link changes since the last tree: no tree to work out)
    if let Some(root) = found.single_root().or_else(|| found.kept_root(part)).filter(|_| found.derived.get()) {
        return Some(root);
    }
    let tree = assemblies_of(state, reflection, &setup, &found, part, None, true);
    tree.of(part).map(|(assembly, ..)| assembly.nodes[0].part)
}

/// The joints from the root of `part`'s assembly down its tree to `part`, each with the part it hangs from
#[doc(hidden)]
pub fn path_to(state: &mut State, reflection: &Reflection, part: InstanceId) -> Vec<(InstanceId, InstanceId)> {
    let Some(setup) = setup_of(state) else { return Vec::new() };
    let Some(found) = component(state, reflection, &setup, part) else { return Vec::new() };
    match found.kept_path(part) {
        Some(path) => path,
        None => tree_path(&assemblies_of(state, reflection, &setup, &found, part, None, true), part).unwrap_or_default(),
    }
}

/// Server: whether clients get what joins `part` to the root of its assembly, so that they see it held if that one is anchored
#[doc(hidden)]
pub fn held_on_clients(state: &mut State, reflection: &Reflection, part: InstanceId) -> bool {
    let on_clients = |id: InstanceId| state.dom.at(id).flags & crate::dom::flags::REPLICATED != 0;
    // (as a rule its tree is known, and nothing is allocated)
    if let Some(found) = state.joints.components.get(&part)
        && let Some(tree) = found.tree.borrow().as_ref()
        && let Some((assembly, _, mut at)) = tree.of(part)
    {
        while let Some(edge) = &assembly.nodes[at].parent {
            step();
            at = edge.parent;
            if !on_clients(edge.joint) || !on_clients(assembly.nodes[at].part) { return false; }
        }
        return true;
    }
    path_to(state, reflection, part).iter().all(|&(joint, from)| [joint, from].iter().all(|&id| state.dom.at(id).flags & crate::dom::flags::REPLICATED != 0))
}

/// Whether `part` is Anchored (world/parts.rs).
#[doc(hidden)]
pub fn is_anchored(state: &State, part: InstanceId) -> bool {
    state.joints.setup.as_ref().is_some_and(|setup| anchored(state, setup, part))
}

/// The WorldRoot `id` is in (world/parts.rs): its nearest WorldRoot ancestor.
#[doc(hidden)]
pub fn world_root(state: &State, reflection: &Reflection, id: InstanceId) -> Option<InstanceId> {
    let setup = state.joints.setup.as_ref()?;
    world_of(state, reflection, setup, id)
}

/// The parts linked to `start` now and their links, as a walk from it finds them; None when `start` links to no other part.
#[doc(hidden)]
pub fn walk_component(state: &State, reflection: &Reflection, setup: &Setup, start: InstanceId) -> Option<Component> {
    step();
    let first = edges(state, reflection, setup, start);
    if first.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(first.len() + 1);
    parts.push(start);
    let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
    seen.insert(start);
    for &(_, other) in &first {
        if seen.insert(other) {
            parts.push(other);
        }
    }
    let mut links: FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>> = FxHashMap::default();
    links.insert(start, first);
    let mut index = 1;
    while index < parts.len() {
        step();
        let part = parts[index];
        let found = edges(state, reflection, setup, part);
        for &(_, other) in &found {
            if seen.insert(other) {
                parts.push(other);
            }
        }
        links.insert(part, found);
        index += 1;
    }
    let anchored_parts = parts.iter().copied().filter(|&part| anchored(state, setup, part)).collect();
    Some(Component::new(links, anchored_parts))
}

/// The component of `part`, the index readied ([`ensure_scanned`]): the one kept for it, else found by a walk from it and kept
/// for each of its parts. None when it links to no other part.
#[doc(hidden)]
pub fn component(state: &mut State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> Option<Rc<Component>> {
    if !state.joints.components.is_empty()
        && let Some(found) = state.joints.components.get(&part)
    {
        return Some(found.clone());
    }
    if state.joints.by_part.get(&part).is_none_or(|list| list.linking == 0) {
        return None;
    }
    let found = Rc::new(walk_component(state, reflection, setup, part)?);
    keep(state, &found);
    Some(found)
}

/// The bodies with an owner among the parts joints link `part` to, over any number of others, itself included: those of its assembly and
/// maybe more. Works out no tree. Takes the parts it goes through from `left`; false, with none gone through, when they are more.
#[doc(hidden)]
pub fn owned_linked(state: &mut State, reflection: &Reflection, part: InstanceId, left: &mut usize, into: &mut Vec<InstanceId>) -> bool {
    let found = setup_of(state).and_then(|setup| {
        ensure_scanned(state, reflection, &setup);
        component(state, reflection, &setup, part)
    });
    let links = found.as_ref().map(|found| found.links.borrow());
    let Some(rest) = left.checked_sub(links.as_ref().map_or(1, |links| links.len())) else { return false };
    *left = rest;
    match links {
        Some(links) => into.extend(links.keys().inspect(|_| step()).filter(|&&part| state.ownership.is_owned(part))),
        None => {
            step();
            into.extend(state.ownership.is_owned(part).then_some(part));
        }
    }
    true
}

/// The mark of the joint that the `listed`th change of the parts' lists took up: 64 random looking bits (SplitMix64), no two alike
fn mark_of(listed: u64) -> u64 {
    let mixed = listed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mixed = (mixed ^ mixed >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ mixed >> 31
}

/// Each part's share of [`Beyond::mark`], from the joints in the parts' lists
#[doc(hidden)]
pub fn marks_now(joints: &Joints) -> FxHashMap<InstanceId, u64> {
    let mut marks: FxHashMap<InstanceId, u64> = FxHashMap::default();
    for (joint, &[(a, _), (b, _)]) in &joints.listed_parts {
        step();
        if a == b { continue; }
        let mark = mark_of(joints.listed_stamps[joint].stamp);
        for part in [a, b] { *marks.entry(part).or_default() ^= mark; }
    }
    marks.retain(|_, mark| *mark != 0);
    marks
}

/// Runs `look` on [`Beyond`] of all that joints link `part` to, and how many of these are anchored. Goes through no part, but for the first
/// time anything asks for such a component.
fn beyond<T>(state: &mut State, reflection: &Reflection, part: InstanceId, look: impl FnOnce(&mut Beyond, usize) -> T) -> T {
    let found = setup_of(state).and_then(|setup| {
        ensure_scanned(state, reflection, &setup);
        component(state, reflection, &setup, part)
    });
    step();
    if state.joints.marks.is_none() { state.joints.marks = Some(marks_now(&state.joints)); }
    let Some(found) = found else {
        return look(&mut state.joints.beyond_of([part].iter()).unwrap_or_default(), usize::from(is_anchored(state, part)));
    };
    let mut kept = found.beyond.borrow_mut();
    let kept = kept.get_or_insert_with(|| state.joints.beyond_of(found.links.borrow().keys()).unwrap_or_default());
    look(kept, found.anchored.borrow().len())
}

/// Whether the mechanism of a held `part` has more than its own assembly: joints and constraints lead to a part of another one. (Each anchored
/// part is the root of an assembly.)
#[doc(hidden)]
pub fn in_mechanism(state: &mut State, reflection: &Reflection, part: InstanceId) -> bool {
    beyond(state, reflection, part, |beyond, anchored| anchored > 1 || beyond.mark != 0)
}

/// The bodies that kept their set owner in what joints link the held `part` to ([`Joints::keepers`]), if their mechanism has no other assembly
/// any more. They are in the same one. They are none of these any more then.
#[doc(hidden)]
pub fn keepers_alone(state: &mut State, reflection: &Reflection, part: InstanceId, into: &mut Vec<InstanceId>) {
    if state.joints.keepers.is_empty() { return; }
    let from = into.len();
    beyond(state, reflection, part, |beyond, anchored| {
        if anchored <= 1 && beyond.mark == 0 { into.extend(beyond.keepers.drain().inspect(|_| step())); }
    });
    for part in &into[from..] { state.joints.keepers.remove(part); }
}

/// The bodies with an owner that a change at `part` can hold or let go of: of the part and those joints link to it over loose ones, up to the
/// anchored ones they hang on. What else hangs on such a one stays held by it as it was, so an anchored `part` is gone past only if the change
/// is its own (`through`). `seen` has the parts gone through so far, at most `left` of them; false, when they are more.
#[doc(hidden)]
pub fn owned_around(state: &mut State, reflection: &Reflection, part: InstanceId, through: bool, seen: &mut FxHashSet<InstanceId>, left: usize, into: &mut Vec<InstanceId>) -> bool {
    let setup = setup_of(state);
    let found = setup.as_ref().and_then(|setup| {
        ensure_scanned(state, reflection, setup);
        component(state, reflection, setup, part)
    });
    let links = found.as_ref().map(|found| found.links.borrow());
    let mut next = Vec::new();
    let mut take = |next: &mut Vec<InstanceId>, part, through| {
        let new = seen.insert(part);
        if new {
            step();
            into.extend(state.ownership.is_owned(part).then_some(part));
        }
        if through || new && !is_anchored(state, part) { next.push(part); }
        seen.len() <= left
    };
    if !take(&mut next, part, through) { return false; }
    while let Some(part) = next.pop() {
        for &(_, other) in links.as_ref().and_then(|links| links.get(&part)).map(Vec::as_slice).unwrap_or_default() {
            if !take(&mut next, other, false) { return false; }
        }
    }
    true
}

/// Keeps `found` for each of its parts.
fn keep(state: &mut State, found: &Rc<Component>) {
    if !keeping() {
        return;
    }
    for part in found.parts() {
        state.joints.components.insert(part, found.clone());
    }
}

/// A component's parts in the order a walk from `start` (one of them) finds them: its links, in their order, from `start`.
#[doc(hidden)]
pub fn order_from(found: &Component, start: InstanceId) -> Vec<InstanceId> {
    let links = found.links.borrow();
    let mut order = vec![start];
    let mut seen: FxHashSet<InstanceId> = FxHashSet::default();
    seen.insert(start);
    let mut index = 0;
    while index < order.len() {
        step();
        for &(_, other) in links.get(&order[index]).map(Vec::as_slice).unwrap_or_default() {
            if seen.insert(other) {
                order.push(other);
            }
        }
        index += 1;
    }
    order
}

/// The assemblies of a component (several when more than one part is anchored), as a walk from `start` finds them, kept with it.
/// Each anchored part roots an assembly of its own. Each assembly's tree is a walk from its root over the joints that [`spare_links`]
/// leaves it: one way from the root to each part.
/// `derive`: a WeldConstraint among its links that never took its parts' relative CFrame takes it first (as every walk that settles
/// parts or reads a root does; one that only counts parts leaves it, and keeps nothing while one waits). `flipped`: a part whose
/// Anchored is read the other way (an Anchored write's assemblies as they were), kept for no one; nor are those of a component
/// where a part's root score is NaN, whose root the order the parts are looked at in picks.
#[doc(hidden)]
pub fn assemblies_of(state: &mut State, reflection: &Reflection, setup: &Setup, found: &Component, start: InstanceId, flipped: Option<InstanceId>, derive: bool) -> Rc<Assemblies> {
    if let (None, Some(tree)) = (flipped, found.tree.borrow().as_ref()) {
        return tree.clone();
    }
    let mut keep = flipped.is_none();

    // A WeldConstraint that never took its parts' relative CFrame takes it now
    let welds: FxHashSet<InstanceId> = found
        .links
        .borrow()
        .values()
        .flatten()
        .map(|&(joint, _)| joint)
        .filter(|&joint| setup.kind(state.dom.at(joint).class) == Kind::WeldConstraint && !weld_valid(state, setup, joint))
        .collect();
    if derive || welds.is_empty() {
        found.derived.set(true);
    } else {
        keep = false;
    }

    // Roots: the anchored parts, else the best ranked one
    let serial = |state: &State, part: InstanceId| state.dom.at(part).serial;
    let is_anchored = |state: &State, part: InstanceId| anchored(state, setup, part) != (flipped == Some(part));
    let parts = found.parts();
    let mut roots: Vec<InstanceId> = parts.iter().copied().filter(|&part| is_anchored(state, part)).collect();
    crate::sort::by_key(&mut roots, |&part| serial(state, part));
    let mut ranked = None;
    if roots.is_empty() {
        // (of ranks that compare, the best is the same in any order; a NaN score is looked at in the walk's order from `start`)
        let nan = parts.iter().any(|&part| root_rank(state, reflection, setup, part).2.is_nan());
        let order: Vec<InstanceId> = if nan {
            keep = false;
            order_from(found, start)
        } else {
            Vec::new()
        };
        let candidates: &[InstanceId] = if nan { &order } else { &parts };
        let mut best = candidates[0];
        let mut best_rank = root_rank(state, reflection, setup, best);
        for &part in &candidates[1..] {
            let rank = root_rank(state, reflection, setup, part);
            let better = rank.0 != best_rank.0 && rank.0
                || rank.0 == best_rank.0 && (rank.1 > best_rank.1 || rank.1 == best_rank.1 && (rank.2 > best_rank.2 || rank.2 == best_rank.2 && serial(state, part) > serial(state, best)));
            if better {
                best = part;
                best_rank = rank;
            }
        }
        roots.push(best);
        ranked = Some(best);
    }

    // Each root's tree, a walk from it over the joints that hold it together
    let links = found.links.borrow();
    let spare = spare_links(state, reflection, setup, &links, &roots);
    let mut list: Vec<Assembly> = Vec::with_capacity(roots.len());
    let mut place: FxHashMap<InstanceId, (u32, u32)> = FxHashMap::default();
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    for root in roots {
        place.insert(root, (list.len() as u32, 0));
        queue.push_back((list.len(), 0));
        list.push(Assembly { nodes: vec![Node { part: root, parent: None }] });
    }
    while let Some((assembly, node)) = queue.pop_front() {
        step();
        let part = list[assembly].nodes[node].part;
        for &(joint, other) in links.get(&part).map(Vec::as_slice).unwrap_or_default() {
            if spare.contains(&joint) {
                continue;
            }
            if let std::collections::hash_map::Entry::Vacant(entry) = place.entry(other) {
                let index = list[assembly].nodes.len();
                entry.insert((assembly as u32, index as u32));
                queue.push_back((assembly, index));
                let edge = edge_of(state, reflection, setup, node, part, joint);
                list[assembly].nodes.push(Node { part: other, parent: Some(edge) });
            }
        }
    }
    // (each joint between two assemblies, counted on both sides)
    let mut across = vec![0u32; list.len()];
    for (part, links) in links.iter() {
        let Some(&(assembly, _)) = place.get(part) else { continue };
        across[assembly as usize] += links.iter().filter(|(_, other)| place.get(other).map(|&(at, _)| at) != Some(assembly)).count() as u32;
    }
    if derive && !welds.is_empty() {
        derive_welds(state, reflection, setup, &list, welds, &FxHashMap::default());
    }
    let tree = Rc::new(Assemblies { list, place, across, down: RefCell::default() });
    if keep {
        *found.tree.borrow_mut() = Some(tree.clone());
        *found.roots.borrow_mut() = None;
        if ranked.is_some() {
            found.best.set(ranked);
        }
    }
    tree
}

/// The joints of a component (`links`, its anchored parts or its one root `roots`) that its assemblies' trees leave out, so that one way
/// leads to each part from one root. A client takes the joints one at a time and leaves out each that links two parts already joined,
/// anchored parts being joined to begin with ([`turn`] gives the order). So of joints that disagree on where a part stands the one it
/// hangs by places it, a part welded to several anchored parts hangs from one of them, a free piece between two hangs whole from one end,
/// and two free parts bridging the same two anchored parts can hang one from each. JointInstance.Active and GetConnectedParts read the
/// same tree (world/parts.rs assembly_tree). Roblox, client and server alike: tools/parity/probes/assembly_roots.luau,
/// rigid_constraints.luau, weld_parallel.luau, weld_rings.luau, weld_rings_ranks.luau, weld_writes_order.luau.
#[doc(hidden)]
pub fn spare_links(state: &State, reflection: &Reflection, setup: &Setup, links: &FxHashMap<InstanceId, Vec<(InstanceId, InstanceId)>>, roots: &[InstanceId]) -> FxHashSet<InstanceId> {
    // (each joint stands at both its parts: one fewer than the parts, and they are a tree as they are)
    if roots.len() <= 1 && links.values().map(Vec::len).sum::<usize>() / 2 < links.len() {
        return FxHashSet::default();
    }
    let index: FxHashMap<InstanceId, usize> = links.keys().enumerate().map(|(at, &part)| (part, at)).collect();
    let mut parent: Vec<usize> = (0..index.len()).collect();
    fn find(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    let mut held = roots.iter().filter_map(|root| index.get(root).copied());
    if let Some(first) = held.next() {
        for root in held {
            parent[root] = first;
        }
    }
    let ranks: Vec<Standing> = links.keys().map(|&part| standing(state, reflection, setup, part)).collect();
    // (each joint once, from its side of the lower id)
    let mut order: Vec<(Turn, InstanceId, InstanceId, InstanceId)> = links
        .iter()
        .flat_map(|(&part, list)| list.iter().filter(move |&&(_, other)| part < other).map(move |&(joint, other)| (joint, part, other)))
        .map(|(joint, part, other)| (turn(state, setup, joint, touches(ranks[index[&part]], ranks[index[&other]])), joint, part, other))
        .collect();
    order.sort_unstable_by_key(|&(turn, joint, ..)| (turn, joint));
    let mut spare = FxHashSet::default();
    for (_, joint, a, b) in order {
        let (a, b) = (find(&mut parent, index[&a]), find(&mut parent, index[&b]));
        if a == b {
            spare.insert(joint);
        } else {
            parent[b] = a;
        }
    }
    spare
}

/// How a part stands among others as a root, for [`turn`]: [`root_rank`], its score by its bits (areas are never negative; a NaN last).
/// Of a joint: whether either of its parts is not Massless, the higher RootPriority and the higher score, of either part each ([`touches`]).
#[doc(hidden)]
pub type Standing = (bool, i64, u32);

#[doc(hidden)]
pub fn touches(a: Standing, b: Standing) -> Standing {
    (a.0 || b.0, a.1.max(b.1), a.2.max(b.2))
}

/// A joint's place in the order [`spare_links`] takes them in, the first first.
#[doc(hidden)]
pub type Turn = (u8, std::cmp::Reverse<Standing>, std::cmp::Reverse<u32>);

/// `joint`'s place in the order a client takes joints in: a Weld, ManualWeld, Snap, Glue or ManualGlue before any RigidConstraint, a
/// RigidConstraint before any WeldConstraint, a WeldConstraint before any Motor, a Motor before any Motor6D, a Motor6D before any
/// AnimationConstraint; of one kind one with both parts Massless last, then the one that touches the higher RootPriority first, then the
/// one that touches the larger score as a root (`touches`: [`touches`]; anchored or not), then the later made (the order they were made
/// in, not put in or switched on in: a weld made before another and parented after it comes after it, and a clone's joints come in the
/// order the clone made them). The places, roots and Active joints of weld_rings.luau's 576 states of 96 graphs gave it, and
/// weld_rings_ranks.luau's 160 graphs held to it.
#[doc(hidden)]
pub fn turn(state: &State, setup: &Setup, joint: InstanceId, touches: Standing) -> Turn {
    let instance = state.dom.at(joint);
    (setup.union_rank(instance.class), std::cmp::Reverse(touches), std::cmp::Reverse(instance.serial))
}

#[doc(hidden)]
pub fn standing(state: &State, reflection: &Reflection, setup: &Setup, part: InstanceId) -> Standing {
    let (heavy, priority, score) = root_rank(state, reflection, setup, part);
    (heavy, priority, if score > 0.0 { score.to_bits() } else { 0 })
}

/// Builds a cached assembly tree edge from `parent_part` across `joint`.
fn edge_of(state: &State, reflection: &Reflection, setup: &Setup, parent: usize, parent_part: InstanceId, joint: InstanceId) -> Edge {
    let class = state.dom.at(joint).class;
    let kind = match setup.kind(class) {
        Kind::WeldConstraint => EdgeKind::WeldConstraint,
        Kind::Attached => EdgeKind::Attached,
        _ => {
            let info = reflection.class(class);
            if setup.motor6d.is_some_and(|m| info.is_a(m)) {
                EdgeKind::Motor6D
            } else if setup.motor.is_some_and(|m| info.is_a(m)) {
                EdgeKind::LegacyMotor
            } else {
                EdgeKind::RigidJoint
            }
        }
    };
    let forward = if kind == EdgeKind::Attached {
        attached_parts(state, setup, joint)[0] == Some(parent_part)
    } else {
        reference(state, joint, setup.part0) == Some(parent_part)
    };
    Edge { parent, joint, kind, forward, cache: Cell::new(EdgeCache::Empty) }
}

/// The parts of the assembly `part` is in, in `found`: its root first, each after its parent, as [`assemblies_of`]' tree holds them,
/// kept for each of them.
#[doc(hidden)]
pub fn members(state: &mut State, reflection: &Reflection, setup: &Setup, found: &Component, part: InstanceId) -> Rc<[InstanceId]> {
    if let Some(list) = found.memo.borrow().members.get(&part) {
        return list.clone();
    }
    let tree = assemblies_of(state, reflection, setup, found, part, None, false);
    let list: Rc<[InstanceId]> = match tree.of(part) {
        Some((assembly, ..)) => assembly.nodes.iter().map(|node| node.part).collect(),
        None => Rc::from([part]),
    };
    let mut memo = found.memo.borrow_mut();
    for &other in list.iter() {
        memo.members.insert(other, list.clone());
    }
    list
}

/// The parts of the assembly `part` is in, its root first, each after its parent ([`members`]); the part alone when it links to no
/// other.
pub fn assembly_parts(state: &mut State, reflection: &Reflection, part: InstanceId) -> Rc<[InstanceId]> {
    let Some(setup) = setup_of(state) else { return Rc::from([part]) };
    ensure_scanned(state, reflection, &setup);
    match component(state, reflection, &setup, part) {
        Some(found) => members(state, reflection, &setup, &found, part),
        None => Rc::from([part]),
    }
}

/// Each subtree passes its centre through its parent joint, so where the parts were last placed, a float step off or not, counts for
/// nothing but the root's (Studio 0.751, a play test's server: tools/parity/probes/studio_assembly_centres.luau, the masses, centres
/// and inertia of 70 assemblies of one to five blocks). The world velocity offset starts at the root part's own centre of mass.
#[doc(hidden)]
pub fn centre_from_joint_frames(
    state: &State, setup: &Setup, assembly: &Assembly, member: impl FnMut(glam::Vec3, f32),
) -> (f32, glam::Vec3, glam::Vec3) {
    let (mass, centre, offset) = local_centre(state, setup, assembly, member);
    let root = cframe_of(state, setup, assembly.nodes[0].part);
    (mass, root.transform_point3(centre), root.transform_vector3(offset))
}

/// The same reduction before the root takes its centre into world space.
#[doc(hidden)]
pub fn local_centre(
    state: &State, setup: &Setup, assembly: &Assembly, mut member: impl FnMut(glam::Vec3, f32),
) -> (f32, glam::Vec3, glam::Vec3) {
    let mut compound = state.joints.compound.borrow_mut();
    compound.clear();
    for (index, node) in assembly.nodes.iter().enumerate() {
        step();
        let own = super::super::gravity::part_local_point(state, node.part);
        let mass = counted(own, index == 0);
        compound.push(node.parent_frame(state, setup), own.0, mass, sibling_order(state, setup, node.part));
        member(own.0, mass);
    }
    compound.reduce()
}

/// Works out again the stale centres of mass of `found` read since its last move, up to [`REFRESHED_CENTRES`] of them, from the
/// masses kept and where the parts are now: as [`assembly_body`] would at the next read, to the bit, so that read costs a lookup.
/// The others are worked out when read.
#[doc(hidden)]
pub fn refresh_centres(state: &State, setup: &Setup, found: &Component) {
    let mut memo = found.memo.borrow_mut();
    let Memo { members, mass, centre, masses, placed, reads, centred, .. } = &mut *memo;
    if *centred {
        reads.clear();
        return;
    }
    if reads.is_empty() {
        return;
    }
    let mut left = REFRESHED_CENTRES;
    let mut points_buf: Vec<(glam::Vec3, f32)> = Vec::new();
    for part in std::mem::take(reads) {
        let Some(entry) = centre.get_mut(&part) else { continue };
        if !std::mem::replace(&mut entry.read, false) || entry.placed == *placed || left == 0 {
            continue;
        }
        let (Some(order), Some(&total)) = (members.get(&part), mass.get(&part)) else { continue };
        if order.len() > 1 {
            let tree = found.tree.borrow();
            let Some((assembly, ..)) = tree.as_ref().and_then(|tree| tree.of(part)) else { continue };
            let (_, at, offset) = centre_from_joint_frames(state, setup, assembly, |_, _| {});
            entry.at = at;
            entry.offset = offset;
            entry.placed = *placed;
            left -= 1;
            continue;
        }
        points_buf.clear();
        let mut all_present = true;
        for other in order.iter() {
            let Some(&own) = masses.get(other) else {
                all_present = false;
                break;
            };
            points_buf.push((glam::Vec3::from(cframe_of(state, setup, *other).translation), own));
        }
        if !all_present {
            continue;
        }
        let (again, offset) = mass_centre(state, points_buf.iter().copied());
        debug_assert!(total.is_infinite() || again.to_bits() == total.to_bits(), "a refreshed mass is the kept one");
        entry.at = points_buf[0].0 + offset;
        entry.offset = offset;
        entry.placed = *placed;
        left -= 1;
    }
}

/// Bulk notification after physics published `cframe_changed_count` CFrame writes for the rigid assembly
/// containing `part` (with `first_changed` being the first part whose CFrame changed): replaces N
/// per-part `joints::stored(..., CFrame)` calls and a [`refresh_centres`] with a single `components` lookup.
#[doc(hidden)]
pub fn published_assembly(state: &mut State, part: InstanceId, first_changed: InstanceId, cframe_changed_count: u32) {
    let Some(found) = state.joints.components.get(&part).cloned() else { return };
    if cframe_changed_count > 0 && state.joints.placing == 0 {
        {
            let mut memo = found.memo.borrow_mut();
            memo.placed = memo.placed.wrapping_add(u64::from(cframe_changed_count));
        }
        if cframe_changed_count == 1 {
            state.joints.unsettled = found.settled.replace(false).then_some(first_changed);
        } else {
            found.settled.set(false);
            state.joints.unsettled = None;
        }
    }
    if !found.memo.borrow().reads.is_empty()
        && let Some(setup) = state.joints.setup.clone()
    {
        refresh_centres(state, &setup, &found);
    }
}

/// A property of `id` was stored (instance.rs store: every write, signalled or not): its kept component forgets what the value
/// fed ([`watch`]): a move makes the centres of mass stale and, but for the assembly code's own placing, leaves the component not
/// known to be settled; a mass input forgets the masses with them; an Anchored write forgets the assemblies' parts and masses (a
/// mass reads inf with an anchored part), sets the assemblies aside for the write's price ([`reanchored`]) and counts the part as
/// anchored or not; a root rank's input forgets its assemblies and their roots, and keeps the links.
#[inline]
pub fn stored(state: &mut State, id: InstanceId, name: NameId, old: Option<&Value>) {
    let what = state.joints.watch.get(name as usize).copied().unwrap_or(0);
    if what == 0 {
        return;
    }
    if what == watch::ANCHORED && state.mesh_collision.is_some()
        && let Some(part) = state.joints.by_part.get_mut(&id)
    {
        if state.dom.boolean(id, name) == Some(true) {
            part.released = 0;
        } else if matches!(old, Some(Value::Bool(true))) {
            state.joints.release_sequence += 1;
            part.released = state.joints.release_sequence;
        }
    }
    part_input(state, id, what);
}

/// ApplyMesh can replace an assembly member's mass without changing its Size or any visible property.
#[doc(hidden)]
pub fn mass_changed(state: &mut State, id: InstanceId) {
    part_input(state, id, watch::MASS);
}

fn part_input(state: &mut State, id: InstanceId, what: u8) {
    let State { joints, dom, .. } = state;
    // (a place that is written is the part's own; a batch's writes: end_batch)
    if what == watch::PLACE && joints.placing == 0 && joints.batch == 0 && !joints.unread.is_empty() {
        joints.unread.take(id);
    }
    if what == watch::C01 {
        joints.c01_version = joints.c01_version.wrapping_add(1);
        return;
    }
    if what == watch::ROOTS || what == watch::ANCHORED {
        joints.unread.assembly_changed(id);
        // (everything has a Name, and a GuiObject a Size)
        if joints.setup.as_ref().is_some_and(|setup| setup.is_part_class(dom.at(id).class)) {
            joints.rank_changes += 1;
            // (with several anchored parts, the joints that link the others to one or another go by the ranks too)
            if joints.only_way(id).is_some() {
                joints.keep_held(id, None);
                joints.leaf(id, false);
            } else if joints.is_held(id) {
                joints.mechanism_changed(id, Reach::Component);
            }
        }
    }
    // (a part's mass or rank changes its assembly's centre or root: its motion is read again, gravity::assemblies_changed)
    if joints.regroups() && (what == watch::MASS || what == watch::ROOTS) {
        joints.regrouped.push(id);
    }
    if what == watch::ROOTS {
        joints.rank_anchored = joints.components.get(&id).map(|found| found.anchored.borrow().len());
    }
    if joints.components.is_empty() {
        return;
    }
    if what == watch::PLACE {
        if joints.placing > 0 && joints.placing_skip_part == Some(id) {
            return;
        }
        let Some(found) = joints.components.get(&id) else { return };
        let mut memo = found.memo.borrow_mut();
        memo.placed = memo.placed.wrapping_add(1);
        if joints.placing == 0 {
            joints.unsettled = found.settled.replace(false).then_some(id);
        }
        return;
    }
    match what {
        watch::MASS => {
            let Some(found) = joints.components.get(&id) else { return };
            let mut memo = found.memo.borrow_mut();
            memo.mass.clear();
            memo.centre.clear();
            memo.reads.clear();
            memo.masses.clear();
            memo.bodies.clear();
        }
        watch::ANCHORED => {
            let Some(found) = joints.components.get(&id) else { return };
            // (the assemblies change, and with them the masses: inf with an anchored part, a Massless part's as a root's)
            {
                let mut memo = found.memo.borrow_mut();
                memo.members.clear();
                memo.mass.clear();
                memo.centre.clear();
                memo.reads.clear();
                memo.masses.clear();
            }
            let tree = found.tree.borrow_mut().take();
            *found.roots.borrow_mut() = None;
            // (one that no constraint holds keeps its own root as its mechanism's best part)
            found.held.set(None);
            let settled = found.settled.replace(false);
            found.owners_due.set(true);
            if joints.setup.as_ref().is_some_and(|setup| dom.boolean(id, setup.anchored) == Some(true)) {
                found.anchored.borrow_mut().insert(id);
            } else {
                found.anchored.borrow_mut().remove(&id);
            }
            joints.before_anchor = Some((id, tree, settled));
        }
        _ => {
            let Some(found) = joints.components.get(&id) else {
                joints.before_rank = None;
                return;
            };
            // (with a part anchored, that one stays the root whatever the ranks)
            joints.before_rank = found.best.get().filter(|_| found.anchored.borrow().is_empty()).map(|root| (id, root));
            // (its joints link the same parts, whatever their ranks)
            found.reranked();
            joints.unsettled = None;
        }
    }
}

#[doc(hidden)]
pub fn weld_valid(state: &State, setup: &Setup, weld: InstanceId) -> bool {
    state.dom.number(weld, setup.weld_state).is_some_and(|value| (value as i64) & 2 != 0)
}

/// Take the offsets of the WeldConstraints that just joined or were switched back on.
#[doc(hidden)]
pub fn derive_welds(state: &mut State, reflection: &Reflection, setup: &Setup, list: &[Assembly], mut welds: FxHashSet<InstanceId>,
    detached: &FxHashMap<InstanceId, Affine3A>) {
    // Each new WeldConstraint reads where the preceding one has placed its parent,
    // including the last digits of the product (weld_writes_steps.luau).
    let mut placed = FxHashMap::default();
    for assembly in list {
        for node in &assembly.nodes {
            let Some(edge) = &node.parent else { continue };
            if edge.kind != EdgeKind::WeldConstraint || !welds.remove(&edge.joint) {
                continue;
            }
            let parent = assembly.nodes[edge.parent].part;
            let start = placed.get(&parent).copied().unwrap_or_else(|| cframe_of(state, setup, parent));
            let end = detached.get(&node.part).copied().unwrap_or_else(|| cframe_of(state, setup, node.part));
            let offset = if edge.forward { inverse(&start) * end } else { inverse(&end) * start };
            store_weld(state, reflection, setup, edge.joint, [parent, node.part], offset);
            placed.insert(node.part, start * across_edge(state, setup, edge));
        }
    }
    // Links outside the tree also keep an offset for when they take hold.
    for weld in welds {
        derive_weld(state, reflection, setup, weld);
    }
}

/// A WeldConstraint takes its parts' relative CFrame (CFrame0 = Part0:ToObjectSpace(Part1.CFrame),
/// and State 3, or 2 while disabled: Studio's files hold State 3 with that CFrame0, and State 1
/// (enabled, no offset yet) with the identity).
#[doc(hidden)]
pub fn derive_weld(state: &mut State, reflection: &Reflection, setup: &Setup, weld: InstanceId) {
    let [Some(part0), Some(part1)] = parts_of(state, setup, weld) else { return };
    let offset = inverse(&cframe_of(state, setup, part0)) * cframe_of(state, setup, part1);
    store_weld(state, reflection, setup, weld, [part0, part1], offset);
}

fn store_weld(state: &mut State, reflection: &Reflection, setup: &Setup, weld: InstanceId, parts: [InstanceId; 2], offset: Affine3A) {
    for part in parts {
        state.joints.unread.take(part);
    }
    let enabled = state.dom.boolean(weld, setup.enabled) != Some(false);
    if core::raw_set_silent(state, reflection, weld, setup.cframe0, frame::cframe_value(&offset)) {
        crate::loopback::replicate::tell(state, weld, setup.cframe0, true);
    }
    core::raw_set_silent(state, reflection, weld, setup.weld_state, Value::Number(if enabled { 3.0 } else { 2.0 }));
}

/// Cached fast path for [`across`] along an [`Assembly`] tree edge: reuses pre-resolved joint kind, direction and
/// `(c0, inverse(c1))` while `c01_version`, `direct_version` and (for `Attached`) attachment versions stay unchanged.
#[inline]
#[doc(hidden)]
pub fn across_edge(state: &State, setup: &Setup, edge: &Edge) -> Affine3A {
    match edge.kind {
        EdgeKind::WeldConstraint => {
            let forward = frame::affine_of(state.dom.raw_get(edge.joint, setup.cframe0));
            in_kinds::joint_offset(if edge.forward { forward } else { inverse(&forward) })
        }
        EdgeKind::Attached => {
            let c01_ver = state.joints.c01_version;
            let direct_ver = state.dom.direct_version;
            // (a RigidConstraint from its Part1's side: [`backward`], its two frames swapped in the cache)
            let swapped = !edge.forward && is_rigid_constraint(state, setup, edge.joint);
            let (c0, inv_c1) = match edge.cache.get() {
                // (kept only while each attachment hangs straight from its part: a Bone's frame, or one under a Bone, moves with
                // writes to the chain above it, which no version here sees)
                EdgeCache::Attached { att0, att1, c01_ver: cv, direct_ver: dv, c0, inv_c1 }
                    if cv == c01_ver
                        && dv == direct_ver
                        && att0.is_none_or(|(id, ver)| state.dom.get(id).is_some_and(|i| i.version == ver) && hangs_straight(state, setup, id))
                        && att1.is_none_or(|(id, ver)| state.dom.get(id).is_some_and(|i| i.version == ver) && hangs_straight(state, setup, id)) =>
                {
                    (c0, inv_c1)
                }
                _ => {
                    let atts = attachments(state, setup, edge.joint);
                    let c0 = atts[0].map_or(Affine3A::IDENTITY, |a| hung(state, setup, a));
                    let c1 = atts[1].map_or(Affine3A::IDENTITY, |a| hung(state, setup, a));
                    let (c0, c1) = if swapped { (c1, c0) } else { (c0, c1) };
                    let inv_c1 = inverse(&c1);
                    let stamp = |a: Option<InstanceId>| a.map(|id| (id, state.dom.at(id).version));
                    if atts.iter().flatten().all(|&a| hangs_straight(state, setup, a)) {
                        edge.cache.set(EdgeCache::Attached {
                            att0: stamp(atts[0]),
                            att1: stamp(atts[1]),
                            c01_ver,
                            direct_ver,
                            c0,
                            inv_c1,
                        });
                    }
                    (c0, inv_c1)
                }
            };
            if swapped {
                return c0 * inv_c1;
            }
            let transform = applied_transform(state, setup, edge.joint);
            let forward = c0 * transform * inv_c1;
            if edge.forward { forward } else { inverse(&forward) }
        }
        EdgeKind::Motor6D | EdgeKind::LegacyMotor | EdgeKind::RigidJoint => {
            let c01_ver = state.joints.c01_version;
            let direct_ver = state.dom.direct_version;
            // (a Weld's kind from its Part1's side: [`backward`], C0 and C1 swapped in the cache)
            let swapped = !edge.forward && matches!(edge.kind, EdgeKind::RigidJoint | EdgeKind::Motor6D);
            let (c0, inv_c1) = match edge.cache.get() {
                EdgeCache::Joint { c0, inv_c1, c01_ver: cv, direct_ver: dv }
                    if cv == c01_ver && dv == direct_ver =>
                {
                    (c0, inv_c1)
                }
                _ => {
                    let joint = state.dom.at(edge.joint);
                    let c0 = frame::affine_of(state.dom.raw_get_of(joint, setup.c0));
                    let c1 = frame::affine_of(state.dom.raw_get_of(joint, setup.c1));
                    let (c0, c1) = if swapped { (c1, c0) } else { (c0, c1) };
                    let inv_c1 = inverse(&c1);
                    edge.cache.set(EdgeCache::Joint { c0, inv_c1, c01_ver, direct_ver });
                    (c0, inv_c1)
                }
            };
            match edge.kind {
                EdgeKind::Motor6D => {
                    let transform = motor_pose(state, setup, edge.joint);
                    let transform = if edge.forward { transform } else { inverse(&transform) };
                    if !state.joints.is_transformed(edge.joint)
                        && let Some(angle) = setup.current_angle.and_then(|name| state.dom.number(edge.joint, name)).map(|v| v as f32)
                    {
                        state.joints.turns(edge.joint, angle != 0.0);
                        if angle != 0.0 {
                            return c0 * turn_z(angle) * transform * inv_c1;
                        }
                    }
                    c0 * transform * inv_c1
                }
                EdgeKind::LegacyMotor => {
                    let angle = setup
                        .current_angle
                        .and_then(|name| state.dom.number(edge.joint, name))
                        .map(|v| v as f32)
                        .filter(|&a| a != 0.0);
                    state.joints.turns(edge.joint, angle.is_some());
                    match angle {
                        Some(angle) if !edge.forward => inverse(&(c0 * turn_z(-angle) * Affine3A::IDENTITY * inv_c1)),
                        Some(angle) => c0 * turn_z(angle) * Affine3A::IDENTITY * inv_c1,
                        None => {
                            let forward = c0 * Affine3A::IDENTITY * inv_c1;
                            if edge.forward { forward } else { inverse(&forward) }
                        }
                    }
                }
                EdgeKind::RigidJoint => c0 * Affine3A::IDENTITY * inv_c1,
                _ => unreachable!(),
            }
        }
    }
}

/// What a clone of an instance of `class` leaves out: a Motor's CurrentAngle, which reads 0 on the copy (Studio 0.751,
/// tools/parity/probes/motor_goal_writes.luau).
#[doc(hidden)]
pub fn unsaved_angle(state: &State, reflection: &Reflection, class: ClassId) -> Option<NameId> {
    let setup = state.joints.setup.as_ref()?;
    setup.motor.is_some_and(|motor| reflection.class(class).is_a(motor)).then_some(setup.current_angle).flatten()
}

/// Notes `motor` as turning when its CurrentAngle is not its DesiredAngle and it has a MaxVelocity ([`step_motors`]).
#[doc(hidden)]
pub fn note_turning(state: &mut State, reflection: &Reflection, setup: &Setup, motor: InstanceId) {
    if !setup.motor.is_some_and(|class| reflection.class(state.dom.at(motor).class).is_a(class)) {
        return;
    }
    let read = |name: Option<NameId>| name.and_then(|name| state.dom.number(motor, name)).unwrap_or(0.0) as f32;
    let (current, desired, velocity) = (read(setup.current_angle), read(setup.desired_angle), read(setup.max_velocity));
    if velocity != 0.0 && current != desired {
        state.joints.turning.insert(motor);
    }
}

/// A side of a link change, for its price ([`Shape`]): its kept component, else its parts as a walk finds them that passes by the
/// change's own joints, else the part alone. The same answers either way, so the price does not hang on what is kept.
#[doc(hidden)]
pub enum Side {
    Kept(Rc<Component>),
    Walked(Rc<WalkedSide>),
    Lone(InstanceId),
}

/// The parts a walk for [`side_of`] found, and whether one of them is anchored.
#[doc(hidden)]
pub struct WalkedSide {
    #[doc(hidden)]
    pub parts: FxHashSet<InstanceId>,
    #[doc(hidden)]
    pub anchored: bool,
}

impl Side {
    /// Its parts beyond its first
    #[doc(hidden)]
    pub fn beyond(&self) -> usize {
        match self {
            Side::Kept(found) => found.links.borrow().len().saturating_sub(1),
            Side::Walked(walked) => walked.parts.len() - 1,
            Side::Lone(_) => 0,
        }
    }

    #[doc(hidden)]
    pub fn anchored(&self, state: &State, setup: &Setup) -> bool {
        match self {
            Side::Kept(found) => !found.anchored.borrow().is_empty(),
            Side::Walked(walked) => walked.anchored,
            Side::Lone(part) => anchored(state, setup, *part),
        }
    }

    #[doc(hidden)]
    pub fn contains(&self, part: InstanceId) -> bool {
        match self {
            Side::Kept(found) => found.links.borrow().contains_key(&part),
            Side::Walked(walked) => walked.parts.contains(&part),
            Side::Lone(lone) => *lone == part,
        }
    }

    /// Which component it is, for telling sides apart (None for a part alone)
    #[doc(hidden)]
    pub fn key(&self) -> Option<usize> {
        match self {
            Side::Kept(found) => Some(Rc::as_ptr(found) as usize),
            Side::Walked(walked) => Some(Rc::as_ptr(walked) as usize),
            Side::Lone(_) => None,
        }
    }
}

/// The active joints a change took out of their parts' lists, and the parts whose lists they left, for its price (cost.rs
/// JOINT_TAKEN_OUT, JOINT_LIST_LEFT).
#[derive(Default)]
#[doc(hidden)]
pub struct TakenOut {
    #[doc(hidden)]
    pub joints: usize,
    lists: FxHashSet<InstanceId>,
}

impl TakenOut {
    /// A joint left the lists of `parts`.
    #[doc(hidden)]
    pub fn joint(&mut self, parts: [InstanceId; 2]) {
        self.joints += 1;
        self.lists.extend(parts);
    }

    /// What a playing client spends on them, beyond the Parent write.
    #[doc(hidden)]
    pub fn price(&self) -> f64 {
        self.joints as f64 * crate::cost::JOINT_TAKEN_OUT + self.lists.len() as f64 * crate::cost::JOINT_LIST_LEFT
    }
}

/// The joint two touching faces make ([`Surfaces::joint`]): its class, whether it turns (a Rotate, RotateV or RotateP), and
/// whether the other part, not the calling one, is its Part0.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct SurfaceJoint {
    #[doc(hidden)]
    pub class: ClassId,
    #[doc(hidden)]
    pub turning: bool,
    #[doc(hidden)]
    pub others: bool,
}

/// [`held_transform`] where `name` is Transform and there are joints: ResetPropertyToDefault holds a joint's parts as a write does.
#[doc(hidden)]
pub fn held_by(state: &State, id: InstanceId, name: NameId) -> Option<Affine3A> {
    setup_of(state).filter(|setup| setup.transform == name).map(|_| held_transform(state, id, name))
}

/// The Transform (`name`) a joint has or, passed over by the step, the one it places its parts by: what [`hold_transform`] keeps them
/// placed by once another is stored.
#[doc(hidden)]
pub fn held_transform(state: &State, joint: InstanceId, name: NameId) -> Affine3A {
    let waited = if state.joints.waiting.is_empty() { None } else { state.joints.waiting.get(&joint).copied() };
    waited.unwrap_or_else(|| frame::affine_of(state.dom.raw_get(joint, name)))
}

#[doc(hidden)]
pub fn hold_transform(state: &mut State, joint: InstanceId, was: Affine3A) {
    if !state.joints.waiting.is_empty() {
        state.joints.waiting.remove(&joint);
    }
    state.joints.hold(joint, was, false);
}

/// A joint came into a world or was enabled: one the step passed over with a written Transform joins the next step's batch.
#[doc(hidden)]
pub fn stepped_again(state: &mut State, setup: &Setup, joint: InstanceId) {
    if !state.joints.waiting.is_empty() && takes_steps(state, setup, joint)
        && let Some(applied) = state.joints.waiting.remove(&joint)
    {
        state.joints.push_pending(joint);
        state.joints.hold(joint, applied, false);
    }
}

/// Whether the simulation step applies a joint's Transform: not one outside every world, nor a disabled one.
#[doc(hidden)]
pub fn takes_steps(state: &State, setup: &Setup, joint: InstanceId) -> bool {
    (!state.dom.keeps_homes() || state.dom.home(joint).is_some()) && state.dom.boolean(joint, setup.enabled) != Some(false)
}

/// The Transform a joint places its parts by now: the one the last simulation step applied, a written one only from the next step on
/// ([`step_transforms`]). Studio 0.751, a play test's client and server, a Motor6D and a kinematic AnimationConstraint: a Transform
/// written and then C0, C1, Part1, Attachment0 or Enabled written, the root moved, the joint, the model or another weld put in, all in
/// the same frame, places the parts by the Transform from before the write, and so does ResetPropertyToDefault("Transform"). The step
/// passes over a joint outside the world and a disabled one: with another Transform written there, however many frames ago, it goes on
/// placing its parts by the last one applied when it comes back or is enabled (the identity if none was), until its next step
/// (tools/parity/probes/studio_transform_pending.luau).
#[inline]
#[doc(hidden)]
pub fn applied_transform(state: &State, setup: &Setup, joint: InstanceId) -> Affine3A {
    let joints = &state.joints;
    let applied = joints.pending_place(joint).and_then(|place| joints.applied[place]);
    applied.or_else(|| if joints.waiting.is_empty() { None } else { joints.waiting.get(&joint).copied() })
        .unwrap_or_else(|| frame::affine_of(state.dom.raw_get(joint, setup.transform)))
}

/// [`applied_transform`] of a Motor6D, as its joint turns by it ([`pose_through_quaternion`]).
#[inline]
#[doc(hidden)]
pub fn motor_pose(state: &State, setup: &Setup, joint: InstanceId) -> Affine3A {
    pose_through_quaternion(applied_transform(state, setup, joint))
}

/// `copy` was cloned: an AnimationConstraint keeps its Transform in the copy, whose parts stand at rest until the simulation step
/// applies it (tools/parity/probes/studio_transform_pending.luau).
#[doc(hidden)]
pub fn copied(state: &mut State, copy: InstanceId) {
    let Some(setup) = setup_of(state) else { return };
    let instance = state.dom.at(copy);
    if setup.kind(instance.class) == Kind::Attached && state.dom.raw_get(copy, setup.transform).is_some_and(|value| frame::affine_of(Some(value)) != Affine3A::IDENTITY) {
        state.joints.push_pending(copy);
        state.joints.hold(copy, Affine3A::IDENTITY, false);
    }
}
