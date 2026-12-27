//! What the crate `luacore` has of `instance`, which itself is in `engine`

use super::*;

/// What a key means on a class (instance.luau ResolveMember), cached per (class, key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    Property { property: Option<u32>, getter: bool, setter: bool, write: WriteGate },
    Method { implemented: bool },
    Event,
    Callback,
    /// A property whose Read permit needs a capability the running code lacks (reflection.rs CAPABILITY_PROPERTIES): a read and a
    /// write raise naming it
    Refused { capability: &'static str },
    None,
}

/// Whether a property's Write permit lets the running code write it (reflection.rs CAPABILITY_PROPERTIES)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteGate {
    /// As the property is: writable unless read only
    Open,
    /// The permit needs this capability, which the code lacks: a write raises naming it, before the value is cast
    Refused(&'static str),
    /// The permit's capabilities are the code's (a plugin's in the edit run context): writable though a game script's view reads it
    /// as read only (Lighting.LightingStyle)
    Granted,
}

/// Properties reflection.rs CAPABILITY_PROPERTIES gates that r-engine leaves as they were (measured in Roblox 0.747, a client and a server):
/// - GuiService.CoreGuiNavigationEnabled reads and writes for a game script though its Read permit names RobloxScript, and
///   VoiceChatInternal.VoiceChatState refuses a read with "VoiceChatInternal API security check failed" and a write as read only: their
///   own behaviours say so (reflection.rs PROPERTY_SUPPLEMENT, services/mod.rs install_gui_and_input).
///
/// A script's Source is not among them: it is gated as a client gates it. A game script's read and write raise "The current thread
/// cannot read 'Source' (lacking capability PluginOrOpenCloud)" (and "write"), before a child of the name is looked for, before the
/// value is cast and before the getter could read a file or fill a cache; a plugin's code (the edit run context) and the harness at
/// `--identity 4` hold the capability, and a harness at identity 2 reads a script's text with Context.ReadSource (record/run.rs).
#[doc(hidden)]
pub const OPEN_PROPERTIES: &[(&str, &str)] = &[
    ("GuiService", "CoreGuiNavigationEnabled"),
    ("VoiceChatInternal", "VoiceChatState"),
];

/// Properties a client refuses a game script's write of, before the value is cast, with a capability their permits do not name (measured,
/// Roblox, a client and a server: Player.GameplayPaused, which a game script reads, "The current thread cannot write 'GameplayPaused'
/// (lacking capability NotAccessible)"; of every property a game script reaches and may not write, these; Humanoid.UsesAvatarCollider is
/// 0.748's). Debris.MaxItems and a Player's refuse in words of their own: services/mod.rs install_refused_writes.
#[doc(hidden)]
pub const REFUSED_WRITES: &[(&str, &str, &str)] = &[
    ("Player", "GameplayPaused", "NotAccessible"),
    ("MeshPart", "MeshId", "NotAccessible"),
    ("MeshPart", "MeshContent", "NotAccessible"),
    ("MeshPart", "JointOffset", "NotAccessible"),
    ("MeshPart", "HasJointOffset", "NotAccessible"),
    ("MeshPart", "HasSkinnedMesh", "NotAccessible"),
    ("Humanoid", "UsesAvatarCollider", "NotAccessible"),
    ("EditableMesh", "FixedSize", "RobloxEngine"),
    // (a play test's client, recorded with our own automation tool: the probe studio_players_client_writes)
    ("Player", "Presence", "RobloxEngine"),
];

/// Services a script's `Instance.new` makes all the same: a new instance of the class outside the DataModel, as a playing client and a
/// server make one (measured in Roblox 0.747, every class data/reflection.json, data/reflection-security.json and rbx-dom's database
/// name: tools/parity/probes/instance_new_refusals.luau); every other service is "Unable to create an Instance of type".
const MADE_SERVICES: &[&str] = &["HeightmapImporterService", "MemoryStoreService", "ProximityPromptService", "TestService", "VirtualInputManager"];

