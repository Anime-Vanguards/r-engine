//! What the crate `kinds` has of `loopback::replicate`, which itself is in `sync`

use super::*;
use rustc_hash::FxHashMap;

/// The properties whose values stay on the server, by (class, name; None: any class; `*`: each the class itself has). Measured
/// (Studio 0.747, tools/parity/probes/loopback/replicated_properties.luau: 70 properties of 25 classes written on the server, before
/// and after the join): every one arrives but LocalTransparencyModifier. The ones named with their class from an AirController's on
/// stay there too, at the join, in a new instance, written later and in one that comes back into the containers (Studio 0.751,
/// tools/parity/probes/loopback/unsent_properties.luau). rbx-dom's NotReplicated tag of a property is not used (a class's
/// is: [`stays_on_server`]): it marks a property not sent as itself (a script's Enabled, sent as Disabled; a part's Color, Size and Position; a Decal's ColorMap, sent as
/// its Texture), whose value arrives all the same. A Workspace's CurrentCamera is each side's own, and its InsertPoint stays where
/// it was written (measured, Studio 0.751: tools/parity/probes/loopback/world_not_replicated.luau); Parent is the hierarchy's. A ViewportFrame's
/// CurrentCamera is each side's own too, while the view it draws through replicates: a server that gives its frame another camera or nil
/// leaves the one a client's script gave the copy, and each property of the view is whichever side's was written last. The server's arrive one
/// by one, as each changed there, while any change of the client's own camera gives the frame both again (Studio 0.751:
/// tools/parity/probes/loopback/viewport_current_camera.luau; world/camera.rs `viewed` and `camera_changed`). A player's Team each side works
/// out from its TeamColor, Neutral and that side's teams (services/teams.rs; loopback/team_links.luau: the client's events
/// are those of the TeamColor and Neutral it receives). A joint's Transform (a Motor6D's, an AnimationConstraint's, a Bone's: the
/// classes that have one; but for [`WITH_THE_WHOLE`]) stays on the side that wrote it, either way, and so does where it puts the parts: each side's Animator
/// poses its own rigs from the tracks that replicate (measured, Studio 0.747 sessions of a server and two clients, two takes: a
/// Transform written on either side reads the identity on the others, the part it moves at rest there;
/// tools/parity/probes/loopback/animation_replication.luau; animation/mod.rs receive).
#[doc(hidden)]
pub const NOT_REPLICATED: [(Option<&str>, &str); 20] = [
    (None, "LocalTransparencyModifier"),
    (None, "Transform"),
    (Some("Workspace"), "CurrentCamera"),
    (Some("Workspace"), "InsertPoint"),
    (Some("ViewportFrame"), "CurrentCamera"),
    (Some("Player"), "Team"),
    (Some("AirController"), "LinearImpulse"),
    (Some("AnimationPlayer"), "TimePosition"),
    (Some("BasePart"), "Elasticity"),
    (Some("BasePart"), "Friction"),
    (Some("BillboardGui"), "DistanceStep"),
    (Some("Decal"), "Shiny"),
    (Some("Decal"), "Specular"),
    (Some("FaceControls"), "*"),
    (Some("LocalizationTable"), "Root"),
    (Some("Motor"), "CurrentAngle"),
    (Some("PhysicsActivitySensor"), "Position"),
    (Some("PhysicsActivitySensor"), "Size"),
    (Some("Team"), "AutoColorCharacters"),
    (Some("Team"), "Score"),
];

/// The properties a client takes with the whole instance alone (at the join, in one made later and in one that comes back into the
/// containers), by (class, name, whether the copy that comes back fires its Changed): the server's later write of one isn't sent.
/// Measured (Studio 0.751, tools/parity/probes/loopback/unsent_properties.luau). A part's velocities in a world (the Workspace or a
/// WorldModel, wherever that is) arrive all the same, as the part's physics do. One that names an instance the client lacks takes it
/// once that arrives, silently, whatever the server has written there since.
#[doc(hidden)]
pub const WITH_THE_WHOLE: [(&str, &str, bool); 36] = [
    ("AnimationConstraint", "Transform", false),
    ("BasePart", "AssemblyAngularVelocity", false),
    ("BasePart", "AssemblyLinearVelocity", false),
    ("BuoyancySensor", "FullySubmerged", true),
    ("BuoyancySensor", "TouchingSurface", true),
    ("ControllerPartSensor", "HitFrame", true),
    ("ControllerPartSensor", "HitNormal", true),
    ("ControllerPartSensor", "SensedMaterial", true),
    ("ControllerPartSensor", "SensedPart", true),
    ("DynamicRotate", "BaseAngle", false),
    ("EulerRotationCurve", "RotationOrder", false),
    ("FloorWire", "CycleOffset", false),
    ("FloorWire", "Texture", false),
    ("FloorWire", "TextureSize", false),
    ("FloorWire", "Velocity", false),
    ("FloorWire", "WireRadius", false),
    ("Humanoid", "CameraOffset", false),
    ("Humanoid", "TargetPoint", false),
    ("ReflectionMetadataClass", "ExplorerOrder", false),
    ("RenderingTest", "CFrame", false),
    ("RenderingTest", "ComparisonDiffThreshold", false),
    ("RenderingTest", "ComparisonMethod", false),
    ("RenderingTest", "ComparisonPsnrThreshold", false),
    ("RenderingTest", "Description", false),
    ("RenderingTest", "FieldOfView", false),
    ("RenderingTest", "Orientation", false),
    ("RenderingTest", "PerfTest", false),
    ("RenderingTest", "Position", false),
    ("RenderingTest", "QualityLevel", false),
    ("RenderingTest", "ShouldSkip", false),
    ("RenderingTest", "Ticket", false),
    ("RenderingTest", "Timeout", false),
    ("TeleportOptions", "ReservedServerAccessCode", false),
    ("TeleportOptions", "ServerInstanceId", false),
    ("TeleportOptions", "ShouldReserveServer", false),
    ("WireframeHandleAdornment", "Scale", false),
];

/// How a property's value reaches a client ([`NOT_REPLICATED`], [`WITH_THE_WHOLE`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Way {
    /// With the whole instance, and each later write
    Always,
    /// With the whole instance alone; whether a copy that comes back fires its Changed
    Whole { changed: bool },
    Never,
}

/// How a client's copy takes a property's value ([`crate::loopback::bridge::Msg::Prop`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[doc(hidden)]
pub enum Told {
    /// With its Changed
    Changed,
    /// With none, at once: a part of the state an instance comes back with
    Silently,
    /// With none: a physics move, which a client may show later (world/ownership/in_services.rs `buffer_write`)
    Moved,
    /// With its Changed: an input of a VehicleSeat that is back in the containers. From now on the server hears what the client writes to it
    /// again (world/ownership.rs `taken_out`)
    Back,
}

impl Told {
    /// Of a server's write, a `quiet` one or not
    pub fn of(quiet: bool) -> Told {
        if quiet { Told::Moved } else { Told::Changed }
    }
}

/// Whether an instance of `class` stays on the server with all below it, wherever it is in the containers: Roblox's own NotReplicated
/// tag of the class, but for a service. Measured (Studio 0.751, a server and its client,
/// tools/parity/probes/loopback/camera_not_replicated.luau, made before the join and after it): nothing arrives of a Camera, an
/// AudioSearchParams, an ExperienceInviteOptions, a Path, the four DataStore options objects, nor of what is in them, where a
/// Folder beside them arrives with its child; while the children of Chat, LocalizationService and PolicyService, tagged too,
/// arrive (replicated_services.luau): each side has those services itself. The one place that says so.
#[inline]
#[doc(hidden)]
pub fn stays_on_server(reflection: &Reflection, class: ClassId) -> bool {
    let class = reflection.class(class);
    class.not_replicated && !class.service
}