/// Classes whose making needs capabilities a script may lack, with them: the class's New permit (data/reflection-security.json), for
/// the three services its GetService permit. A client's `Instance.new` raises "The current thread cannot create 'Breakpoint' (lacking
/// capability RobloxScript)" for code that lacks one, naming the first it lacks (measured likewise, a game script's set; a plugin's
/// code, r-engine's edit run context, holds Plugin). Player's (WritePlayer) is refused at identity 4 too, before the parent argument is
/// looked at (measured likewise, the command bar's identity: tools/parity/probes/player_new.luau): a play run's harness lets players
/// in with Context.Join (record/run.rs). The edit run context still makes one (Studio's edit mode is not measured).
#[doc(hidden)]
pub const NEW_PERMITS: &[(&str, &str)] = &[
    ("AvatarAbilityRules", "RobloxScript"),
    ("Breakpoint", "RobloxScript"),
    ("CSGDictionaryService", "RobloxEngine"),
    ("CustomLog", "InternalTest"),
    ("DebuggerWatch", "LocalUser"),
    ("ExplorerFilter", "RobloxScript"),
    ("FlyweightService", "RobloxEngine"),
    ("FollowRotationBoneBehavior", "InternalTest"),
    ("FollowTwistBoneBehavior", "InternalTest"),
    ("Noise", "RobloxScript"),
    ("NonReplicatedCSGDictionaryService", "RobloxEngine"),
    ("Player", "WritePlayer"),
    ("PluginAction", "Plugin"),
    ("PluginCapabilities", "Plugin"),
    ("RTAnimationTracker", "RobloxScript"),
    ("RealtimeMedia", "InternalTest"),
    ("RelativeGui", "RobloxScript | UI"),
    ("StandalonePluginScripts", "Plugin"),
    ("StateMachineDefinition", "RobloxScript"),
    ("StudioAttachment", "RobloxScript"),
    ("StudioCallout", "RobloxScript"),
    ("TrackerStreamAnimation", "RobloxScript"),
    ("VideoDeviceInput", "RobloxScript"),
];

/// Classes a client's `Instance.new` refuses with words of their own (measured likewise)
#[doc(hidden)]
pub const NEW_REFUSALS: &[(&str, &str)] = &[
    ("AuroraScript", "This type can not be instantiated"),
    ("InternalSyncItem", "Internal Permission is required for this feature."),
    ("ParabolaAdornment", "ParabolaAdornment may only be instantiated by CoreScripts at this time"),
];

/// Whether `Instance.new` makes instances of `class`, capabilities aside ([`new_refusal`]); it and `Instance.fromExisting` raise "Unable to
/// create an Instance of type" of any other
pub fn makes(reflection: &Reflection, class: ClassId) -> bool {
    let class = reflection.class(class);
    class.creatable || MADE_SERVICES.contains(&&*class.name)
}

#[inline]
#[doc(hidden)]
pub fn is_value_object(reflection: &Reflection, class: ClassId) -> bool {
    reflection.class(class).flags & crate::reflection::class_flags::VALUE_BASE != 0
}

// Hierarchy

/// Cap on retained capacity for thread-local walk stacks.
#[doc(hidden)]
pub const SCRATCH_CAP: usize = 4096;

#[doc(hidden)]
pub enum CopyStep {
    /// Copy the instance, then its subtree under the copy of the second (none for the root)
    Copy(InstanceId, Option<InstanceId>),
    /// Attach the copy to its parent's copy, its subtree made
    Attach(InstanceId, InstanceId),
}

#[inline]
#[doc(hidden)]
pub fn with_scratch<T, R>(cell: &'static std::thread::LocalKey<std::cell::RefCell<Vec<T>>>, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
    cell.with(|slot| match slot.try_borrow_mut() {
        Ok(mut vec) => {
            vec.clear();
            let result = f(&mut vec);
            vec.clear();
            if vec.capacity() > SCRATCH_CAP {
                vec.shrink_to(SCRATCH_CAP);
            }
            result
        }
        Err(_) => {
            let mut vec = Vec::new();
            f(&mut vec)
        }
    })
}

thread_local! {
    /// Reusable stack for descendant `Sound` ids collected during [`walk_crossing`] (sliced by `sound_start` for re-entrancy).
    #[doc(hidden)]
    pub static MOVE_SOUNDS: std::cell::RefCell<Vec<InstanceId>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cold]
#[inline(never)]
#[doc(hidden)]
pub fn discard_crossing_sounds(start: usize) {
    MOVE_SOUNDS.with(|cell| {
        if let Ok(mut buf) = cell.try_borrow_mut() {
            buf.truncate(start);
            if buf.is_empty() && buf.capacity() > SCRATCH_CAP {
                buf.shrink_to(SCRATCH_CAP);
            }
        }
    });
}

/// Stack-backed ancestor chain (avoids two heap allocations per reparent for trees up to 16 deep).
#[doc(hidden)]
pub enum AncestryChain {
    Inline { buf: [InstanceId; 16], len: u8 },
    Heap(Vec<InstanceId>),
}

impl AncestryChain {
    #[inline]
    fn as_slice(&self) -> &[InstanceId] {
        match self {
            AncestryChain::Inline { buf, len } => &buf[..*len as usize],
            AncestryChain::Heap(vec) => vec.as_slice(),
        }
    }
}

impl std::ops::Deref for AncestryChain {
    type Target = [InstanceId];
    #[inline]
    fn deref(&self) -> &[InstanceId] {
        self.as_slice()
    }
}

/// How an instance's Parent is locked, where it is (set_parent; the class's part is [`ParentLock`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Lock {
    /// "Cannot change Parent of type X", every write
    Class,
    /// "The Parent property of X is locked, current parent: P, new parent Y", once the parent it has passed as no change
    Instance,
    /// A settings root's capability error, once the parent it has passed and "its own parent" was looked at
    SettingsRoot,
}

/// The parent some classes require, as a playing client and a server refuse another (a Parent write and Instance.new's parent
/// alike; nil and a parent's own move are fine): an AdPortal goes under a Part (no other BasePart), an Animator under a Humanoid or
/// an AnimationController, a Bone under a BasePart or a Bone, a WrapLayer or WrapTarget under a MeshPart (measured, Studio 0.747:
/// tools/parity/probes/instance_api_texts.luau).
#[inline]
#[doc(hidden)]
pub fn parent_rule(reflection: &Reflection, class: ClassId, parent: ClassId) -> Option<&'static str> {
    use crate::reflection::parent_rules as pr;
    let child_rule = reflection.class(class).parent_rule;
    let parent_rule = reflection.class(parent).parent_rule;
    if (parent_rule & pr::TEXT_CHANNEL_WINDOW) == 0 && (child_rule & pr::CHILD_MASK) == 0 {
        return None;
    }
    parent_rule_slow(reflection, child_rule, parent_rule, parent)
}

#[cold]
#[inline(never)]
fn parent_rule_slow(reflection: &Reflection, child_rule: u8, parent_rule: u8, parent: ClassId) -> Option<&'static str> {
    use crate::reflection::parent_rules as pr;
    // (a TextChannelWindow takes scripts and three UI objects only, a client and a server alike: measured in Roblox 0.747,
    // tools/parity/probes/parent_rules.luau)
    if (parent_rule & pr::TEXT_CHANNEL_WINDOW) != 0 && (child_rule & pr::TEXT_CHANNEL_CHILD) == 0 {
        return Some("TextChannelWindow only accepts Script, LocalScript, ModuleScript, UICorner, UIAspectRatioConstraint, or UISizeConstraint as children");
    }
    let is = |name: &str| reflection.is_a(parent, name);
    match child_rule & pr::CHILD_MASK {
        pr::AD_PORTAL if &*reflection.class(parent).name != "Part" => Some("AdPortal must be parented to a Part."),
        pr::ANIMATOR if !is("Humanoid") && !is("AnimationController") => Some("Animator has to be placed under Humanoid or AnimationController!"),
        pr::BONE if !is("BasePart") && !is("Bone") => Some("Bones must be parented to a BasePart or another Bone."),
        pr::BASE_WRAP if !is("MeshPart") => Some("BaseWrap must be parented to a MeshPart."),
        _ => None,
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct CopySeen {
    #[doc(hidden)]
    pub refs: bool,
    #[doc(hidden)]
    pub own_attrs: bool,
    #[doc(hidden)]
    pub tags: bool,
    /// The copies of BodyColors
    #[doc(hidden)]
    pub body_colors: Vec<InstanceId>,
}