/// A client's properties whose value is a server instance it has no copy of, which read nil: each takes the copy as that arrives, with
/// its Changed after the copy's ChildAdded (Studio 0.751, tools/parity/probes/loopback/camera_moves.luau: an ObjectValue naming a
/// Part in a Camera, named before the join or after it, and one in ServerStorage), unless the server wrote the property again
/// meanwhile or the client holds a value of its own there.
#[derive(Default)]
pub struct Unresolved {
    /// By the server instance named: the copies' properties that name it
    #[doc(hidden)]
    pub waiting: FxHashMap<InstanceId, Vec<(InstanceId, NameId)>>,
    /// By copy: its properties that wait, and for what
    holders: FxHashMap<InstanceId, Vec<(NameId, InstanceId)>>,
}

impl Unresolved {
    #[doc(hidden)]
    pub fn note(&mut self, holder: InstanceId, name: NameId, target: InstanceId) {
        self.written(holder, name);
        self.waiting.entry(target).or_default().push((holder, name));
        self.holders.entry(holder).or_default().push((name, target));
    }

    /// The server wrote `holder`'s `name`: what it waited for is void
    #[inline]
    #[doc(hidden)]
    pub fn written(&mut self, holder: InstanceId, name: NameId) {
        if self.holders.is_empty() {
            return;
        }
        let Some(list) = self.holders.get_mut(&holder) else { return };
        let Some(at) = list.iter().position(|&(held, _)| held == name) else { return };
        let (_, target) = list.swap_remove(at);
        if list.is_empty() {
            self.holders.remove(&holder);
        }
        self.unwait(target, |waiting| waiting != (holder, name));
    }

    /// The client freed `holder`
    #[doc(hidden)]
    pub fn freed(&mut self, holder: InstanceId) {
        if self.holders.is_empty() {
            return;
        }
        for (name, target) in self.holders.remove(&holder).unwrap_or_default() {
            self.unwait(target, |waiting| waiting != (holder, name));
        }
    }

    fn unwait(&mut self, target: InstanceId, keep: impl Fn((InstanceId, NameId)) -> bool) {
        if let Some(list) = self.waiting.get_mut(&target) {
            list.retain(|&waiting| keep(waiting));
            if list.is_empty() {
                self.waiting.remove(&target);
            }
        }
    }

    /// What waits for the server's `target`, which arrived, in the order noted
    #[doc(hidden)]
    pub fn arrived(&mut self, target: InstanceId) -> Vec<(InstanceId, NameId)> {
        let found = self.waiting.remove(&target).unwrap_or_default();
        for &(holder, name) in &found {
            if let Some(list) = self.holders.get_mut(&holder) {
                list.retain(|&waiting| waiting != (name, target));
                if list.is_empty() {
                    self.holders.remove(&holder);
                }
            }
        }
        found
    }
}

/// Whom a server's remote message goes to: every client, one player's (FireClient, InvokeClient, a call's answer), or the
/// clients whose view its instance is in (an event a client's copy fires too: a Sound's)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    All,
    Player(InstanceId),
    View,
    /// Those of [`To::View`] but this player's own client
    Others(InstanceId),
}

/// Why a server instance the session's clients have (flagged sent) is not in one client's view ([`HiddenTable`]): it was
/// only ever in another player's PlayerGui (the client has no copy), or it went there from the client's view (its copy is out
/// of the client's DataModel, as one out of the containers is, and what changed since did not reach it)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    Lacks,
    Stale,
}

#[doc(hidden)]
pub const NONE_ID: InstanceId = InstanceId { index: u32::MAX, generation: u32::MAX };
#[doc(hidden)]
pub const VIEWS_CACHE_SIZE: usize = 64;
#[doc(hidden)]
pub const VIEWS_CACHE_MASK: usize = VIEWS_CACHE_SIZE - 1;
