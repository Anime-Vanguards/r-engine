//! Shared work-clock prices and VM counters. Put a price used by only one crate in `cost/in_<crate>.rs`,
//! beside its other prices. The library re-exports them all in `r_engine::cost`.

use crate::{ClassId, Reflection};

use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

use rustc_hash::FxHashMap;

static TALLY_ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    static TALLY: RefCell<FxHashMap<String, (u64, f64)>> = RefCell::new(FxHashMap::default());
}

/// `R_INTERFACE_CHARGE_TALLY=1` counts every engine charge of the run (how many times, how many seconds), by the amount
/// charged and, for a property write, by class, property and whether it changed or was placed: `dump_tally` prints
/// it to stderr when the process ends. Off, a charge pays one relaxed load.
pub fn enable_tally() {
    TALLY_ON.store(true, Ordering::Relaxed);
}

#[inline]
#[doc(hidden)]
pub fn tally_enabled() -> bool {
    TALLY_ON.load(Ordering::Relaxed)
}

#[inline]
pub fn tally_charge(seconds: f64) {
    if TALLY_ON.load(Ordering::Relaxed) {
        tally(format!("charge {:9.1} ns", seconds * 1e9), seconds);
    }
}

#[inline]
pub fn tally_write(class: &str, property: &str, changed: bool, placed: bool, seconds: f64) {
    if TALLY_ON.load(Ordering::Relaxed) {
        tally(format!("write {class}.{property} changed={changed} placed={placed}"), seconds);
    }
}

#[inline]
pub fn tally_member(kind: &str, class: &str, member: impl FnOnce() -> String) {
    if TALLY_ON.load(Ordering::Relaxed) {
        tally(format!("{kind} {class}.{}", member()), 0.0);
    }
}

fn tally(key: String, seconds: f64) {
    TALLY.with(|table| {
        let mut table = table.borrow_mut();
        let entry = table.entry(key).or_insert((0, 0.0));
        entry.0 += 1;
        entry.1 += seconds;
    });
}

/// Ends [`enable_tally`]: for a test, whose process runs others.
#[doc(hidden)]
pub fn disable_tally() {
    TALLY_ON.store(false, Ordering::Relaxed);
}

/// The seconds of every charge counted on this thread so far, without the property writes, which are among them already
#[doc(hidden)]
pub fn tallied() -> f64 {
    TALLY.with(|table| table.borrow().iter().filter(|(key, _)| key.starts_with("charge ")).map(|(_, (_, seconds))| seconds).sum())
}

pub fn dump_tally() {
    if !TALLY_ON.load(Ordering::Relaxed) {
        return;
    }
    TALLY.with(|table| {
        let table = table.borrow();
        let mut entries: Vec<(&String, &(u64, f64))> = table.iter().collect();
        crate::sort::by(&mut entries, |(a, _), (b, _)| a.cmp(b));
        for (key, (count, seconds)) in entries {
            eprintln!("TALLY\t{key}\t{count}\t{:.3}", seconds * 1e6);
        }
    });
}

/// The first touch of an instance in a frame (a read, a write or a method call) costs more than the next ones: the frame's render,
/// animation and physics work has pushed the instance out of the CPU's caches, so a script that touches many instances once a
/// frame pays a miss on each, and a loop that hammers one instance (every op_cost row) never does (a bridge_ops probe:
/// 28 R15 rigs in an empty test place's client, a handler bracketed with os.clock, the median of 210 frames less the empty
/// handler, per operation: a read of Part.CFrame touching 5 parts per rig once 322 ns, twice each 205, eight times each 80; Part.Size
/// 281 / - / 63; IsA 313 / - / 72; a Motor6D.Transform write 344 / - / 92; three properties of one part, three parts, twice 99:
/// the miss belongs to the instance, not the property). That probe ran in a Studio playtest client on animated rigs; the parity bench
/// (tools/cost-parity) reads one static part of 100 once each a frame at 74.6 ns where a hot read of the same property is 29.4, in a
/// rendered client of a game's match place (Studio 0.744): 45 ns more, but the bench's loop has its frame to itself, and nothing runs
/// between two rounds that a game's frame runs. Among other work (client 0.751, five sessions: 40 to 60 parts read once a frame each
/// after 4 MB of other tables were walked, the frame's first round less a second right after it, at the speed of cold data in each
/// session) parts made one after another cost 0.13 to 0.14 us, whether they were touched the frame before or three before; IsA and
/// IsDescendantOf the same 0.12 and 0.13, an emitter's TimeScale in 40 clones 0.10: 0.12 at the middle.
pub const COLD_TOUCH: f64 = 0.12e-6;

/// The first touch in a frame of a GUI object or a UI component ([`COLD_TOUCH`] is a part's): a client lays out and draws every GUI
/// object every frame, so a script that walks a GUI finds each one out of its caches. Measured in a rendered client of a game's lobby
/// (Studio 0.744; a grid of 300 cards laid out in a ScrollingFrame, one loop in a frame of its own each, the median of 15
/// frames): AbsolutePosition of 300 distinct cards 273 ns a read against 71 for one card read 300 times, a UIGradient's Color read on
/// 90 distinct gradients 416 against a hot read's 77; Color written on 90 distinct gradients 754 against one gradient's 425, Offset 539
/// against 178, a Frame's BackgroundColor3 698 against 318. The first touch is 270 ns (the reads' 202 and 339), a write's dirtying
/// `cold_write_extra` on top.
pub const COLD_TOUCH_GUI: f64 = 0.27e-6;

/// Which first-touch price an instance of `class` pays ([`Touched::touch`]): a GUI object's or UI component's ([`COLD_TOUCH_GUI`]),
/// else [`COLD_TOUCH`] (one made within [`MADE_TOGETHER`] of the instance touched cold before it: [`COLD_TOUCH_ALONE`] when not).
pub fn cold_touch(reflection: &Reflection, class: ClassId) -> f64 {
    if ColdKind::of(reflection, class) == ColdKind::Gui { COLD_TOUCH_GUI } else { COLD_TOUCH }
}

/// The first touch in a frame of an instance touched by itself: one not made next to ([`MADE_TOGETHER`]) the instance touched cold
/// before it. [`COLD_TOUCH`] is what a client pays for instances made together, one after another, and touched in that order (the
/// hardware fetches the next one ahead); an effect's instances, cloned over many frames between other work and touched among other
/// code's, are each a miss of their own. Measured in rendered and headless clients of a game's match place (Studio 0.744;
/// notes/macro castprobe, four rendered sessions, the median of 15 frames): 48 parts, each from a clone made a frame apart with other
/// clones and allocations between, touched once each in a frame (after a first touch of the kind, so the member's code is warm),
/// against 48 parts made together in one loop: GetAttribute 0.52 us against 0.10, FindFirstChild 0.78 / 0.11, IsA 0.30 / 0.10, a Size
/// read 0.40 / 0.11, a Transparency write 0.40 / 0.13, a CFrame write 0.78 / 0.41, an emitter's TimeScale read 0.35 (hot 0.04), as
/// that PC read them. Put at the speed of cold data in each session (client 0.751, the sessions of [`COLD_TOUCH`]) what every one of
/// them pays is less, and the rest belongs to what it reads: a lone part's Name 0.17, Parent 0.16, IsA 0.14, IsDescendantOf 0.16, a
/// Transparency write 0.16, GetAttribute of a part that has none 0.14, a folder's Name, Parent and IsA 0.16 to 0.19, FindFirstChild in
/// one with no child 0.19. A part's place lies apart from it (`COLD_PLACE`).
/// The engine has no view of where an instance lies, so "made together" is creation order. An instance touched every frame pays as
/// one touched every third (a lone Size 0.31 and 0.24 us): the frame between is what empties the caches.
pub const COLD_TOUCH_ALONE: f64 = 0.165e-6;
/// How far apart in creation order two instances touched one after the other may be and still be "made together": the same probe's
/// parts with 0, 1, 2, 3, 5, 7 and 15 other instances made between two of them read 0.14, 0.15, 0.13, 0.17, 0.17, 0.19 and 0.21 us. An
/// effect's emitters are 2 to 4 apart in their clones (0.10), which the serial right next to the last one's took for lone ones.
pub const MADE_TOGETHER: u32 = 4;

/// A side of an instance that lies apart from the instance itself, a miss of its own the first time a frame reads it: where a part is or a
/// GUI object's rect (`COLD_PLACE`), its attributes, its list of children, and the pivot or extents its parts give it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Place,
    Attributes,
    Children,
    Pivot,
}

/// The engine paths whose code a client runs cold at their first use in a frame, beyond a member's first use ([`FIRST_CALL`] and the
/// rest): a frame runs render, physics and animation work between two frames' scripts, so the first clone, destroy, move or emit of a
/// frame runs the engine's code for it, and for each class it handles, out of the CPU's caches. Measured in rendered clients of a
/// game's match place (Studio 0.744; notes/macro castprobe, four sessions, each case in a frame of its own after a few
/// engine calls every frame makes anyway, the median of 15 rounds), as the frame's first such call less a second one on another cold
/// copy, less what the member's first use already costs here: a clone 25 us and each class it holds that the frame has not cloned yet
/// ([`first_cloned`]: a part 55 us in all, a part with 4 emitters 96, a model of 5 parts each with an attachment and 2 emitters 128,
/// a folder of 10 values 40); a destroy 10 us and its classes ([`first_destroyed`]: a part 47, a folder of 10 values 22); entering the
/// Workspace 13.5 us (a folder 13.5, anything with a part 25-31: [`ENTER_PART_FIRST`]); a PivotTo 17-23, a part's CFrame write 10-12,
/// BulkMoveTo 25-30, Emit 5.2, QueryDescendants 7.4, GetDescendants 4.8 (with its call), an emitter's Enabled write 3.8. Headless
/// clients read the same within 20 % (a frame's first entry 21 for a part). A frame's first Raycast 7.5 and 9.0 us more than the second
/// (client 0.751, two sessions at the speed of cold code in each; a ray that hits a part, among the frame's other first calls), 1.7
/// of it charged already as the member's and the functions' first use; a frame's first PreloadAsync 11 us more than the second (three
/// sessions), 5.2 of it charged already. A frame's first change of a GUI object or UI component under a layer collector 2.4 us more than
/// a later first change of another property ([`Path::GuiChange`]): 14 properties of 7 classes, one change of each a frame in a new order
/// every frame, each less the same change of a second instance right after it: the one that came first read 2.8 to 5.8 us more than the
/// same property coming later, for every one of the 14 (the median 4.35, in a session whose cold tables read at the prices here and whose
/// code was not measured), two sessions with one fixed order 2.1 and 2.7 at the speed of their cold code, and firstprobe's 1.65; the
/// price is the median of the four. The later ones 1.5 at the median, what [`FIRST_WRITE`] says. Once a path
/// ran in a frame, a second use costs only what
/// a cold instance adds ([`clone_cold`], `PIVOT_COLD_PART` and the rest) over the hot prices.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Path {
    Clone = 0,
    Destroy = 1,
    Enter = 2,
    EnterPart = 3,
    Pivot = 4,
    BulkMove = 5,
    Geometry = 6,
    Emit = 7,
    Query = 8,
    Descendants = 9,
    Toggle = 10,
    Ray = 11,
    Preload = 12,
    GuiChange = 13,
    /// A profiler label's first opening in the frame, by its name ([`Touched::label`])
    Label = 14,
    MemoryLabel = 15,
    LooseParent = 16,
    LooseScreen = 17,
    SequenceTrack = 18,
}
const PATHS: usize = 19;
// Studio 0.751, three runs on a playing client. The first Parent write between loose Folders in a frame took
// 12.9 us and the next 1.3, the first into a loose ScreenGui 21.5 or 10.2 after a Folder. See docs/engine.md.
pub const PATH_FIRST: [f64; PATHS] = [
    25.0e-6, 10.0e-6, 13.5e-6, ENTER_PART_FIRST, 16.0e-6, 28.0e-6, 9.5e-6, 4.4e-6, 6.6e-6, 3.6e-6, 2.4e-6, 6.5e-6,
    5.5e-6, 2.4e-6, LABEL_FIRST, MEMORY_LABEL_FIRST, 11.6e-6, 8.5e-6, 36.0e-6,
];
/// What the first part entering the Workspace in a frame adds to [`Path::Enter`]'s (a part 26 us, a folder 13.5)
pub const ENTER_PART_FIRST: f64 = 12.5e-6;

/// What the frame's first clone of an instance of `class` adds beyond [`Path::Clone`] (castprobe, each template's first clone in a
/// frame less its twin's: a part 30 us, a MeshPart 55, a model 32, an attachment 12, a particle emitter 35, a beam 11, a trail 10, a
/// light 12, a decal 27, a mesh 17, a folder or a value 7; a class the probe has no template of 10). Once a class was cloned in a
/// frame, more of it cost what the clone prices say.
pub fn first_cloned(reflection: &Reflection, class: ClassId) -> f64 {
    1e-6 * match &*reflection.class(class).name {
        "MeshPart" => 55.0,
        "Model" => 32.0,
        "Attachment" => 12.0,
        "ParticleEmitter" => 35.0,
        "Beam" => 11.0,
        "Trail" => 10.0,
        "Decal" | "Texture" => 27.0,
        "Folder" => 7.0,
        _ if reflection.is_a(class, "BasePart") => 30.0,
        _ if reflection.is_a(class, "Light") => 12.0,
        _ if reflection.is_a(class, "DataModelMesh") => 17.0,
        _ if reflection.is_a(class, "ValueBase") => 7.0,
        _ => 10.0,
    }
}

/// Scope of a playing Studio client's destroy, captured before the root leaves Workspace.
#[derive(Clone, Copy)]
#[doc(hidden)]
pub enum DestroyScope<'a> {
    Ordinary,
    Loose(&'a Reflection),
    Fresh(&'a Reflection),
    Clear(&'a Reflection),
    Mature(&'a Reflection),
}

impl DestroyScope<'_> {
    // Studio 0.751. First minus second with the path already warm. Each operation still
    // consumes the same class stamp, including a free Beam on a loose leaf.
    fn first(self, class: ClassId, fallback: f64) -> f64 {
        let reflection = match self {
            Self::Ordinary => return fallback,
            Self::Loose(r) => return match &*r.class(class).name {
                "Part" => 1100e-9,
                "Model" => 100e-9,
                "Tween" => 650e-9,
                "Attachment" | "PointLight" => 150e-9,
                "ParticleEmitter" => 300e-9,
                "Beam" => 0.0,
                _ => fallback,
            },
            Self::Fresh(r) | Self::Clear(r) | Self::Mature(r) => r,
        };
        let (direct, clear, mature) = match &*reflection.class(class).name {
            "Part" => (5650e-9, 5050e-9, 16300e-9),
            "Model" => (1200e-9, 900e-9, 1300e-9),
            "Attachment" => (1150e-9, 550e-9, 2700e-9),
            "ParticleEmitter" => (550e-9, 550e-9, 2350e-9),
            "Beam" => (250e-9, 250e-9, 850e-9),
            "PointLight" => (400e-9, 300e-9, 1150e-9),
            "Folder" => (250e-9, 250e-9, fallback),
            "IntValue" => (550e-9, 550e-9, fallback),
            _ => return fallback,
        };
        match self {
            Self::Clear(_) => clear,
            Self::Mature(_) => mature,
            _ => direct,
        }
    }
}

/// What the frame's first destroy of an instance of `class` adds beyond [`Path::Destroy`] (castprobe, the frame's first destroy of each
/// template's copy less the second: a part 36 us, a MeshPart 40, a model 15, an attachment 11, a particle emitter 11, a beam 1, a trail
/// 4, a light 14, a decal 6.5, a mesh 6.5, a folder or a value 5.5; another class 6).
pub fn first_destroyed(reflection: &Reflection, class: ClassId) -> f64 {
    1e-6 * match &*reflection.class(class).name {
        "MeshPart" => 40.0,
        "Model" => 15.0,
        "Attachment" => 11.0,
        "ParticleEmitter" => 11.0,
        "Beam" => 1.0,
        "Trail" => 4.0,
        "Decal" | "Texture" => 6.5,
        "Folder" => 5.5,
        _ if reflection.is_a(class, "BasePart") => 36.0,
        _ if reflection.is_a(class, "Light") => 14.0,
        _ if reflection.is_a(class, "DataModelMesh") => 6.5,
        _ if reflection.is_a(class, "ValueBase") => 5.5,
        _ => 6.0,
    }
}

/// How many particle emitters in one copy still benefit from a prior touch of their source. In three
/// 0.751 clients, copying large effects after reading all their emitter names cost nearly as much as
/// copying untouched twins. Keep the existing discount on small copies and on the first 20 reads.
const WARM_EMITTERS: usize = 20;

/// What cloning an instance a frame has not touched adds to [`cloned`]: the copy reads every property of a template no code has
/// touched since an earlier frame (castprobe: a twin template's clone less the same template cloned again, per instance it holds: a
/// part 1.8 us, a MeshPart 4.0, a particle emitter 1.8, a beam 1.5, a trail 1.7, a decal 1.9, a mesh 0.9, a light 0.5, an
/// attachment 0.1, a folder or a value 0.4).
pub fn clone_cold(reflection: &Reflection, class: ClassId) -> f64 {
    1e-6 * match &*reflection.class(class).name {
        "MeshPart" => 4.0,
        "ParticleEmitter" => 1.8,
        "Beam" => 1.5,
        "Trail" => 1.7,
        "Decal" | "Texture" => 1.9,
        "Attachment" => 0.1,
        _ if reflection.is_a(class, "BasePart") => 1.8,
        _ if reflection.is_a(class, "DataModelMesh") => 0.9,
        _ if reflection.is_a(class, "Light") => 0.5,
        _ => 0.4,
    }
}

/// What a destroy or detach from the DataModel adds for an instance in the Workspace since an earlier frame: the
/// engine took it into its render, physics and particle work, which a destroy undoes (castprobe: a template's copy parented two
/// frames before, destroyed third in a frame, against r-engine's price for the same: a part 6.65 us in all against 2.28, so 4.4 more, a
/// MeshPart 4.5, an attachment 1.4, a particle emitter 2.1, a beam 0.7, a trail 1.0, a light 2.1, a decal 1.6, a mesh 0.8, a model 1.3,
/// a folder or a value 0.5). The parity corpus destroys what it made in the same frame, which pays none of this.
pub fn destroy_live(reflection: &Reflection, class: ClassId) -> f64 {
    1e-6 * match &*reflection.class(class).name {
        "MeshPart" => 4.5,
        "Model" => 1.3,
        "Attachment" => 1.4,
        "ParticleEmitter" => 2.1,
        "Beam" => 0.7,
        "Trail" => 1.0,
        "Decal" | "Texture" => 1.6,
        _ if reflection.is_a(class, "BasePart") => 4.4,
        _ if reflection.is_a(class, "Light") => 2.1,
        _ if reflection.is_a(class, "DataModelMesh") => 0.8,
        _ => 0.5,
    }
}

pub const PIVOT_AGAIN_MOVED: f64 = 0.82e-6;
pub const PIVOT_AGAIN_CARRIED: f64 = 0.32e-6;

/// What an instance's cold costs are priced as ([`cold_touch`], `cold_write_extra`): a part, a GUI object or UI component, or any
/// other instance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColdKind {
    Part,
    Gui,
    Other,
}

impl ColdKind {
    pub fn of(reflection: &Reflection, class: ClassId) -> Self {
        if reflection.is_a(class, "BasePart") {
            ColdKind::Part
        } else if reflection.is_a(class, "GuiBase2d") || reflection.is_a(class, "UIComponent") {
            ColdKind::Gui
        } else {
            ColdKind::Other
        }
    }
}

/// What a script uses of an instance's members, for the first use of each in a frame ([`Touched::first_use`])
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum MemberUse {
    Read = 0,
    Write = 1,
    Call = 2,
}

/// What a member's first use takes where the CPU's caches hold nothing of it, in microseconds: client 0.751, each member's first use
/// after 96 MB of other memory were read, less an empty stretch there, the median of 24 rounds (tools/cost-parity's cold_uses probe).
/// In a game what a frame uses first costs a share of it ([`EngineUses::emptied`]). Reads: a number, a boolean or an enum 7.4 to 9.6 (Anchored
/// 8.7, Transparency 7.7, WalkSpeed 7.4, FieldOfView 7.6, a value's Value 8.0, ClockTime 8.2, Visible 8.3, MouseEnabled 9.6), a vector or a
/// UDim2 10.0 to 10.2 (Size, Position, ViewportSize; MoveDirection 8.5), a CFrame 11.2 and a camera's 10.3, a text 10.3 and 10.6
/// (Name, Text), an instance 12.7 to 13.6 (Parent, PrimaryPart, CurrentCamera, LocalPlayer) and a child by its name 12.7, a Mouse's
/// UnitRay 18.0, a rect 43 with the layout it waits for.
pub fn emptied_read(property: &str, kind: crate::reflection::ScriptType) -> f64 {
    use crate::reflection::ScriptType;
    match property {
        "AbsolutePosition" | "AbsoluteSize" | "TextBounds" => 43.0,
        "UnitRay" => 18.0,
        _ => match kind {
            ScriptType::Instance => EMPTIED_CHILD,
            ScriptType::CFrame => 10.8,
            ScriptType::String | ScriptType::Content | ScriptType::Font => 10.4,
            ScriptType::Vector3 | ScriptType::Vector2 | ScriptType::UDim2 | ScriptType::UDim | ScriptType::Color3 | ScriptType::Rect => 10.1,
            _ => 8.2,
        },
    }
}

/// [`emptied_read`]'s of an instance a member names, or a child found by its name
pub const EMPTIED_CHILD: f64 = 12.8;

/// ... of a write that changes nothing, and what one that changes the member adds: a part's CFrame 13.3 and 60.3 in all, Transparency 10.4
/// and 27.6, Text 21.3 and 43.6, Visible 9.6; changed, Color 30.6, a value's Value 18.6, a frame's Position 31.6 and
/// BackgroundTransparency 27.7, a camera's CFrame 29.5 and FieldOfView 63.6, Parent 96.8. CFrame between a part's and a camera's.
pub fn emptied_write(property: &str) -> [f64; 2] {
    let (kept, changed) = match property {
        "CFrame" => (13.3, 45.0),
        "Text" => (21.3, 43.6),
        "FieldOfView" => (11.0, 63.6),
        "Parent" => (13.0, 96.8),
        "Value" => (10.0, 18.6),
        "Position" => (11.0, 31.6),
        "Color" => (11.0, 30.6),
        _ => (10.4, 28.0),
    };
    [kept, changed - kept]
}

/// ... of a method call. What an engine path of its own costs ([`Path`]: a clone, a pivot, a query, a ray) was measured in a game and is
/// charged beside the call, which takes the plain one here.
pub fn emptied_call(method: &str) -> f64 {
    match method {
        "IsA" => 8.4,
        "IsDescendantOf" | "IsAncestorOf" => 9.1,
        "GetValue" => 10.2,
        "IsClient" | "IsServer" | "IsStudio" | "GetServerTimeNow" => 11.0,
        "GetLastInputType" => 11.9,
        "HasTag" | "GetPivot" => 13.2,
        "GetMouseLocation" | "GetPlayers" => 14.0,
        "IsKeyDown" | "GetAttribute" | "FindFirstChildWhichIsA" => 14.6,
        "FindFirstChildOfClass" => 15.5,
        "FindFirstChild" | "WaitForChild" => 16.0,
        "GetChildren" => 17.2,
        "GetExtentsSize" => 19.6,
        "GetGuiInset" => 23.2,
        "WorldToViewportPoint" | "WorldToScreenPoint" | "ViewportPointToRay" | "ScreenPointToRay" => 30.2,
        "SetAttribute" => 38.1,
        "GetTagged" => 38.4,
        "Fire" => 48.9,
        _ => 12.5,
    }
}

/// The profiler's labels a script opens ([`Touched::label`]): `debug.profilebegin`'s and `debug.setmemorycategory`'s
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Label {
    Profile,
    Memory,
}

/// A warm profile pair on a playing 0.751 client took 39.34 ns above matched empty loops for names of 6 and 120 bytes.
/// The calls and argument work already cost 24.53 ns per pair. Split the remainder between begin and end.
pub const LABEL: f64 = 7.4e-9;
/// Setting a memory category took 86 ns with the current name against 24 here, and 485 ns with a different name.
pub const MEMORY_LABEL: f64 = 62.0e-9;
pub const MEMORY_LABEL_OTHER: f64 = 453.0e-9;
/// ... and what the frame's first use of a name adds: a pair 0.68 us and a category 1.5 with another name right after one's first, 0.09
/// and 0.49 of it their hot price. A game's scheduler that labels each of its systems pays it for every one, every frame.
pub const LABEL_FIRST: f64 = 0.55e-6;
pub const MEMORY_LABEL_FIRST: f64 = 1.0e-6;

/// The key of a read that finds a child by its name rather than a member (the engine's own lookup code, whatever the name)
pub const CHILD_LOOKUP: crate::reflection::NameId = crate::reflection::NameId::MAX;

/// The first use in a frame of each of an instance's members a script reads, writes or calls, by kind: the engine's code for it
/// runs cold after the frame's render and physics steps (a rendered client of a game's lobby, Studio 0.744: one call at
/// a time right after Heartbeat resumed the probe, each on an instance of its own, the median of 42 frames, against the same
/// sequence run again in the frame on other instances; notes/macro firstprobe): a frame's first GUI property write 1.65 us more,
/// the first write of another property 1.1-1.45, a part's first writes 0.9 (Transparency) and 2.35 (CFrame), a child found by name
/// and written 2.4-2.6; the first rect read 1.5 and a plain property's 0.3; a method's first call 0.6-0.95 (FindFirstChild,
/// GetAttribute, GetPivot). A member's second use in the frame costs 0.2-0.3 more than hot and later ones 0.08: not charged.
///
/// Again in client 0.751 (four sessions, two or three of them for each of 35 reads, 43 writes and 28 calls: the frame's first use of
/// a member on a warm instance less the second, at the speed of cold code in each session): a read 0.54 us at the mean (0.12 to 1.8
/// by member), a rect or text size of a GUI object 1.35 (`FIRST_LAYOUT_READ`: AbsoluteSize 1.43, AbsolutePosition 1.19, TextBounds
/// 1.45), a write that changes the value 2.0 over 19 members (0.3 to 5.7, the frame's first GUI change among the dearest: not priced
/// apart), a method 0.95 (without Raycast, Emit, GetTagged and GetPropertyChangedSignal). A write of the value the member holds has less code to run cold: 0.55 over 24 members
/// ([`FIRST_WRITE_KEPT`]); a change later in the frame still pays the rest of [`FIRST_WRITE`].
pub const FIRST_READ: f64 = 0.5e-6;
pub const FIRST_WRITE: f64 = 1.4e-6;
pub const FIRST_WRITE_KEPT: f64 = 0.55e-6;
pub const FIRST_CALL: f64 = 0.8e-6;

/// What each of a member's first two uses in a frame costs beyond a hot one, by [`MemberUse`] (a write's: of the value the member
/// holds). The prices above are a first use less the second, and the hot prices (`READ` and the rest) come from loops of thousands, so
/// what the second use still costs over a hot loop was in neither. Client 0.751, one to three sessions a member, the second use right
/// after the first and less the same code without it, at the speed of the session's plain loops, over r-engine's price of the same: 29
/// reads 0.06 us more at the median (0.02 to 0.20), 20 writes of the value held 0.07, 20 that change it 0.195 (0.14 to 0.5; a camera's
/// FieldOfView and a part's CFrame 0.8 to 1.1), 22 calls 0.165 (0.04 to 0.24; Raycast, Emit and GetTagged 0.7 to 1.0). The third use on
/// costs what the hot prices say (ten parts' Transparency written in a row 0.24 us each, r-engine 0.27; ten Sizes read 0.05 and 0.04).
pub const AGAIN: [f64; 3] = [0.06e-6, 0.07e-6, 0.165e-6];
pub const AGAIN_CHANGED: f64 = 0.195e-6;

/// The clipped RGBA payload of an EditableImage operation, independent of the image's backing allocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageWork {
    pub bytes: u64,
    pub rows: u64,
}

impl ImageWork {
    fn since(self, earlier: Self) -> Self {
        Self { bytes: self.bytes.saturating_sub(earlier.bytes), rows: self.rows.saturating_sub(earlier.rows) }
    }

    fn plus(self, other: Self) -> Self {
        Self { bytes: self.bytes + other.bytes, rows: self.rows + other.rows }
    }
}

/// What a run's scripts asked the engine to do, counted where the work clock charges it ([`Touched::ops`]): the engine's side of
/// a cast, whatever the work clock prices it at. A profile's marks carry the counts so far (profiler::Mark::engine), so a
/// phase's are the difference of two marks'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineOps {
    /// Instances made: each instance of a Clone's copy, and each Instance.new
    pub cloned: u64,
    pub created: u64,
    /// Instances destroyed (each of a Destroy's subtree), and instances that entered the Workspace (each of the subtree a
    /// parent change took into it)
    pub destroyed: u64,
    pub entered: u64,
    /// Scripts' property writes; those that changed the value; of those, a part's in the Workspace that moved or resized it
    /// (CFrame, Position, Orientation, Rotation, Size), and an emitter's, beam's or trail's Enabled
    pub writes: u64,
    pub changed: u64,
    pub geometry: u64,
    pub toggles: u64,
    /// PivotTo on what is in the Workspace, and the parts BulkMoveTo moved
    pub pivots: u64,
    pub bulk_moved: u64,
    /// ParticleEmitter:Emit calls, and descendant queries (GetDescendants, QueryDescendants)
    pub emits: u64,
    pub queries: u64,
    pub image_write: ImageWork,
    pub image_read: ImageWork,
    pub image_draw: ImageWork,
}

impl EngineOps {
    /// Each count by name, in the order profile.json and the summary give them
    pub fn named(&self) -> [(&'static str, u64); 18] {
        [
            ("cloned", self.cloned),
            ("created", self.created),
            ("destroyed", self.destroyed),
            ("entered", self.entered),
            ("writes", self.writes),
            ("changed", self.changed),
            ("geometry", self.geometry),
            ("toggles", self.toggles),
            ("pivots", self.pivots),
            ("bulk_moved", self.bulk_moved),
            ("emits", self.emits),
            ("queries", self.queries),
            ("image_write_bytes", self.image_write.bytes),
            ("image_write_rows", self.image_write.rows),
            ("image_read_bytes", self.image_read.bytes),
            ("image_read_rows", self.image_read.rows),
            ("image_draw_bytes", self.image_draw.bytes),
            ("image_draw_rows", self.image_draw.rows),
        ]
    }

    /// The counts from `earlier` to these (a phase's, from its mark to the next)
    pub fn since(&self, earlier: &EngineOps) -> EngineOps {
        EngineOps {
            cloned: self.cloned.saturating_sub(earlier.cloned),
            created: self.created.saturating_sub(earlier.created),
            destroyed: self.destroyed.saturating_sub(earlier.destroyed),
            entered: self.entered.saturating_sub(earlier.entered),
            writes: self.writes.saturating_sub(earlier.writes),
            changed: self.changed.saturating_sub(earlier.changed),
            geometry: self.geometry.saturating_sub(earlier.geometry),
            toggles: self.toggles.saturating_sub(earlier.toggles),
            pivots: self.pivots.saturating_sub(earlier.pivots),
            bulk_moved: self.bulk_moved.saturating_sub(earlier.bulk_moved),
            emits: self.emits.saturating_sub(earlier.emits),
            queries: self.queries.saturating_sub(earlier.queries),
            image_write: self.image_write.since(earlier.image_write),
            image_read: self.image_read.since(earlier.image_read),
            image_draw: self.image_draw.since(earlier.image_draw),
        }
    }

    /// These counts and `other`'s
    pub fn plus(&self, other: &EngineOps) -> EngineOps {
        EngineOps {
            cloned: self.cloned + other.cloned,
            created: self.created + other.created,
            destroyed: self.destroyed + other.destroyed,
            entered: self.entered + other.entered,
            writes: self.writes + other.writes,
            changed: self.changed + other.changed,
            geometry: self.geometry + other.geometry,
            toggles: self.toggles + other.toggles,
            pivots: self.pivots + other.pivots,
            bulk_moved: self.bulk_moved + other.bulk_moved,
            emits: self.emits + other.emits,
            queries: self.queries + other.queries,
            image_write: self.image_write.plus(other.image_write),
            image_read: self.image_read.plus(other.image_read),
            image_draw: self.image_draw.plus(other.image_draw),
        }
    }
}

/// The kinds of work a profile keeps apart (profiler/vm.rs SPLITS), as bits of a mask: what a charge is (a cold or first-use charge,
/// the collector's, the engine's dispatch of a handler or resumption of a thread) and where its price came from (a Studio-era
/// measurement, or a price borrowed from another call: defaulted). A price with neither of the last two was measured in a client.
pub mod kind {
    pub const COLD: u8 = 1 << 0;
    pub const COLLECTOR: u8 = 1 << 1;
    pub const STUDIO: u8 = 1 << 2;
    pub const DEFAULTED: u8 = 1 << 3;
    pub const DISPATCH: u8 = 1 << 4;
}

/// Running totals of the engine's charges of each kind ([`kind`]; profiler/vm.rs SPLITS cells), beside the work clock's own total
/// (Scheduler::work and work_drained): the profile books what they moved with each instruction's work. One per engine, shared like
/// the work cell.
#[repr(C)]
#[derive(Default)]
pub struct WorkKinds {
    cells: [std::cell::Cell<f64>; 5],
}

impl WorkKinds {
    /// Adds `seconds` to each kind `mask` names
    #[inline]
    pub fn add(&self, mask: u8, seconds: f64) {
        if mask == 0 {
            return;
        }
        for (bit, cell) in self.cells.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                cell.set(cell.get() + seconds);
            }
        }
    }

    /// The cells as the VM's profile reads them (lua_profilesplit's `hostkinds`)
    pub fn as_ptr(&self) -> *const f64 {
        self.cells.as_ptr() as *const f64
    }

    /// Each kind's total so far
    pub fn totals(&self) -> [f64; 5] {
        std::array::from_fn(|bit| self.cells[bit].get())
    }
}

/// What a cold or first-use charge of the engine is for ([`Touched::cold`]): an instance's first touch in a frame (by slot; its class
/// names it in the totals), a member's first use, an engine path's first use, a class's first clone or destroy in the frame. A profile
/// keeps who paid each and whether other code touched the same thing in the frame (profiler::engine_cold): a cut of the payer leaves
/// a shared charge to the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ColdKey {
    Instance(u32, ClassId),
    Member(MemberUse, crate::reflection::NameId),
    Path(Path),
    Cloned(ClassId),
    Destroyed(ClassId),
}

/// When code last touched an instance a move carries ([`Touched::mark_moved`])
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LastTouch {
    ThisFrame,
    FrameBefore,
    Earlier,
}

/// Read-only per-class pricing tables derived solely from [`Reflection`]: shared across all engines using
/// [`Reflection::shared`] so extra clients neither allocate (~50 KB each) nor recompute them at startup.
#[derive(Default)]
#[doc(hidden)]
pub struct ClassPrices {
    /// The first-touch price of each class ([`cold_touch`]) by ClassId: [`COLD_TOUCH`] until [`Touched::set_prices`]
    #[doc(hidden)]
    pub prices: Vec<f64>,
    /// What each class's cold write extras are priced as ([`ColdKind`]), by ClassId
    #[doc(hidden)]
    pub kinds: Vec<ColdKind>,
    /// By ClassId: [`first_cloned`], [`first_destroyed`], [`clone_cold`], [`destroy_live`]
    #[doc(hidden)]
    pub class_prices: Vec<[f64; 4]>,
    /// By ClassId, whether it hangs on a part a move carries ([`Touched::moved_cold`]) and whether it is a particle emitter
    #[doc(hidden)]
    pub hangs: Vec<bool>,
    #[doc(hidden)]
    pub emitters: Vec<bool>,
    /// By ClassId, what a move inside the DataModel costs an instance of it ([`reparented`])
    #[doc(hidden)]
    pub reparented: Vec<f64>,
    /// By ClassId, what entering or leaving the DataModel costs an instance of it ([`moved`])
    #[doc(hidden)]
    pub moved: Vec<f64>,
    /// By ClassId, what cloning an instance of it costs ([`cloned`])
    #[doc(hidden)]
    pub cloned: Vec<f64>,
    /// What a member's first use takes with emptied caches, in microseconds, by the slot of its name ([`Touched::first_use`]): a read, a
    /// write that changes nothing, a call, and what a write that changes it adds ([`emptied_read`], [`emptied_write`], [`emptied_call`])
    #[doc(hidden)]
    pub emptied: [Vec<f32>; 4],
    part: Option<ClassId>,
    decal: Option<ClassId>,
    world_root: Option<ClassId>,
    pivot_to: Option<crate::reflection::NameId>,
}

/// [`ClassPrices::emptied`]: a name several classes give a member takes the first one's
fn emptied_uses(reflection: &Reflection) -> [Vec<f32>; 4] {
    let names = reflection.name_count();
    let [kept, changed] = emptied_write("");
    let mut uses = [EMPTIED_CHILD, kept, emptied_call(""), changed].map(|price| vec![price as f32; names + 1]);
    let mut known = [vec![false; names], vec![false; names]];
    for class in 0..reflection.class_count() as ClassId {
        for property in reflection.own_properties(class) {
            let name = property.name as usize;
            if !std::mem::replace(&mut known[0][name], true) {
                let text = reflection.name(property.name);
                let [kept, changed] = emptied_write(text);
                uses[0][name + 1] = emptied_read(text, property.script_type) as f32;
                uses[1][name + 1] = kept as f32;
                uses[3][name + 1] = changed as f32;
            }
        }
        for method in reflection.own_methods(class) {
            let name = method.name as usize;
            if !std::mem::replace(&mut known[1][name], true) {
                uses[2][name + 1] = emptied_call(reflection.name(method.name)) as f32;
            }
        }
    }
    uses
}

impl ClassPrices {
    #[doc(hidden)]
    pub fn build(reflection: &Reflection) -> ClassPrices {
        use crate::reflection::class_flags as cf;
        let count = reflection.class_count();
        let gui_base_2d = reflection.class_id("GuiBase2d");
        let sound = reflection.class_id("Sound");
        let particle_emitter = reflection.class_id("ParticleEmitter");
        let beam = reflection.class_id("Beam");
        let trail = reflection.class_id("Trail");
        let light = reflection.class_id("Light");
        let decal = reflection.class_id("Decal");
        let texture = reflection.class_id("Texture");
        let data_model_mesh = reflection.class_id("DataModelMesh");
        let constraint = reflection.class_id("Constraint");
        let is = |info: &crate::reflection::ClassInfo, target: Option<ClassId>| target.is_some_and(|cid| info.is_a(cid));

        let mut kinds = Vec::with_capacity(count);
        let mut prices = Vec::with_capacity(count);
        let mut class_prices = Vec::with_capacity(count);
        let mut hangs = Vec::with_capacity(count);
        let mut emitters = Vec::with_capacity(count);
        let mut reparented_tbl = Vec::with_capacity(count);
        let mut moved_tbl = Vec::with_capacity(count);
        let mut cloned_tbl = Vec::with_capacity(count);

        for class in 0..count as ClassId {
            let info = reflection.class(class);
            let flags = info.flags;
            let name = &*info.name;
            let is_part = flags & cf::BASE_PART != 0;
            let is_gui_obj = flags & cf::GUI_OBJECT != 0;
            let is_ui_comp = flags & cf::UI_COMPONENT != 0;
            let is_layer = flags & cf::LAYER_COLLECTOR != 0;
            let is_att = flags & cf::ATTACHMENT != 0;
            let is_value = flags & cf::VALUE_BASE != 0;
            let is_light = is(info, light);
            let is_mesh = is(info, data_model_mesh);
            let is_emitter = is(info, particle_emitter);

            let kind = if is_part {
                ColdKind::Part
            } else if is_ui_comp || is(info, gui_base_2d) {
                ColdKind::Gui
            } else {
                ColdKind::Other
            };
            kinds.push(kind);
            prices.push(if kind == ColdKind::Gui { COLD_TOUCH_GUI } else { COLD_TOUCH });

            let fc = 1e-6
                * match name {
                    "MeshPart" => 55.0,
                    "Model" => 32.0,
                    "Attachment" => 12.0,
                    "ParticleEmitter" => 35.0,
                    "Beam" => 11.0,
                    "Trail" => 10.0,
                    "Decal" | "Texture" => 27.0,
                    "Folder" => 7.0,
                    _ if is_part => 30.0,
                    _ if is_light => 12.0,
                    _ if is_mesh => 17.0,
                    _ if is_value => 7.0,
                    _ => 10.0,
                };
            let fd = 1e-6
                * match name {
                    "MeshPart" => 40.0,
                    "Model" => 15.0,
                    "Attachment" => 11.0,
                    "ParticleEmitter" => 11.0,
                    "Beam" => 1.0,
                    "Trail" => 4.0,
                    "Decal" | "Texture" => 6.5,
                    "Folder" => 5.5,
                    _ if is_part => 36.0,
                    _ if is_light => 14.0,
                    _ if is_mesh => 6.5,
                    _ if is_value => 5.5,
                    _ => 6.0,
                };
            let cc = 1e-6
                * match name {
                    "MeshPart" => 4.0,
                    "ParticleEmitter" => 1.8,
                    "Beam" => 1.5,
                    "Trail" => 1.7,
                    "Decal" | "Texture" => 1.9,
                    "Attachment" => 0.1,
                    _ if is_part => 1.8,
                    _ if is_mesh => 0.9,
                    _ if is_light => 0.5,
                    _ => 0.4,
                };
            let dl = 1e-6
                * match name {
                    "MeshPart" => 4.5,
                    "Model" => 1.3,
                    "Attachment" => 1.4,
                    "ParticleEmitter" => 2.1,
                    "Beam" => 0.7,
                    "Trail" => 1.0,
                    "Decal" | "Texture" => 1.6,
                    _ if is_part => 4.4,
                    _ if is_light => 2.1,
                    _ if is_mesh => 0.8,
                    _ => 0.5,
                };
            class_prices.push([fc, fd, cc, dl]);

            hangs.push(is_att || is_emitter || is(info, beam) || is(info, trail) || is_light || is(info, decal) || is(info, texture) || is_mesh);
            emitters.push(is_emitter);

            reparented_tbl.push(if is_gui_obj {
                REPARENTED_GUI_OBJECT
            } else if is_layer {
                REPARENTED_LAYER_COLLECTOR
            } else if is(info, sound) {
                REPARENTED_SOUND
            } else {
                REPARENTED_INSTANCE
            });

            moved_tbl.push(
                1e-6 * if is_part {
                    1.20
                } else if is_gui_obj {
                    0.78
                } else if is_att {
                    0.12
                } else {
                    0.055
                },
            );

            cloned_tbl.push(clone_price(info, || is_light || is(info, constraint)));
        }

        ClassPrices {
            kinds,
            prices,
            class_prices,
            hangs,
            emitters,
            reparented: reparented_tbl,
            moved: moved_tbl,
            cloned: cloned_tbl,
            part: reflection.class_id("Part"),
            decal,
            world_root: reflection.class_id("WorldRoot"),
            emptied: emptied_uses(reflection),
            pivot_to: reflection.name_id("PivotTo"),
        }
    }

    fn for_reflection(reflection: &Reflection) -> std::sync::Arc<ClassPrices> {
        static SHARED: std::sync::OnceLock<std::sync::Arc<ClassPrices>> = std::sync::OnceLock::new();
        if let Ok(shared) = Reflection::shared()
            && std::ptr::eq(&*shared, reflection)
        {
            return SHARED.get_or_init(|| std::sync::Arc::new(ClassPrices::build(reflection))).clone();
        }
        std::sync::Arc::new(ClassPrices::build(reflection))
    }

    fn empty() -> std::sync::Arc<ClassPrices> {
        static EMPTY: std::sync::OnceLock<std::sync::Arc<ClassPrices>> = std::sync::OnceLock::new();
        EMPTY.get_or_init(|| std::sync::Arc::new(ClassPrices::default())).clone()
    }
}

/// A Part that lost a group of Decals on its way out of the Workspace. Only needed until
/// the frame ends. Use the child list version so a changed group cannot inherit the price.
struct DetachedDecals {
    generation: u32,
    version: u32,
    total: usize,
    mature: usize,
}

/// The frame each instance slot was last touched in (one per engine: the scheduler owns it, the Instance API's C metamethods
/// share it like the work cell), the frame each member was last used in ([`Touched::first_use`]), each engine path and each class
/// was last cloned or destroyed in ([`Touched::first_path`]), and the frame each instance entered the Workspace in.
pub struct Touched {
    /// Twice the running frame's number, and 1 more once its render step is over ([`Touched::begin_step`]): what the stamps below hold
    frame: u32,
    stamps: Vec<u32>,
    /// By slot, 16 times that number and a bit for each [`Side`] of the instance the frame has read: kept in a game only
    /// ([`EngineUses::apart`])
    sides: Vec<u32>,
    /// By [`MemberUse`], twice the frame each member name was last used in, and 1 more once it was used again in it ([`AGAIN`]); the
    /// first slot of each is [`CHILD_LOOKUP`]'s
    members: [Vec<u32>; 3],
    /// The same of the writes that changed each member ([`Touched::first_write`])
    changed: Vec<u32>,
    /// What the place makes of the first uses' prices ([`FirstUses::engine`])
    uses: EngineUses,
    /// The profiler's labels opened so far in the frame `labels_frame` ([`Touched::label`]), by where the VM keeps the name
    labels: rustc_hash::FxHashSet<(Label, usize)>,
    labels_frame: u32,
    /// The last render or simulation step in which a client script connected to a signal.
    connected: u32,
    /// The last step in which a PreloadAsync prepared fresh registered sequences.
    sequence_batch: u32,
    /// Whether the most recent [`Touched::touch`] found its instance cold, and not made together with the one before ([`MADE_TOGETHER`])
    last_cold: bool,
    last_alone: bool,
    /// Shared per-class pricing tables ([`ClassPrices`])
    #[doc(hidden)]
    pub table: std::sync::Arc<ClassPrices>,
    /// The serial of the last instance a touch found cold ([`COLD_TOUCH_ALONE`]), and the frame it had last been touched in before
    last_serial: u32,
    last_prev: u32,
    /// The frame each [`Path`] was last used in
    paths: [u32; PATHS],
    /// Pending first detached Part copy and its joint Workspace entry price, valid only in this step.
    leaf_entry: Option<(crate::InstanceId, f64)>,
    /// By ClassId, the frame a class was last cloned and destroyed in
    cloned: Vec<u32>,
    destroyed: Vec<u32>,
    /// By slot, the frame its instance entered the Workspace in (0: not in it)
    entered: Vec<u32>,
    /// The few Parts detached with two or more mature Decals, keyed by slot.
    detached_decals: FxHashMap<u32, DetachedDecals>,
    /// The Workspace, once the world is made (entering it is [`Path::Enter`])
    pub workspace: Option<crate::InstanceId>,
    pub world_root: Option<ClassId>,
    /// PivotTo's name, priced by the method call itself ([`Touched::pivot_cold`])
    pub pivot_to: Option<crate::reflection::NameId>,
    /// The instance the PivotTo being priced moves (lua/instance.rs pivot_cold), until the engine's Luau writes it: that write
    /// changes a part as a script's would ([`part_changes`]), where each part a PivotTo carries counts one change
    pub pivot_root: Option<crate::InstanceId>,
    /// How many parts the PivotTo being priced carries that the frame before touched and this one had not ([`Touched::pivot_again`])
    pub pivot_parts: u32,
    /// What the run's scripts have asked the engine to do so far ([`EngineOps`], [`Touched::count`]), and the scheduler's mute:
    /// above 0 while the engine's own Luau prices a whole call (Scheduler::muted), whose inner operations are not counted
    ops: EngineOps,
    muted: std::rc::Rc<std::cell::Cell<u32>>,
    /// The engine's charges by kind (Scheduler::kinds): the cold ones are booked there as they are priced
    work_kinds: Option<std::rc::Rc<WorkKinds>>,
    /// A profile keeps who paid each cold charge and what else touched its object (profiler::engine_cold)
    pub profiling: bool,
}

impl Touched {
    /// `muted`: the scheduler's mute (Scheduler::muted). Kind totals are attached only while a work profile runs.
    pub fn new(muted: std::rc::Rc<std::cell::Cell<u32>>) -> Self {
        Touched {
            frame: 1 << 1,
            stamps: Vec::new(),
            sides: Vec::new(),
            members: [Vec::new(), Vec::new(), Vec::new()],
            changed: Vec::new(),
            uses: SMALL_PLACE.engine,
            labels: Default::default(),
            labels_frame: 0,
            connected: 0,
            sequence_batch: 0,
            last_cold: false,
            last_alone: false,
            table: ClassPrices::empty(),
            last_serial: 0,
            last_prev: 0,
            paths: [0; PATHS],
            leaf_entry: None,
            cloned: Vec::new(),
            destroyed: Vec::new(),
            entered: Vec::new(),
            detached_decals: FxHashMap::default(),
            workspace: None,
            world_root: None,
            pivot_to: None,
            pivot_root: None,
            pivot_parts: 0,
            ops: EngineOps::default(),
            muted,
            work_kinds: None,
            profiling: false,
        }
    }

    /// Starts (`Some`) or ends (`None`) the booking of cold charges by kind and by payer: a work profile does it while it steps
    #[doc(hidden)]
    pub fn profile_work(&mut self, kinds: Option<std::rc::Rc<WorkKinds>>) {
        self.profiling = kinds.is_some();
        self.work_kinds = kinds;
    }

    /// Books a cold or first-use charge of `seconds` that the caller adds to its price: the cold kind of the engine's charges, and while a
    /// profile steps, who paid it for `key` (profiler::engine_cold). Nothing while the engine's own Luau prices a whole call (its charges
    /// are dropped). Returns the charge.
    /// (these hooks run in every engine call: inline they are a flag test, and what a profile keeps is out of line, as their bodies
    /// inline cost an unprofiled engine call 5 % in cycle measurements)
    #[inline]
    pub fn cold(&mut self, seconds: f64, key: ColdKey) -> f64 {
        // (kinds and attributions are a profile's: nothing to keep when none steps)
        if self.profiling {
            self.cold_profiled(seconds, key);
        }
        seconds
    }

    #[cold]
    #[inline(never)]
    fn cold_profiled(&self, seconds: f64, key: ColdKey) {
        let Some(totals) = &self.work_kinds else { return };
        if seconds > 0.0 && self.muted.get() == 0 {
            totals.add(kind::COLD, seconds);
            crate::profiler::attribution::engine_cold(key, seconds);
        }
    }

    /// Books the kinds of a charge of `seconds` the caller makes (a Studio-era or a borrowed price: [`kind`] bits); nothing while the
    /// engine's own Luau prices a whole call
    #[inline]
    pub fn book_kinds(&self, kinds: u8, seconds: f64) {
        if self.profiling {
            self.book_kinds_profiled(kinds, seconds);
        }
    }

    #[cold]
    #[inline(never)]
    fn book_kinds_profiled(&self, kinds: u8, seconds: f64) {
        let Some(totals) = &self.work_kinds else { return };
        if kinds != 0 && seconds != 0.0 && self.muted.get() == 0 {
            totals.add(kinds, seconds);
        }
    }

    /// [`book_kinds`](Self::book_kinds) of kinds worked out only while a profile keeps them (a lookup by class or name)
    #[inline]
    pub fn book_kinds_with(&self, seconds: f64, kinds: impl FnOnce() -> u8) {
        if self.profiling {
            self.book_kinds_profiled(kinds(), seconds);
        }
    }

    /// Code touched `key`'s object again in this frame (a profile tells a charge other code shared: profiler::engine_touch)
    #[inline]
    fn seen(&self, key: ColdKey) {
        if self.profiling {
            Self::seen_profiled(key);
        }
    }

    #[cold]
    #[inline(never)]
    fn seen_profiled(key: ColdKey) {
        crate::profiler::attribution::engine_touch(key);
    }

    /// Counts an engine operation a script asked for ([`EngineOps`]). Not while the engine's own Luau prices a whole call: a
    /// PivotTo's GetDescendants and its parts' CFrame writes are the pivot's, as the work clock drops their charges.
    #[inline]
    pub fn count(&mut self, add: impl FnOnce(&mut EngineOps)) {
        if self.muted.get() == 0 {
            add(&mut self.ops);
        }
    }

    /// What the run's scripts have asked the engine to do so far
    pub fn ops(&self) -> EngineOps {
        self.ops
    }

    /// The first uses cost what they do in this place ([`place_of`]) from here on.
    pub fn set_place(&mut self, place: u64) {
        self.uses = FirstUses::at(place).engine;
    }

    /// What opening the profiler's label `name` (where the VM keeps the string) adds beyond the call: [`LABEL`] or [`MEMORY_LABEL`], for a
    /// memory category that is not the thread's own already [`MEMORY_LABEL_OTHER`], and the first of its name in the frame
    /// [`LABEL_FIRST`] or [`MEMORY_LABEL_FIRST`].
    pub fn label(&mut self, label: Label, name: usize, other: bool) -> f64 {
        if self.labels_frame != self.frame {
            self.labels_frame = self.frame;
            self.labels.clear();
        }
        let (hot, first, path) = match label {
            Label::Profile => (LABEL, LABEL_FIRST, Path::Label),
            Label::Memory => (if other { MEMORY_LABEL_OTHER } else { MEMORY_LABEL }, MEMORY_LABEL_FIRST, Path::MemoryLabel),
        };
        if self.labels.insert((label, name)) { hot + self.cold(first * self.uses.label, ColdKey::Path(path)) } else { hot }
    }

    /// Prices each class's first touch ([`cold_touch`]), cold writes ([`ColdKind`]) and its share of a frame's first clones and destroys.
    pub fn set_prices(&mut self, reflection: &Reflection) {
        self.table = ClassPrices::for_reflection(reflection);
        self.world_root = self.table.world_root;
        self.pivot_to = self.table.pivot_to;
    }

    /// What the frame's first use of `path` adds ([`PATH_FIRST`]); later uses in the frame nothing.
    #[inline]
    pub fn first_path(&mut self, path: Path) -> f64 {
        self.first_path_at(path, PATH_FIRST[path as usize])
    }

    /// Before stamping the first Clone, check the last Part clone and Workspace entry together.
    /// Studio 0.751.0.7511587, three playing clients. Interpolate the joint cold premium
    /// between the measured gaps only. Enter and EnterPart were never varied separately.
    #[doc(hidden)]
    pub fn first_leaf_copy(&mut self, copy: crate::InstanceId, class: ClassId) {
        let prior = self.paths[Path::EnterPart as usize];
        if prior == 0 || self.cloned.get(class as usize) != Some(&prior) || !self.path_cold(Path::Enter) {
            return;
        }
        let gap = (self.frame >> 1).saturating_sub(prior >> 1);
        let ns = match gap {
            1..=3 => 9050.0 + f64::from(gap - 1) * 450.0,
            4..=5 => 9950.0 + f64::from(gap - 3) * 950.0,
            6..=9 => 11850.0 + f64::from(gap - 5) * 1187.5,
            _ => return,
        };
        self.leaf_entry = Some((copy, ns * 1e-9));
    }

    /// The first entry spends the shared stamps even if it is the paired copy.
    #[doc(hidden)]
    pub fn workspace_entry(&mut self, id: crate::InstanceId, has_part: bool, bare_root: bool) -> f64 {
        if let Some((copy, price)) = self.leaf_entry.take()
            && copy == id && has_part && bare_root
        {
            return self.first_path_at(Path::Enter, price) + self.first_path_at(Path::EnterPart, 0.0);
        }
        let mut first = self.first_path(Path::Enter);
        if has_part {
            first += self.first_path(Path::EnterPart);
        }
        first
    }

    /// Studio 0.751 playing client. The first ready load at Heartbeat minus its immediate
    /// repeat, less the caller difference in the same probes. Keep one stamp for all loads.
    #[inline]
    pub fn first_sequence_track_path(&mut self, ready_at_heartbeat: bool) -> f64 {
        if ready_at_heartbeat {
            self.first_path_at(Path::SequenceTrack, 5.5565e-6)
        } else {
            self.first_path(Path::SequenceTrack)
        }
    }

    /// Whether an earlier PreloadAsync of this step prepared fresh registered sequences. Stamps the step.
    #[doc(hidden)]
    pub fn later_sequence_batch(&mut self) -> bool {
        std::mem::replace(&mut self.sequence_batch, self.frame) == self.frame
    }

    #[doc(hidden)]
    pub fn first_destroy_path(&mut self, scope: DestroyScope<'_>) -> f64 {
        if matches!(scope, DestroyScope::Fresh(_) | DestroyScope::Clear(_)) {
            self.first_path_at(Path::Destroy, 1950e-9)
        } else {
            self.first_path(Path::Destroy)
        }
    }

    #[inline]
    fn first_path_at(&mut self, path: Path, price: f64) -> f64 {
        let stamp = &mut self.paths[path as usize];
        if *stamp == self.frame {
            self.seen(ColdKey::Path(path));
            0.0
        } else {
            *stamp = self.frame;
            self.cold(price, ColdKey::Path(path))
        }
    }

    /// A Parent change involving the DataModel warms the same path. Its own price already covers that work.
    #[inline]
    pub fn first_parent(&mut self, loose: bool) -> f64 {
        if loose {
            self.first_path(Path::LooseParent)
        } else {
            self.paths[Path::LooseParent as usize] = self.frame;
            0.0
        }
    }

    /// Whether the frame has not used `path` yet
    #[inline]
    pub fn path_cold(&self, path: Path) -> bool {
        self.paths[path as usize] != self.frame
    }

    fn class_price(&self, class: ClassId, which: usize) -> f64 {
        self.table.class_prices.get(class as usize).map_or(0.0, |prices| prices[which])
    }

    /// What a cold instance of `class` adds when a move carries it: `part` for a part, `attached` for what hangs on one (an
    /// attachment, an emitter, a beam, a trail, a light, a decal, a mesh), nothing for a model or folder.
    pub fn moved_cold(&self, class: ClassId, part: f64, attached: f64) -> f64 {
        match self.kind(class) {
            ColdKind::Part => part,
            _ if self.table.hangs.get(class as usize).copied().unwrap_or(false) => attached,
            _ => 0.0,
        }
    }

    /// What a PivotTo that moved `moved` parts by themselves and `carried` with their assembly adds for those the frame before touched
    /// too and this one had not ([`PIVOT_AGAIN_MOVED`], [`PIVOT_AGAIN_CARRIED`]), counted before it moved any.
    pub fn pivot_again(&mut self, moved: f64, carried: f64) -> f64 {
        let again = f64::from(std::mem::take(&mut self.pivot_parts));
        let all = moved + carried;
        if again == 0.0 || all == 0.0 {
            return 0.0;
        }
        let seconds = (again / all).min(1.0) * (moved * PIVOT_AGAIN_MOVED + carried * PIVOT_AGAIN_CARRIED);
        self.cold(seconds, ColdKey::Path(Path::Pivot))
    }

    /// Whether `class` is an emitter BulkMoveTo's cold parts carry (`BULK_COLD_EMITTER`)
    pub fn is_emitter(&self, class: ClassId) -> bool {
        self.table.emitters.get(class as usize).copied().unwrap_or(false)
    }

    /// What one instance of a template being cloned adds: its class's first clone in the frame ([`first_cloned`]) and, when no code
    /// touched it in this frame, a cold template's read ([`clone_cold`]); marks it touched. `cold` says it for the root, which the
    /// call itself touched. `warm_emitters` counts only already touched emitters copied by this call.
    pub fn cloned_source(&mut self, index: u32, class: ClassId, cold: Option<bool>, warm_emitters: &mut usize) -> f64 {
        self.cloned_in_tree(index, class, cold, warm_emitters, None)
    }

    /// Pass the reflection for a detached effects tree. Source reads and class stamps stay shared.
    #[doc(hidden)]
    pub fn cloned_in_tree(&mut self, index: u32, class: ClassId, cold: Option<bool>, warm_emitters: &mut usize, effects: Option<&Reflection>) -> f64 {
        let mut price = 0.0;
        let slot = class as usize;
        if self.cloned.len() <= slot {
            self.cloned.resize(slot + 1, 0);
        }
        if self.cloned[slot] != self.frame {
            self.cloned[slot] = self.frame;
            let first = match effects.map(|r| &*r.class(class).name) {
                Some("Model") => 5600e-9,
                Some("Attachment") => 5150e-9,
                Some("ParticleEmitter") => 8700e-9,
                Some("Beam") => 7100e-9,
                _ => self.class_price(class, 0),
            };
            price += self.cold(first, ColdKey::Cloned(class));
        } else {
            self.seen(ColdKey::Cloned(class));
        }
        let marked = self.mark(index);
        if cold.unwrap_or(marked) {
            price += self.cold(self.class_price(class, 2), ColdKey::Instance(index, class));
        } else {
            self.seen(ColdKey::Instance(index, class));
            if self.is_emitter(class) {
                *warm_emitters += 1;
                if *warm_emitters > WARM_EMITTERS {
                    price += self.class_price(class, 2);
                }
            }
        }
        price
    }

    /// What destroying one instance adds: its class's first destroy in the frame ([`first_destroyed`]) and, when it has been in the
    /// Workspace since an earlier frame, the engine's work it undoes ([`destroy_live`]). Clears its Workspace stamp.
    pub fn destroyed(&mut self, index: u32, class: ClassId) -> f64 {
        self.destroyed_with_leaf(index, class, None)
    }

    /// Pass the reflection only for a playing Studio client's initially parentless, childless root.
    /// Both placements share one stamp. Look up the measured class only on its first destroy.
    #[doc(hidden)]
    pub fn destroyed_with_leaf(&mut self, index: u32, class: ClassId, leaf: Option<&Reflection>) -> f64 {
        self.destroyed_in(index, class, leaf.map_or(DestroyScope::Ordinary, DestroyScope::Loose))
    }

    /// The root's detach takes all live stamps. Read its age first, without spending a stamp
    /// until begin_destroy has succeeded. ClearAllChildren starts one branch per direct child.
    #[doc(hidden)]
    pub fn destroy_scope<'a>(&self, index: u32, reflection: &'a Reflection, clear: bool) -> DestroyScope<'a> {
        match self.entered.get(index as usize).copied().unwrap_or(0) {
            0 => DestroyScope::Ordinary,
            stamp if self.mature(stamp) => DestroyScope::Mature(reflection),
            _ if clear => DestroyScope::Clear(reflection),
            _ => DestroyScope::Fresh(reflection),
        }
    }

    #[doc(hidden)]
    pub fn destroyed_in(&mut self, index: u32, class: ClassId, scope: DestroyScope<'_>) -> f64 {
        let mut price = 0.0;
        let slot = class as usize;
        if self.destroyed.len() <= slot {
            self.destroyed.resize(slot + 1, 0);
        }
        if self.destroyed[slot] != self.frame {
            self.destroyed[slot] = self.frame;
            let first = scope.first(class, self.class_price(class, 1));
            price += self.cold(first, ColdKey::Destroyed(class));
        } else {
            self.seen(ColdKey::Destroyed(class));
        }
        price + self.take_live(index, class)
    }

    /// Adjustment to the individual live prices, before walking this Part's children. Only an intact
    /// group detached and destroyed in the same frame has a second charge. Allocate no history until
    /// a mature group actually detaches. The slot generation prevents an arena reuse from inheriting it.
    #[doc(hidden)]
    pub fn part_decals(
        &mut self,
        host: crate::InstanceId,
        class: ClassId,
        version: u32,
        children: impl Iterator<Item = (u32, ClassId)>,
        destroy: bool,
    ) -> f64 {
        if self.table.part != Some(class) {
            return 0.0;
        }
        let Some(decal) = self.table.decal else { return 0.0 };
        let mut total = 0;
        let mut count = 0usize;
        for (index, kind) in children {
            if kind == decal {
                total += 1;
                count += usize::from(self.entered.get(index as usize).is_some_and(|&stamp| self.mature(stamp)));
            }
        }
        // Studio client 0.751: detaching a group costs about 0.2 us per extra Decal. Destroy
        // costs about 16 ns per pair on one Part, even across faces. See the work-clock notes.
        let saved = count.saturating_sub(1) as f64 * (self.class_price(decal, 3) - 0.2e-6);
        if !destroy {
            if count > 1 {
                self.detached_decals.insert(host.index, DetachedDecals { generation: host.generation, version, total, mature: count });
            }
            return -saved;
        }
        if !self.detached_decals.is_empty()
            && let Some(group) = self.detached_decals.remove(&host.index)
            && group.generation == host.generation && group.version == version
        {
            // A replicated Destroy may defer some children. Count only known mature Decals in this call.
            count = group.mature.saturating_sub(group.total.saturating_sub(total));
        }
        let pairs = count as f64 * count.saturating_sub(1) as f64 / 2.0;
        pairs * 16e-9 - saved
    }

    #[inline]
    fn mature(&self, stamp: u32) -> bool {
        stamp != 0 && stamp >> 1 != self.frame >> 1
    }

    /// Only the root of a clear, still a leaf when it leaves Workspace. Check before crossing consumes the stamp.
    #[doc(hidden)]
    pub fn fresh_clear_part(&self, index: u32, class: ClassId) -> bool {
        self.table.part == Some(class) && self.entered.get(index as usize).is_some_and(|&stamp| stamp != 0 && !self.mature(stamp))
    }

    /// The first exit takes this, including the detach inside Destroy. A later destruction of
    /// the detached instance cannot take it a second time.
    #[inline]
    fn take_live(&mut self, index: u32, class: ClassId) -> f64 {
        let Some(slot) = self.entered.get_mut(index as usize) else { return 0.0 };
        let entered = std::mem::take(slot);
        if self.mature(entered) { self.class_price(class, 3) } else { 0.0 }
    }

    /// The per-instance move price at the DataModel edge. On an aged Workspace exit the client
    /// spends most of the extra time at Parent = nil, even with a delay before Destroy.
    /// Moves within the DataModel have their own world and placement prices.
    #[inline]
    pub fn crossing(&mut self, reflection: &Reflection, index: u32, class: ClassId, placed_now: Option<bool>) -> f64 {
        let price = self.moved(reflection, class);
        match placed_now {
            Some(false) => price + self.take_live(index, class),
            Some(true) => {
                self.set_entered(index, true);
                price
            }
            None => {
                if !self.detached_decals.is_empty() && self.table.part == Some(class) {
                    self.detached_decals.remove(&index);
                }
                price
            }
        }
    }

    /// The instance in slot `index` entered the Workspace (`inside`) or left it.
    pub fn set_entered(&mut self, index: u32, inside: bool) {
        if !self.detached_decals.is_empty() {
            self.detached_decals.remove(&index);
        }
        let slot = index as usize;
        if self.entered.len() <= slot {
            if !inside {
                return;
            }
            self.entered.resize(slot + 1 + slot / 2, 0);
        }
        self.entered[slot] = if inside { self.frame } else { 0 };
    }

    /// Whether the instance the last cold touch found had been touched in the frame before (moved every frame: [`Touched::mark_moved`])
    pub fn last_cold_was_recent(&self) -> bool {
        (self.last_prev >> 1) + 1 >= self.frame >> 1
    }

    /// Marks the instance in slot `index` touched in this frame without a price; when code touched it last (a part a script moves every
    /// frame keeps much of the engine's state for it warm: `PIVOT_COLD_PART` and `PIVOT_AGAIN_PART`, `BULK_COLD_PART` and after).
    #[inline]
    pub fn mark_moved(&mut self, index: u32) -> LastTouch {
        let slot = index as usize;
        if self.stamps.len() <= slot {
            self.stamps.resize(slot + 1 + slot / 2, 0);
        }
        let last = std::mem::replace(&mut self.stamps[slot], self.frame);
        if last == self.frame {
            LastTouch::ThisFrame
        } else if (last >> 1) + 1 >= self.frame >> 1 {
            LastTouch::FrameBefore
        } else {
            LastTouch::Earlier
        }
    }

    /// Marks the instance in slot `index` touched in this frame without a price; whether it was cold.
    #[inline]
    pub fn mark(&mut self, index: u32) -> bool {
        let slot = index as usize;
        if self.stamps.len() <= slot {
            self.stamps.resize(slot + 1 + slot / 2, 0);
        }
        if self.stamps[slot] == self.frame {
            false
        } else {
            self.stamps[slot] = self.frame;
            true
        }
    }

    /// Instance.new starts with no children or attributes. Any it already has on the first
    /// read in this step were just written. A Clone can start with both already populated.
    #[inline]
    pub fn made(&mut self, index: u32) {
        self.mark(index);
        if self.sides_apart() {
            let fresh = (1 << Side::Children as u32) | (1 << Side::Attributes as u32);
            *self.side_stamp(index) = (self.frame << 4) | fresh;
        }
    }

    #[inline]
    fn side_stamp(&mut self, index: u32) -> &mut u32 {
        let slot = index as usize;
        if self.sides.len() <= slot {
            self.sides.resize(slot + 1 + slot / 2, 0);
        }
        &mut self.sides[slot]
    }

    /// Adding the first entry just touched this list or map, even on an older instance.
    #[inline]
    pub fn populated(&mut self, index: u32, side: Side) {
        if self.sides_apart() {
            self.warm_side(index, side);
        }
    }

    #[inline]
    fn warm_side(&mut self, index: u32, side: Side) -> bool {
        let (now, bit) = (self.frame << 4, 1 << side as u32);
        let stamp = self.side_stamp(index);
        let read = if *stamp & !15 == now { *stamp } else { now };
        *stamp = read | bit;
        read & bit != 0
    }

    /// What `class`'s cold write extras are priced as (`cold_write_extra`)
    #[inline]
    pub fn kind(&self, class: ClassId) -> ColdKind {
        self.table.kinds.get(class as usize).copied().unwrap_or(ColdKind::Other)
    }

    /// What a move inside the DataModel costs an instance of `class` ([`reparented`])
    #[inline]
    pub fn reparented(&self, class: ClassId) -> f64 {
        self.table.reparented.get(class as usize).copied().unwrap_or(REPARENTED_INSTANCE)
    }

    /// What entering or leaving the DataModel costs an instance of `class` ([`moved`])
    #[inline]
    pub fn moved(&self, reflection: &Reflection, class: ClassId) -> f64 {
        match self.table.moved.get(class as usize) {
            Some(&price) => price,
            None => moved(reflection, class),
        }
    }

    /// What cloning an instance of `class` costs ([`cloned`])
    #[inline]
    pub fn cloned(&self, reflection: &Reflection, class: ClassId) -> f64 {
        match self.table.cloned.get(class as usize) {
            Some(&price) => price,
            None => cloned(reflection, class),
        }
    }

    /// Whether the most recent touch found its instance cold (a SetAttribute's namecall touches before its body runs); asking clears it,
    /// so a later call that did no touch of its own (an engine-internal SetAttribute) never inherits it.
    pub fn take_last_cold(&mut self) -> bool {
        std::mem::take(&mut self.last_cold)
    }

    /// What the operation that just touched instance `index` adds for reading a `side` of it beyond what the touch did, if the touch found
    /// the instance cold and alone (`COLD_PLACE`), or in a game if no operation of the frame has read that side ([`EngineUses::apart`]);
    /// asked once a touch.
    #[inline]
    pub fn alone_more(&mut self, seconds: f64, index: u32, class: ClassId, side: Side) -> f64 {
        let alone = std::mem::take(&mut self.last_alone);
        if self.uses.apart == 0.0 {
            return if alone { self.cold(seconds * self.uses.more, ColdKey::Instance(index, class)) } else { 0.0 };
        }
        if self.warm_side(index, side) {
            return 0.0;
        }
        self.cold(seconds * if alone { self.uses.more } else { self.uses.apart }, ColdKey::Instance(index, class))
    }

    /// Whether a side of an instance costs its first read in a frame though the instance itself was touched before ([`EngineUses::apart`])
    #[inline]
    pub fn sides_apart(&self) -> bool {
        self.uses.apart != 0.0
    }

    /// Connect and Once prime the other signals and coroutines in the same step.
    pub fn first_connection(&mut self) -> f64 {
        // Preserve the original seconds-returning API. Signal dispatch prices the transition in Motion.
        if self.mark_connection() { 7.0e-6 } else { 0.0 }
    }

    #[inline]
    #[doc(hidden)]
    pub fn mark_connection(&mut self) -> bool {
        if self.connected == self.frame || self.muted.get() != 0 {
            return false;
        }
        self.connected = self.frame;
        true
    }

    /// Frame `frame` begins (every instance is cold again); a profile settles the frame's cold charges.
    pub fn begin_frame(&mut self, frame: u64) {
        self.frame = (frame as u32 + 1) << 1;
        self.leaf_entry = None;
        self.detached_decals.clear();
        if self.profiling {
            crate::profiler::attribution::engine_frame();
        }
    }

    /// The running frame goes on after its render step ([`cold_step`]): every instance, member and path is cold again.
    pub fn begin_step(&mut self) {
        self.frame |= 1;
        self.leaf_entry = None;
        if self.profiling {
            crate::profiler::attribution::engine_step();
        }
    }

    /// What a script's use of member `name` (a read, a write or a method call) adds for the engine's code being cold: its first use in
    /// the frame costs [`FIRST_READ`], [`FIRST_WRITE_KEPT`] or [`FIRST_CALL`], it and the second [`AGAIN`] each, later ones nothing. A read
    /// that finds a child passes [`CHILD_LOOKUP`]; a write goes through [`Touched::first_write`]. In a game a first use costs a share of what
    /// it takes with emptied caches instead ([`EngineUses`]).
    #[inline]
    pub fn first_use(&mut self, kind: MemberUse, name: crate::reflection::NameId) -> f64 {
        self.first_use_with(kind, name, || 0.0)
    }

    /// Only the first use runs the member's extra code. The second pays just [`AGAIN`].
    #[inline]
    #[doc(hidden)]
    pub fn first_use_with(&mut self, kind: MemberUse, name: crate::reflection::NameId, extra: impl FnOnce() -> f64) -> f64 {
        // (every engine call takes this: a profile's bookkeeping is a separate instantiation, out of line)
        if self.profiling { self.first_use_profiled(kind, name, extra) } else { self.first_use_in::<false>(kind, name, extra) }
    }

    #[cold]
    #[inline(never)]
    fn first_use_profiled(&mut self, kind: MemberUse, name: crate::reflection::NameId, extra: impl FnOnce() -> f64) -> f64 {
        self.first_use_in::<true>(kind, name, extra)
    }

    #[inline]
    fn first_use_in<const PROFILE: bool>(&mut self, kind: MemberUse, name: crate::reflection::NameId, extra: impl FnOnce() -> f64) -> f64 {
        let price = [FIRST_READ, FIRST_WRITE_KEPT, FIRST_CALL][kind as usize];
        let again = AGAIN[kind as usize] * self.uses.again;
        let first = self.frame << 1;
        let stamps = &mut self.members[kind as usize];
        let slot = if name == CHILD_LOOKUP { 0 } else { name as usize + 1 };
        if stamps.len() <= slot {
            stamps.resize(slot + 1 + slot / 2, 0);
        }
        if stamps[slot] == first | 1 {
            if PROFILE {
                Self::seen_profiled(ColdKey::Member(kind, name));
            }
            0.0
        } else {
            let second = stamps[slot] == first;
            stamps[slot] = first | u32::from(second);
            let price = if second { again } else { self.uses.first(price + again + extra(), kind, self.emptied(kind as usize, slot)) };
            if PROFILE {
                self.cold_profiled(price, ColdKey::Member(kind, name));
            }
            price
        }
    }

    /// What the first use of the member in `slot` takes with emptied caches ([`ClassPrices::emptied`]), in seconds
    #[inline]
    fn emptied(&self, kind: usize, slot: usize) -> f64 {
        1e-6 * f64::from(self.table.emptied[kind].get(slot).copied().unwrap_or_default())
    }

    /// What a script's write of member `name` adds for the engine's code being cold: the frame's first write of it
    /// [`FIRST_WRITE_KEPT`], and the first one that changes it the rest of [`FIRST_WRITE`]; the first two of each [`AGAIN`] and the rest
    /// of [`AGAIN_CHANGED`].
    #[inline]
    pub fn first_write(&mut self, name: crate::reflection::NameId, changed: bool) -> f64 {
        let first = self.first_use(MemberUse::Write, name);
        if !changed {
            return first;
        }
        let slot = name as usize;
        if self.changed.len() <= slot {
            self.changed.resize(slot + 1 + slot / 2, 0);
        }
        let frame = self.frame << 1;
        if self.changed[slot] == frame | 1 {
            return first;
        }
        let second = self.changed[slot] == frame;
        self.changed[slot] = frame | u32::from(second);
        let again = (AGAIN_CHANGED - AGAIN[MemberUse::Write as usize]) * self.uses.again;
        let rest = if second { again } else { self.uses.first(FIRST_WRITE - FIRST_WRITE_KEPT + again, MemberUse::Write, self.emptied(3, slot + 1)) };
        first + self.cold(rest, ColdKey::Member(MemberUse::Write, name))
    }

    /// The first-touch price of `class` ([`cold_touch`]) if the instance in slot `index` has not been touched in this frame, else 0;
    /// marks it touched. A part or other non-GUI instance not made together with the last instance a touch found cold (`serial`, its
    /// creation order: [`MADE_TOGETHER`]) pays [`COLD_TOUCH_ALONE`].
    #[inline]
    pub fn touch(&mut self, index: u32, class: ClassId, serial: u32) -> f64 {
        self.method_touch(index, class, serial, false)
    }

    #[doc(hidden)]
    #[inline]
    pub fn method_touch(&mut self, index: u32, class: ClassId, serial: u32, tween_play: bool) -> f64 {
        // (every engine call takes this: a profile's bookkeeping is a separate instantiation, out of line)
        if self.profiling { self.touch_profiled(index, class, serial, tween_play) } else { self.touch_in::<false>(index, class, serial, tween_play) }
    }

    #[cold]
    #[inline(never)]
    fn touch_profiled(&mut self, index: u32, class: ClassId, serial: u32, tween_play: bool) -> f64 {
        self.touch_in::<true>(index, class, serial, tween_play)
    }

    #[inline]
    fn touch_in<const PROFILE: bool>(&mut self, index: u32, class: ClassId, serial: u32, tween_play: bool) -> f64 {
        let slot = index as usize;
        if self.stamps.len() <= slot {
            self.stamps.resize(slot + 1 + slot / 2, 0);
        }
        if self.stamps[slot] == self.frame {
            self.last_cold = false;
            self.last_alone = false;
            if PROFILE {
                Self::seen_profiled(ColdKey::Instance(index, class));
            }
            0.0
        } else {
            self.last_prev = std::mem::replace(&mut self.stamps[slot], self.frame);
            self.last_cold = true;
            // (0 apart: the one instance a frame touches, touched again in the next)
            let together = matches!(serial.abs_diff(self.last_serial), 1..=MADE_TOGETHER);
            self.last_serial = serial;
            self.last_alone = !together;
            let price = self.table.prices.get(class as usize).copied().unwrap_or(COLD_TOUCH);
            let price = if together || price != COLD_TOUCH { price * self.uses.together } else { COLD_TOUCH_ALONE * self.uses.alone };
            // Play led the measured sequence. Its extra cost is on the first touch, not on a warm replay.
            let price = if tween_play { price - TWEEN_PLAY_SAVING } else { price };
            if PROFILE {
                self.cold_profiled(price, ColdKey::Instance(index, class));
            }
            price
        }
    }
}

// Second pass (2026-10-23): the instance operations are priced from an op_cost probe, one body run in
// Studio and in r-engine, the median of seven rounds less an empty loop, in an empty test place (edit) and in
// a lobby playtest's client (a game's real runtime, the figures used
// where they differ; a property write in a running place costs about 60 % of an edit write). Every figure
// below that says "client" is that bench's number.
//
// Third pass (2026-11-07): "the parity bench" is tools/cost-parity, whose workloads run unchanged in r-engine and in a rendered client of a
// game's match place in Roblox (Studio 0.744.0.7441077, Deferred signals, two sessions, the median of 9 rounds), each figure less
// the Luau around the call at these prices (fit.py residuals). A third of its rows, chosen by a hash of their names, is held out: no
// price is set from them, and a figure quoted from one says so. Studio playtest clients, where most prices were measured before, read
// many engine calls 1.3-4x dearer: their Explorer, Properties window and script debugger listen to the DataModel.

/// A property write nothing in the engine reacts to, and a write of the value it holds (client: CFrame written
/// to what it holds 52 ns, Bone.Transform and Motor6D.Transform 55-68 ns)
pub const WRITE_QUIET: f64 = 0.055e-6;

/// A method call the table below does not name, beyond the Luau around it (the parity bench, its whole-corpus sessions: FindFirstChild's
/// first of 20 children 58 ns, FindFirstAncestorOfClass 60; a Studio playtest client read 45 over the Luau of the older prices)
pub const CALL: f64 = 0.058e-6;

pub const JSON_CALL: f64 = 0.35e-6;

/// An instance destroyed, beyond leaving the DataModel ([`moved`]): a Folder out of the tree 0.41 us with the call, in the parity bench.
/// The Studio capture's 1.0 (a grass patch 4.9 us an instance with its leaving) had the Explorer's work in it.
pub const DESTROYED: f64 = 0.32e-6;

// Playing Studio client 0.751.0.7511587, three sessions. Residuals after matched traversal.
// Clear's second-pass 40 to 80 slope fell from 2199.175 to 1523.750 ns per freshly placed Part.
#[doc(hidden)]
pub const CLEAR_PART_SAVING: f64 = 675.425e-9;
// Play and Cancel at 80, Destroy at 40. Leave the member, path and class stamps alone.
const TWEEN_PLAY_SAVING: f64 = 109.837e-9;
#[doc(hidden)]
pub const TWEEN_CANCEL: f64 = CALL - 18.025e-9;
#[doc(hidden)]
pub const TWEEN_DESTROY_SAVING: f64 = 123.650e-9;

/// One element of a list a method returns (the parity bench: GetChildren of 20 0.34 us,
/// GetDescendants of 110 1.94 us; EditableMesh GetFaces and GetColors 0.01-0.02 us an id in a Studio capture)
pub const LISTED: f64 = 0.0135e-6;

/// Beyond the method dispatch. Studio 0.751, median of three client runs with 0, 1 and 4 tags:
/// 112, 379 and 840 ns including loop work, against 83 ns at every size here.
pub fn get_tags_extra(count: usize) -> f64 {
    if count == 0 { 29e-9 } else { 142e-9 + count as f64 * 154e-9 }
}

pub const RAY_CROSSED: f64 = 0.0424e-6;

/// An entry of Camera:GetPartsObscuringTarget's or GetLargestCutoffDistance's ignore list read (world/mod.rs ignore_list), in a
/// playing client (Studio 0.747, a headless client; os.clock around 10 to 200 calls in pcall, the median of 15 less
/// a pcall of an empty function, lists of 0 to 10,000 parts, two sessions): an Instance 19 ns on a GetPartsObscuringTarget that
/// goes on and 25 on a GetLargestCutoffDistance (10 when the points after the list raise), a nil hole 46 and 48. When an entry
/// is no Instance the call raises, and each entry before it cost 177 to 221 ns in all three of these lists' calls (BulkMoveTo's
/// part list 200 in that session, 339 in the next) and the bad entry itself the error's own few microseconds; a client reads
/// the rest of the list too (40 to 84 ns an entry after a bad first one), which r-engine does not read and does not charge.
pub const IGNORE_LISTED: f64 = 0.022e-6;
pub const IGNORE_HOLE: f64 = 0.047e-6;
pub const LIST_CAST_FAILED: f64 = 0.19e-6;

/// An error an engine function raises, beyond its call: an Instance's method, a property read or write, a service's method, a
/// library's function, a datatype's, a spatial query's (lua/cfunction.rs charge_raised, where r-engine raises one). The error is the
/// cost, whatever raised it: in a playing client and a server alike (Studio 0.747, headless; os.clock around 10 to
/// 20,000 calls in pcall, 15 samples less an empty pcall, three sessions), past the same call going on, a plain error (the
/// engine's own words, no position) 3.1 to 3.7 us ([`RAISED`]): FindFirstChild(nil) 3.4-3.6, GetAttribute(nil) 3.5, IsA(nil)
/// 3.4, WaitForChild(nil) 3.4, a method called with `.` and no instance 3.2-3.3, an unknown method 3.2, an unknown member read
/// 3.3-3.4 or written 3.2 (50 folders deep 3.8-3.9, its longer name), GetService of no service 3.5-3.6, GetPropertyChangedSignal
/// of no property 3.1, JSONDecode of bad JSON 2.7, BulkMoveTo of mismatched lists 4.0, require(5) 3.4-5.3, an enum's unknown item 3.2,
/// the spatial queries 3.1 to 4.4 (Raycast 3.4, a box 3.1-3.4, Spherecast with a NaN radius 4.0-4.4, GetPartsObscuringTarget
/// 3.7-4.3); one at the calling line (Luau's words for an argument check, positioned) 2.0 to 3.0 (`RAISED_AT_CALLER`):
/// task.cancel, task.delay, task.wait and task.spawn 2.4-2.7, typeof() 2.2, a Parent written a number 2.8-2.9, Instance.new(nil)
/// 2.7-2.8, SharedTable.new and size 2.3-2.4, Random.new and NextNumber 2.4-2.5, DateTime 2.5, utf8.nfcnormalize 2.7,
/// collectgarbage 2.4, Signal.Wait 2.9, iterating an Instance 2.1, CFrame.new 2.3-2.4. Each is a total: the VM counts the
/// error's throw as [`SCRIPT_ERROR`] (patches/luau/29-script-error-work.patch), and charge_raised adds the rest. A refused
/// property write costs more again (`WRITE_REFUSED`, `WRITE_CAST_REFUSED`).
pub const RAISED: f64 = 3.4e-6;

/// An error thrown while a script's Luau is the innermost Luau frame, whatever threw it: a script's own error(), assert or failed
/// instruction (arithmetic on nil, indexing or calling nil), a library function's argument error, a datatype's method, operator or
/// member error, and an engine call's error (of which [`RAISED`] and `RAISED_AT_CALLER` are the totals). The VM counts each throw
/// (VmCounters hostops[[`SCRIPT_ERRORS_SLOT`]], patches/luau/29-script-error-work.patch: luaD_throw with a script's frame
/// innermost; one thrown inside the engine's own Luau is not counted) and [`luau`] prices it. Measured in a headless playing
/// client, its server and a rendered client (Studio 0.747; os.clock around 400 calls in pcall, 15 samples less an empty
/// pcall, each sample beside 200 calls of FindFirstChild(nil), whose 3.45 us (RAISED and the call) scales the row: the machine was
/// loaded and the ratio held where the absolute figures drifted), past an empty pcall, the three sessions' range: error("x") 1.86-1.93
/// us, error("x", 0) 1.71-1.73, assert(false) 2.01-2.03, arithmetic on nil 2.08-2.20, indexing nil 2.03-2.11, calling nil 1.95-2.07,
/// math.floor("x") 2.26-2.40, Vector3:Cross("x") 2.23-2.30, CFrame * "x" 2.17-2.30, Vector3 + "x" 2.13-2.20;
/// a datatype's missing member costs more, 2.70-2.82 (Vector3, CFrame, RaycastParams, RaycastResult): a proxy value's (the
/// prelude's Members.ReadMiss / WriteMiss, raised in the engine's Luau) charges [`MEMBER_MISSED`] itself, and so do a Lune datatype's
/// read, `:` call and write of a member it lacks (vendor/lune-roblox script_error.rs MEMBER_MISSED_NANOS, its difference from this
/// price; two sessions of a headless client and its server: CFrame.Nope 2.78-2.85, UDim2 2.79-2.91, Color3 2.69-2.86, UDim 2.75-2.83,
/// Vector2 2.82-2.90, CFrame:Nope() 2.69-2.75, CFrame.X = 1 2.84-2.94, Vector2.X = 1 2.83-3.01)
/// and a native Vector3's `:` call of one (lua/vector_methods.rs; 2.65-2.72).
pub const SCRIPT_ERROR: f64 = 2.1e-6;
pub const MEMBER_MISSED: f64 = 2.75e-6;

/// A method argument a client cannot cast (`Unable to cast Array to float`, lua/arguments.rs), past [`RAISED`]: a plain method's
/// 3.72-3.99 us in all past an empty pcall, a yielding one's 4.41-4.71 (`ARGUMENT_REFUSED_YIELDING`), a missing argument as any error
/// (3.09-3.63), a string that is no number 2 us more (measured in Roblox 0.747, two client sessions and a server's, each row the median
/// of 41 samples between two of FindFirstChild(nil)'s, 3.45 calm: a Vector3, a function, an Instance and an empty table for Humanoid's
/// TakeDamage 3.72-3.96, 5 for EquipTool 3.95-3.99, an empty table for AwardBadgeAsync's badge 4.41-4.45 and user 4.68-4.71).
pub const ARGUMENT_REFUSED: f64 = 0.4e-6;

/// Logging an error that a RemoteFunction's or a BindableFunction's callback raised before it yielded, as an uncaught error is
/// logged (scheduler.rs report_callback_error_on). The same sessions: BindableFunction:Invoke whose callback raises took 34.7 to 49.7
/// us more than one whose callback returns (median 40.0 for a string, 39.7 for a table), of which r-engine charges 3.6 (the [`RAISED`]
/// of the caller's error and the error's own work). A RemoteFunction's callback is charged the same on its side (not measured
/// apart: its time falls between the two sides' frames). A spawned thread's uncaught error cost the same client 17.7 us and the
/// server 21.2 us more than a spawned thread that returns; that report is not charged.
pub const CALLBACK_ERROR_REPORTED: f64 = 36.2e-6;

/// A step of a client's FilterDescendantsInstances check of a query's part (world/query.rs Filter::check): for each instance of
/// the list in its order until one is the part or an ancestor of it, a walk up from the part, to the top of the tree for each
/// instance before it. In a playing client (Studio 0.747, a headless client; os.clock around GetPartBoundsInBox
/// finding 1 or 10 parts at the bottom of a chain of 1 to 998 folders, lists of 1 to 1,000 parts elsewhere, an Exclude filter;
/// less the same query with no list and the list's read, `PARAMS_LISTED`), each step of each walk: 0.17 to 0.29 ns with 3 to
/// 30 ancestors, 0.40 at 60, 0.50 at 100 and 0.80 to 0.89 from 200 to 1,000 (a deep part's ancestors no longer in a cache):
/// [`QUERY_FILTER_STEP`] to 30 ancestors, [`QUERY_FILTER_DEEP_STEP`] from 200, and between them in proportion ([`filter_step`]).
/// 100 parts 1,000 deep behind a list of 10,000 cost one query 826 ms on a client.
pub const QUERY_FILTER_STEP: f64 = 0.25e-9;
pub const QUERY_FILTER_DEEP_STEP: f64 = 0.85e-9;
pub fn filter_step(ancestors: u32) -> f64 {
    let deep = ((f64::from(ancestors) - 30.0) / 170.0).clamp(0.0, 1.0);
    QUERY_FILTER_STEP + deep * (QUERY_FILTER_DEEP_STEP - QUERY_FILTER_STEP)
}

pub const FIND_NODE: f64 = 3.8e-9;

/// Signal:Connect and Connection:Disconnect (the parity bench: Connect and Disconnect of a
/// BindableEvent, a part's Changed and a Once 0.50-0.51 us together; split 60/40 as a Studio playtest's 0.78 was).
pub const CONNECT: f64 = 0.34e-6;

/// BindableEvent:Fire with nothing connected, beyond the call (the same bench: 52 ns in all; a Studio playtest client read 161)
pub const FIRE: f64 = 0.007e-6;
/// A property write that fires Changed or a GetPropertyChangedSignal signal someone is connected to, per signal fired (the
/// op_cost probe's signal rows, a match place's client, two sessions, over the same write with nothing connected: Changed +227..354
/// ns (the lobby client 318, edit 474), the property signal +79..213, both together +365..410). The handler runs later, deferred,
/// and is charged to its own thread; this is the writer's cost of queueing it.
pub const SIGNAL_FIRED: f64 = 0.20e-6;

/// The instance events whose firing and handlers Studio's client was measured on (a handler_cost probe, a match place's
/// client, three runs, 100 instances triggered a frame by a thread
/// resumed in PreSimulation, one handler each). A handler's own thread (its resume, the first line it runs, its return) is a cost
/// the firer's os.clock bracket never sees: the last handler's first line came 1.46-2.3 us a fire after the trigger returned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignalKind {
    /// Changed
    Changed,
    /// GetPropertyChangedSignal
    Property,
    /// AttributeChanged and GetAttributeChangedSignal
    Attribute,
    ChildAdded,
    /// one per instance of the subtree and listening ancestor
    DescendantAdded,
    /// (measured with the second handler_cost probe, `EXTRA_HANDLER_QUEUED`)
    ChildRemoved,
    DescendantRemoving,
    AncestryChanged,
    /// BindableEvent:Fire with a connection
    Bindable,
    /// A loopback run's remote event reaching its handlers (OnServerEvent, OnClientEvent): priced as an unmeasured event until
    /// tools/cost-parity measures a remote's dispatch
    Remote,
    /// other events, which no bench measured: a heard BindableEvent's, a borrowed price ([`signal_costs`])
    Unmeasured,
}

/// What a fire of `kind` with a handler connected costs the firer, and what each handler's thread costs when it runs (seconds). Queueing,
/// per fire (the trigger less the trigger with nothing connected, medians of three runs): Changed and the property signal keep
/// [`SIGNAL_FIRED`]'s 0.20 us (its loop of two writes read +0.23..0.35 and +0.08..0.21; this probe's 100 a frame 0.53 and 0.60, noisier), AttributeChanged
/// 0.63 / 0.51 / 0.66 and GetAttributeChangedSignal 0.82 / 0.55 / 0.55 (0.55 us), ChildAdded 0.40 / 0.38 / 0.66 (0.40), DescendantAdded
/// 0.27 / 0.25 / 0.41 (0.27). Handler thread, per fire (last handler's first line less the trigger's end, less 0.02 us for the handler's
/// own instructions): Changed 1.97 / 1.89 / 2.24 (1.83 as the median of the property signal's 1.87 too), AttributeChanged 1.71 / 1.62 /
/// 2.06 and GetAttributeChangedSignal 1.86 / 1.72 / 1.93 (1.78), ChildAdded 1.53 / 1.46 / 1.89 (1.50), DescendantAdded 1.46 / 1.45 /
/// 1.69 (1.44).
///
/// Those were Studio playtest clients, whose handler threads carry Studio's script hooks. The parity bench (a rendered client of a game's
/// match place in Roblox, Deferred signals) reads a heard BindableEvent:Fire through its handler at 0.64 us, of which the call is
/// 0.05: 0.57 for the queueing and the thread, a quarter of Studio's 2.31. Its other kinds' rows are in the held-out third, so every
/// kind's pair is Studio's scaled by that quarter (`STUDIO_HOOKS`), but Changed's queueing, which the bench reads directly (a heard
/// Transparency write 0.20 us over the write: [`SIGNAL_FIRED`]).
pub fn signal_costs(kind: SignalKind) -> (f64, f64) {
    const STUDIO_HOOKS: f64 = 0.247;
    let (queue, thread) = match kind {
        SignalKind::Changed | SignalKind::Property => return (SIGNAL_FIRED, 1.83e-6 * STUDIO_HOOKS),
        SignalKind::Attribute => (0.55e-6, 1.78e-6),
        SignalKind::ChildAdded => (0.40e-6, 1.50e-6),
        SignalKind::DescendantAdded => (0.27e-6, 1.44e-6),
        // (three runs of the second handler_cost probe in a match place's client: queueing 0.42 / 0.35 / 0.65 / 0.58 us, handler thread
        // 1.47 / 1.58 / 2.17 / 1.73)
        SignalKind::ChildRemoved => (0.42e-6, 1.50e-6),
        SignalKind::DescendantRemoving => (0.35e-6, 1.58e-6),
        SignalKind::AncestryChanged => (0.65e-6, 2.17e-6),
        SignalKind::Bindable => (0.58e-6, 1.73e-6),
        // (an event no bench measured: a heard BindableEvent's, a borrowed price: signal_kinds)
        SignalKind::Unmeasured | SignalKind::Remote => (0.58e-6, 1.73e-6),
    };
    (queue * STUDIO_HOOKS, thread * STUDIO_HOOKS)
}

/// Where [`signal_costs`]' two prices came from (cost.rs [`kind`] bits for the queueing and for each handler's thread): Changed's
/// queueing the parity bench measured; a heard BindableEvent's pair is the bench's total split as Studio split it; the other measured
/// kinds are Studio's figures scaled by the bench's Bindable row (Studio-era); an event no bench measured borrows the Bindable's
/// (defaulted, and counted: a profile's `unmeasured signal fires`)
pub fn signal_kinds(signal: SignalKind) -> SignalKinds {
    match signal {
        SignalKind::Changed | SignalKind::Property => SignalKinds { queue: 0, thread: kind::STUDIO },
        SignalKind::Bindable => SignalKinds { queue: 0, thread: 0 },
        SignalKind::Unmeasured | SignalKind::Remote => SignalKinds { queue: kind::DEFAULTED, thread: kind::DEFAULTED },
        _ => SignalKinds { queue: kind::STUDIO, thread: kind::STUDIO },
    }
}

/// The [`kind`] bits of [`signal_costs`]' two prices (none: 0, what a run keeps when no profile reads them)
#[derive(Clone, Copy, Default)]
pub struct SignalKinds {
    /// The firer's queueing of the event
    pub queue: u8,
    /// Each handler's thread
    pub thread: u8,
}

/// What resuming a thread parked in task.wait (or wait) and in task.delay costs a client beyond the thread's own instructions, booked
/// to the line it waited on (scheduler.rs run_timers): the parity bench's `task.wait.resume_spacing` and `task.delay.resume_spacing`,
/// 100 threads resumed in one frame, the span from the first one's stamp to the last's over 99, less the instructions each runs (a
/// rendered client of a game's match place, Studio 0.744, the fastest of four sessions).
pub const RESUMED_WAIT: f64 = 0.35e-6;
pub const RESUMED_DELAY: f64 = 0.20e-6;
/// A thread parked in a signal's Wait, resumed by a fire (the bench's `task.signal_wait.resume_spacing`, the same way: 100 threads
/// waiting on one BindableEvent, 515 ns apart at the fastest session, less their instructions), booked to its Wait; a handler's thread
/// keeps [`signal_costs`]' price
pub const RESUMED_SIGNAL_WAIT: f64 = 0.445e-6;

/// The engine's call of a render-step binding (BindToRenderStep): the time between one binding's last line and the next's first, in
/// rendered match-place clients (notes/macro pathprobe, two sessions: 1.8 us, of which r-engine counts 0.26 in the resumption)
pub const RENDER_STEP_DISPATCH: f64 = 1.55e-6;

/// Workspace:JoinToOutsiders (world/mod.rs, world/joints.rs join_to_outsiders), beyond its list's entries (`UNJOIN_ENTRY`,
/// `UNJOIN_HOLE`, read as UnjoinFromOutsiders reads them; a call whose mode is None reads the list and stops there). Measured
/// in a playing client (Studio 0.747, headless; os.clock around single calls, each in a frame of its own, the median
/// of 7, 5 at 10,000; N listed 2 x 1 x 2 parts 6 studs apart, at N = 10, 100, 1,000 and 10,000): every call [`JOIN_CAST`] (an
/// empty list 6 to 15 us, where a method call's own price is 2), a call that reaches a part `JOIN_CALL` (one lone part 18 to 39
/// us), each part it reaches `JOIN_PART` (lone parts 1.5 us each at 1,000, 2.5 at 10,000), each other part whose box meets the
/// part's `JOIN_CANDIDATE` (one under each part, turned 45 degrees: 0.85 and 1.34 us more; one already welded to it: 1.55 and
/// 2.1 more), the first full look at each part whose axes line up with a listed part's `JOIN_OUTSIDER` (each listed part on a
/// part of its own, welded: 3.4 and 3.5 us more a part than all of them on one part), and a call that makes any weld
/// `JOIN_WELDING` once (one weld 60 to 75 us more than one welded already). Each weld beyond that costs a client what its own
/// Parent write and link change cost r-engine (3.1 to 3.4 us a weld on one part, where r-engine charges 3.4), so the weld pays nothing of
/// its own. r-engine's clock then reads x0.82 to x1.34 of the client's call at 1,000 and 10,000 listed parts for lone parts, parts
/// on parts turned 45 degrees or welded already, and parts welded to parts of their own or to one; x0.69 to x0.95 when the listed
/// parts are unanchored on anchored parts of their own; x0.66 to x0.89 on one anchored part (the client's cost of each weld there
/// grows with the unanchored parts touching that part: one weld onto a part 10,000 unanchored parts rest on cost it 12.9 ms, r-engine
/// 0.13: not modelled, r-engine keeps no contacts).
pub const JOIN_CAST: f64 = 5.5e-6;

/// Model:GetPivot / GetScale / GetBoundingBox (CFrame return: 35 ns beyond the call) and GetExtentsSize (native Vector3 return: 8 ns)
pub const MODEL_QUERY: f64 = 0.035e-6;
pub const MODEL_EXTENTS_QUERY: f64 = 0.008e-6;

/// What each instance a Parent change carries costs it, the written one and its descendants, by class, while the move stays inside
/// the DataModel (`REPARENTED`). A playing client (Studio 0.747, headless and rendered; os.clock around single moves, the
/// median of 15; docs/engine.md "Moves and ancestor reads") moved Models and Folders of 10 to 10,000 instances between two Folders of
/// ReplicatedStorage, of the Workspace, and between ReplicatedStorage and Lighting: 0.066 to 0.093 us an instance (Parts, Models,
/// Folders, values; a part's Attachment, Decal, Texture, ParticleEmitter or PointLight 0.072 to 0.087), a ScreenGui's Frames,
/// ImageLabels and TextLabels 1.84 to 2.16, a part's SurfaceGui 0.48 and Sound 0.63. Moved between two parentless Folders, 0.047 an
/// instance (Parts and Folders alike: `REPARENTED_LOOSE_INSTANCE`). These are a flat subtree's, 2 ancestors deep (a Folder of a
/// service): an instance pays [`REPARENTED_KEPT`] more for each ancestor the move keeps past 2, and `REPARENTED_NESTED` (outside the
/// DataModel `REPARENTED_LOOSE_NESTED`, into or out of it `MOVED_NESTED`) for each level it sits below the moved one past the
/// first.
pub fn reparented(reflection: &Reflection, class: ClassId) -> f64 {
    if reflection.is_a(class, "GuiObject") {
        REPARENTED_GUI_OBJECT
    } else if reflection.is_a(class, "LayerCollector") {
        REPARENTED_LAYER_COLLECTOR
    } else if reflection.is_a(class, "Sound") {
        REPARENTED_SOUND
    } else {
        REPARENTED_INSTANCE
    }
}
pub const REPARENTED_INSTANCE: f64 = 0.075e-6;
pub const REPARENTED_GUI_OBJECT: f64 = 1.85e-6;
pub const REPARENTED_LAYER_COLLECTOR: f64 = 0.48e-6;
pub const REPARENTED_SOUND: f64 = 0.63e-6;

/// How a carried instance's price grows with its depth ([`reparented`]). The same client moved a Folder of 1,000 Folders between two
/// Folders at the bottom of a chain D deep in ReplicatedStorage: 69 us at D = 1, 1,858 at 300, 6,001 at 1,000, so 6.0 ns an instance
/// for each ancestor kept. A chain of N Folders (each in the one before) moved between two Folders of ReplicatedStorage: 22 us at
/// N = 100, 99 at 300, 855 at 1,000 (a flat Folder of 1,000: 70), so 1.6 ns for each level an instance sits below the moved one;
/// between two parentless Folders 17, 93 and 801 (1.5 ns); into and out of the DataModel 42 to 56, 364 to 408, 3,800 to 3,990
/// (7.8 ns). A chain of Parts (each in the one before) costs more a level: 40, 272 and 3,052 us inside the DataModel (6.0 ns), 36, 271
/// and 3,255 outside it (6.4), and into and out of it 65 to 86, 532 to 600, 6,171 to 6,485 (10.8 beyond the parts' own price; into the
/// Workspace 11.1 ms at 1,000, which is not modelled). A 10-ary tree of 1,111 Folders, 3 levels, read 75.5 us against a flat Folder's
/// 70.6. The client's Destroy of a chain grows with the cube of its depth (296 ms at 1,000, 7.8 s at 3,000), as each instance it takes
/// out after the first carries the rest of the chain out of a parentless tree: r-engine's charges it the same way.
pub const REPARENTED_KEPT: f64 = 6.0e-9;

/// What `levels` cost at `prices` (`REPARENTED_NESTED` and the others): those of instances other than parts, and those of parts.
pub fn nested(prices: [f64; 2], levels: [usize; 2]) -> f64 {
    levels[0] as f64 * prices[0] + levels[1] as f64 * prices[1]
}

/// What moving an assembly spends on its other parts and joints (world/joints.rs part_moved, end_batch), beyond the write: each part a
/// CFrame write (a script's, a tween's, BulkMoveTo's) or a PivotTo / ScaleTo carries with the part it wrote through their joints
/// ([`JOINT_CARRIED`]), and each joint between the moved assembly and another ([`JOINT_ACROSS`]; BulkMoveTo's moves do not pay it).
/// A playing client (Studio 0.747, headless; os.clock around single writes, the median of 15 samples of 10 to 20,000,
/// less an empty loop; docs/engine.md "Rigid assemblies", 2026-11-24): an anchored part welded to N = 100 to 10,000 unanchored parts
/// moved by a CFrame write, by PivotTo of a Model holding it, by BulkMoveTo (either mode), or one of those parts moved, 0.077 to 0.081
/// us a part beyond the 1.0 to 1.3 of a part with none (one run read 0.09 to 0.21 at 10,000); an unanchored part welded to N anchored
/// parts (it joins one of their assemblies), 1.8 ns a weld by a CFrame write or PivotTo, nothing by BulkMoveTo. Welds that cannot
/// link (Part1 nil, disabled) cost nothing.
pub const JOINT_CARRIED: f64 = 0.08e-6;
pub const JOINT_ACROSS: f64 = 1.8e-9;
/// What a move spends on its assembly ([`JOINT_CARRIED`]): `carried` parts placed through their joints, `across` joints to other
/// assemblies.
pub fn assembly_moved(carried: usize, across: usize) -> f64 {
    carried as f64 * JOINT_CARRIED + across as f64 * JOINT_ACROSS
}

/// Beyond a C0 or C1 write between anchors. Studio 0.751, repeated writes on a playing client and server:
/// a motor defers placement (about 80 ns extra at 1 to 64 parts). A weld moving one part adds 560 ns,
/// then about 140 ns per further part, roughly twice that slope for parts the client has drawn.
/// A thousand other joints at the same hub add nothing to a repeated write to one joint.
pub fn joint_offset(motor: bool, moved: usize, drawn: usize) -> f64 {
    if moved == 0 {
        0.0
    } else if motor {
        80e-9
    } else {
        420e-9 + 140e-9 * (moved + drawn) as f64
    }
}

/// An ancestor IsDescendantOf, IsAncestorOf and the FindFirstAncestor finds look at, beyond [`method`]'s price for the call: the same
/// client called them on a Part at the bottom of a chain of D Folders in the Workspace (os.clock around 5 to 20,000 calls, the median of
/// 15, less an empty loop): 0.046 to 0.075 us a call at D = 1 and 10, 0.12 to 0.16 at 100, 1.13 to 1.34 at 1,000, 5.1 to 6.4 at 4,000,
/// whether the call finds its ancestor at the top or walks to the DataModel, the Workspace included (a script's call walks the parents
/// as a client's does, where the engine's own checks, its own Luau's calls among them, read the homes the dom keeps).
pub const ANCESTOR_STEP: f64 = 1.2e-9;

/// A change to a part below WorldModels, beyond its price, for each WorldModel above it and each pair of them: the same client
/// (os.clock around 10 to 4,500 writes, the median of 15, less an empty loop) changed a Part at the bottom of L WorldModels
/// nested one in another, the outermost in the Workspace or unparented, built from the top down, and spent this much more than
/// on the same part with none (a Transparency write): 0.02 us at L = 1, 0.30 at 10, 1.07 at 30, 7.1 to 9.4 at 100, 64 to 114 at
/// 300, 0.80 to 1.0 ms at 1,000, 7.8 to 8.2 ms at 3,000 (a 10,000-deep chain in the Workspace did not finish in 300 s); each
/// WorldModel above looks again at those above it. Fitted on 142 cases of 1 to 3,000 levels and 14 write kinds, each case's
/// extra over its changes ([`part_changes`]): x0.94 at the median, x0.65 to x1.53 from the 10th to the 90th percentile, x1.6
/// to x2.3 out of the Workspace at 10 to 100 levels. Each WorldModel is also one of the part's levels ([`ancestor_levels`]), which
/// pays [`ANCESTOR_LEVEL`]'s price in the Workspace of these 13 ns.
pub const WORLD_LEVEL: f64 = 13e-9 - ANCESTOR_LEVEL[0];
pub const WORLD_LEVEL_PAIR: f64 = 1.6e-9;
/// A change to a part for what is above it, beyond its price and its WorldModels' ([`WORLD_LEVEL`]), once for each change a client
/// makes of the part ([`part_changes`]): each level past the first below the top of its tree ([`crate::dom::Ancestry::levels`]: the
/// ancestors below the DataModel's child it is under, or below the topmost instance of a tree out of the DataModel), at a price by
/// where the part is (in the Workspace, elsewhere in the DataModel, out of it), each Model among them that is no WorldModel more, and
/// each level above each of those Models ([`crate::dom::Ancestry::model_levels`]: each Model looks again at what is above it). A
/// playing client (Studio 0.747, a headless client, three sessions; os.clock around 5 to 400 writes alternating two values,
/// the median of 15 less an empty loop, each sample beside a part's unchanged CastShadow write) changed a Part at the bottom of L
/// instances nested one in another, the outermost in a Folder in the Workspace, and spent this much more than on the same part with
/// none: below Folders a Transparency write 0.8 to 1.2 us at L = 100, 2.6 to 3.6 at 300 and 7.9 to 13.2 at 1,000 (10 ns a level, a
/// CFrame write 10 to 11 a level and change; Configurations alike), in ReplicatedStorage 0.70 at 100 and 6.9 at 1,000 (7 ns), out of
/// the DataModel 0.31 and 2.9 (3 ns); below plain Models 0.022 at 1, 0.066 at 3, 0.24 to 0.33 at 10, 0.92 to 1.20 at 30, 5.0 to 6.0
/// at 100 and 33 to 45 at 300 (a CFrame write 5 times that), the same in ReplicatedStorage; below 100 Models each in a Folder 9.6. r-engine
/// charged nothing for any of them.
pub const ANCESTOR_LEVEL: [f64; 3] = [10e-9, 7e-9, 3e-9];
pub const MODEL_LEVEL: f64 = 10e-9;
pub const MODEL_LEVEL_PAIR: f64 = 0.85e-9;
/// What `changes` changes of a part with `above` above it cost for it ([`ANCESTOR_LEVEL`]), `placed` whether it is in the Workspace
pub fn ancestor_levels(above: &crate::dom::Ancestry, placed: bool, changes: u32) -> f64 {
    let level = if placed { ANCESTOR_LEVEL[0] } else if above.in_game { ANCESTOR_LEVEL[1] } else { ANCESTOR_LEVEL[2] };
    let levels = f64::from(above.levels().saturating_sub(1));
    f64::from(changes) * (levels * level + f64::from(above.models) * MODEL_LEVEL + above.model_levels() as f64 * MODEL_LEVEL_PAIR)
}

/// What `changes` changes of a part below `levels` WorldModels cost for them ([`WORLD_LEVEL`]): nothing below none.
pub fn world_levels(levels: u32, changes: u32) -> f64 {
    let levels = f64::from(levels);
    f64::from(changes) * (levels * WORLD_LEVEL + levels * (levels + 1.0) / 2.0 * WORLD_LEVEL_PAIR)
}
/// How many changes a client makes of a part when `property` changes, each paying the WorldModels above it once
/// ([`world_levels`]): measured against Transparency below 300 and 1,000 WorldModels, CFrame, Position, Orientation (and so
/// Rotation) and a part's PivotTo 5 (4.75 to 5.1), Size 4 (3.9 to 4.0), Anchored, Color and BrickColor 3 (2.85 to 3.08),
/// Material, CanCollide, Reflectance, Name and Parent 1 (0.92 to 1.18), as is each part a Model's PivotTo moves (0.97 to 1.04 a
/// part of 10). Another property counts 1. CollisionGroup counts 2, and 3 when the write changed the part's CollisionGroupId
/// (`id_changed`): a playing client (Studio 0.748, two runs, the median of 15) wrote a name of another id below 100 and 300
/// WorldModels in the Workspace and in ReplicatedStorage at 2.66 to 3.46 changes, a name of the same id (two not registered) at
/// 1.84 to 2.18, and either below WorldModels in no parent, where it works no id out, at 2.02 to 2.08.
#[inline]
pub fn part_changes(property: &str, id_changed: bool) -> u32 {
    match property {
        "CFrame" | "Position" | "Orientation" | "Rotation" => 5,
        "Size" => 4,
        "Anchored" | "Color" | "BrickColor" => 3,
        "CollisionGroup" => if id_changed { 3 } else { 2 },
        _ => 1,
    }
}
/// A change to a MeshPart in the Workspace whose parent is a part, beyond its price, for each child the parent has (the MeshPart
/// itself included) and each change a client makes of the part (`sibling_changes`). Studio 0.751, os.clock around 100 writes, the
/// median of 30 frames: a CFrame write under a Part cost 11.4 to 11.8 us with 100 children, 28.8 to 30.2 with 300, 55.0 to 56.1 with
/// 600 and 183 to 199 with 2,000 in a client that draws, and 2.5 to 3.2 under a Folder with any number (three sessions); 14.0 to 17.3
/// with 100, 64.0 to 65.5 with 600 and 104 to 118 with 1,000 in Studio's window (two sessions). A client that draws nothing pays 2.1 to
/// 2.5 at 1,000: the cost belongs to the drawing. 18.3 ns fits the drawing client's 100, 300, 800 and 2,000 children and 22 the
/// window's 100 and 1,000; 19 reads the counts left out (150, 200, 450, 600 and 1,500; 300 and 600) at x0.93 to x1.09. Every direct
/// child counts, whatever its class; children further down, or beside the holder, don't. Any part that holds it does this but the
/// Terrain; a Model, a Tool, an Accessory, an Attachment or a Decal doesn't, and no other class of part pays when it changes. Not
/// modelled: a Decal or a Texture among the children costs 1.8 times another child (the dom keeps no count of them), and a Parent
/// write from one part to another cost 22 to 25 us with 550 children in each (one run can't say whose children count). Not measured
/// on a server, which is charged nothing.
pub const MESH_SIBLING: f64 = 19e-9;

/// What `changes` changes of a MeshPart cost for the `children` of the part that holds it ([`MESH_SIBLING`]): nothing for 0, which
/// stands for any other parent
pub fn mesh_siblings(children: u32, changes: u32) -> f64 {
    f64::from(children) * f64::from(changes) * MESH_SIBLING
}
/// GetFullName (and an error that names an instance by it) beyond the call: each name it joins and each byte of its text. The same
/// chains, named with 1, 6 or 60 bytes each: 4.46 us at 1,000 deep with 1-byte names, 5.34 with 6 bytes, 13.07 with 60; 18.96,
/// 22.50 and 52.24 at 4,000.
pub const FULL_NAME_NAME: f64 = 4.2e-9;
pub const FULL_NAME_BYTE: f64 = 0.14e-9;
/// What GetFullName's names and bytes cost ([`FULL_NAME_NAME`], [`FULL_NAME_BYTE`])
pub fn full_name(names: usize, bytes: usize) -> f64 {
    names as f64 * FULL_NAME_NAME + bytes as f64 * FULL_NAME_BYTE
}

/// A require of a module already loaded (its value kept), beyond the call: the sessions of `REQUIRE_LOADED`, 200 requires a sample, 0.090 to 0.10 us
/// on the client and 0.094 to 0.098 on the server
pub const REQUIRE_KEPT: f64 = 0.085e-6;

/// Lettered input to automatic text lookup, including non-ASCII letters.
#[inline]
pub fn lettered_text(text: &str) -> bool {
    text.chars().any(char::is_alphabetic)
}

/// A changed Text write on a TextLabel, TextButton or TextBox, before the AutoLocalize lookup (`text_localization_at`).
pub const TEXT_WRITE: f64 = 0.45e-6;

/// The legacy one-letter price in microseconds when `R_ENGINE_LOCALIZED_PLACES` lists a place without a rate.
pub const LOCALIZATION_LOOKUP: f64 = 32.8;

/// Client overrides ([`crate::Options::place_prices`]): places with a lookup price on lettered AutoLocalize writes anywhere
/// (`text_localization_at`), and the match places, whose parts' geometry writes in the
/// workspace pay `MATCH_GEOMETRY_SCALE` (`place_write_scale`). None by default; a command line adds the places
/// `R_ENGINE_LOCALIZED_PLACES` and `R_ENGINE_MATCH_PLACES` name ([`PlacePrices::with`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacePrices {
    /// `(place id, us of the localization lookup for a one-letter text)`
    pub localized: Vec<(f64, f64)>,
    /// The match places' ids
    pub matched: Vec<f64>,
}

impl PlacePrices {
    /// These prices with the places of a `R_ENGINE_LOCALIZED_PLACES` value (`<place id>[=<us>],...`: the lookup of a one-letter
    /// text in microseconds, [`LOCALIZATION_LOOKUP`] when it is left out) and of a `R_ENGINE_MATCH_PLACES` value (`<place id>,...`).
    /// A place listed already keeps its entry.
    pub fn with(mut self, localized: Option<&str>, matched: Option<&str>) -> Result<Self, String> {
        let number = |variable: &str, text: &str| text.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("{variable}: {text:?} is not a number"));
        for entry in localized.unwrap_or_default().split(',').filter(|entry| !entry.trim().is_empty()) {
            let (place, lookup) = match entry.split_once('=') {
                Some((place, lookup)) => (number("R_ENGINE_LOCALIZED_PLACES", place)?, number("R_ENGINE_LOCALIZED_PLACES", lookup)?),
                None => (number("R_ENGINE_LOCALIZED_PLACES", entry)?, LOCALIZATION_LOOKUP),
            };
            if !self.localized.iter().any(|(known, _)| *known == place) {
                self.localized.push((place, lookup));
            }
        }
        for entry in matched.unwrap_or_default().split(',').filter(|entry| !entry.trim().is_empty()) {
            let place = number("R_ENGINE_MATCH_PLACES", entry)?;
            if !self.matched.contains(&place) {
                self.matched.push(place);
            }
        }
        Ok(self)
    }
}

/// A property write by what the engine does for it, in the parity bench: a part's geometry in the
/// workspace is dear (CFrame 1.43 us, Position 1.42; Size 1.10, from Studio's ratio to CFrame: no row of its own outside the
/// held-out third), BrickColor 0.55, Material 0.38, Transparency 0.25, CanCollide / CastShadow / Reflectance 0.22-0.26; out of the
/// workspace geometry 0.145-0.165 and the rest 0.057; an effect's property (a Beam's, ParticleEmitter's, light's or Highlight's)
/// 0.17-0.19; a GUI object's 0.17-0.22, its Size 0.25, a Color3 0.32, an image 0.78, a Text 0.45; a UI modifier's (UIGradient,
/// UIStroke, UIScale) 0.16-0.24; an Attachment's 0.115; a joint's C0 0.14; a Camera's CFrame, Focus and FieldOfView by where it is ([`camera_write`]); Name 0.30; a Bone's or
/// Motor6D's Transform 0.06. A Studio playtest client, where these were measured before, read most of them 1.3-2.6x dearer and a
/// part's geometry 0.77x: its Explorer and Properties window listen, and only a rendered client pays for what is drawn. Nothing changed:
/// [`WRITE_QUIET`]. `placed` is whether the instance is in the workspace; `server` whether a server writes, which only the members
/// measured on both sides read ([`measured_write`]). These are the prices in the DataModel (a GUI object's under a layer collector, as
/// in a player's PlayerGui) and a part's out of it: `r_engine::cost::write_by_place` prices a write by where its instance is.
pub fn write(reflection: &Reflection, class: ClassId, property: &str, changed: bool, placed: bool, server: bool) -> f64 {
    use crate::reflection::class_flags as cf;
    if !changed {
        return WRITE_QUIET;
    }
    let flags = reflection.class(class).flags;
    if flags & (cf::ANIMATION_TRACK | cf::FLOAT_CURVE) != 0
        && let Some(price) = measured_write(&reflection.class(class).name, property, server)
    {
        return price;
    }
    if property == "Name" {
        return 0.30e-6;
    }
    if flags & cf::BASE_PART != 0 {
        return 1e-6
            * match (placed, property) {
                (true, "CFrame" | "Position" | "Orientation" | "Rotation" | "PivotOffset") => 1.43,
                (true, "Size") => 1.10,
                (true, "Color" | "BrickColor") => 0.55,
                (true, "Material") => 0.385,
                (true, "Transparency" | "LocalTransparencyModifier") => 0.25,
                (true, _) => 0.246,
                (false, "CFrame" | "Position" | "Orientation" | "Rotation" | "PivotOffset") => 0.165,
                (false, "Size") => 0.145,
                (false, _) => 0.057,
            };
    }
    if flags & cf::TRANSFORM != 0 && property == "Transform" {
        return 0.06e-6;
    }
    if flags & cf::JOINT != 0 && (property == "C0" || property == "C1") {
        // Moving parts through the joint adds joint_offset when they settle.
        return 0.14e-6;
    }
    if flags & cf::TEXT_OBJECT != 0 && property == "Text" {
        return TEXT_WRITE;
    }
    if flags & cf::CAMERA != 0 {
        if let Some(price) = camera_write(property, placed) {
            return price;
        }
    }
    if flags & cf::ATTACHMENT != 0 {
        return 0.115e-6;
    }
    if flags & cf::GUI_OBJECT != 0 {
        return 1e-6
            * match property {
                "Size" => 0.245,
                "Image" => 0.78,
                // (this property's price, which only reads like 1/pi: FRAC_1_PI is 0.31830988..., another number, and
                // the work clock's prices must not move, so the literal stays; a TextStrokeColor3 or an ImageColor3 costs what
                // a GuiObject's other members do: 0.21-0.24 us under a ScreenGui, 0.10-0.12 in a Folder of ReplicatedStorage,
                // against a TextColor3's 0.31-0.35 and 0.15, two Roblox 0.747 sessions)
                #[allow(clippy::approx_constant)]
                "BackgroundColor3" | "BorderColor3" | "TextColor3" => 0.318,
                _ => 0.203,
            };
    }
    if flags & cf::UI_COMPONENT != 0 {
        return 1e-6 * if matches!(property, "Color" | "Transparency") { 0.218 } else { 0.20 };
    }
    if flags & cf::EFFECT != 0 {
        return 0.176e-6;
    }
    0.30e-6
}

/// A Camera's CFrame, Focus or FieldOfView changed by a script, in the Workspace (the current camera or another) or out of it, in a
/// playing client and a server alike (Studio 0.747: a headless client, its server and a rendered client, two sessions
/// each; os.clock around 2,000 writes a sample alternating two values, the median of 15 less an empty loop, each sample beside a
/// part's unchanged Transparency write): CFrame 0.17-0.19 us in the Workspace and 0.11-0.12 out of it, Focus 0.10 and 0.07,
/// FieldOfView 0.21-0.23 and 0.12-0.13. The parity bench's rendered client in a game's place read a CFrame write at 0.42-0.48
/// with the game's own listeners: one Changed and one CFrame signal connection put a client's write at 0.68-0.76, three of each at
/// 1.33-1.81, which r-engine's signal prices give past this price.
fn camera_write(property: &str, placed: bool) -> Option<f64> {
    Some(match (property, placed) {
        ("CFrame" | "CoordinateFrame", true) => 0.175e-6,
        ("CFrame" | "CoordinateFrame", false) => 0.11e-6,
        ("Focus", true) => 0.095e-6,
        ("Focus", false) => 0.07e-6,
        ("FieldOfView", true) => 0.215e-6,
        ("FieldOfView", false) => 0.12e-6,
        _ => return None,
    })
}

/// A script's write of another of a Sound's members that changes it (world/sound.rs write_price; one that changes nothing is
/// [`WRITE_QUIET`] on either side), `[client, server]` in us, measured as `SOUND_TIME_POSITION_WRITE` (four sessions of each): Volume
/// 0.088-0.094 and 0.25-0.28, heard 0.19-0.20 and 0.36-0.40; Looped 0.083-0.089 and 0.24-0.28, heard 0.26-0.27 and 0.45-0.49;
/// PlaybackRegion and LoopRegion 0.12-0.13 and 0.27-0.33, heard 0.23-0.25 and 0.40-0.45, each with the NumberRange.new it was
/// written (0.019 by r-engine's datatype price, taken off); RollOffMaxDistance and RollOffMinDistance
/// 0.11-0.13 and 0.40-0.46, PlaybackRegionsEnabled 0.087-0.094 and 0.24-0.27, heard or not. Name and the members
/// not listed keep [`write`]'s 0.30.
pub fn sound_write(property: &str, heard: bool, server: bool) -> Option<f64> {
    let [client, server_price] = match (property, heard) {
        ("Volume", false) => [0.09, 0.27],
        ("Volume", true) => [0.19, 0.39],
        ("Looped", false) => [0.087, 0.255],
        ("Looped", true) => [0.27, 0.47],
        ("PlaybackRegion" | "LoopRegion", false) => [0.106, 0.28],
        ("PlaybackRegion", true) => [0.22, 0.41],
        ("LoopRegion", true) => [0.21, 0.40],
        ("RollOffMaxDistance" | "RollOffMinDistance", _) => [0.118, 0.42],
        ("PlaybackRegionsEnabled", _) => [0.089, 0.25],
        _ => return None,
    };
    Some(1e-6 * if server { server_price } else { client })
}

/// Whether a member's write is priced by its measurement on each side, whole: a Sound's TimePosition and PlaybackSpeed
/// (`SOUND_TIME_POSITION_WRITE`, `unloaded_sound_write`) and [`sound_write`]'s members, and [`measured_write`]'s. The generic
/// place and replication charges do not apply.
pub fn measured_whole(class: &str, property: &str) -> bool {
    (class == "Sound" && (matches!(property, "TimePosition" | "PlaybackSpeed") || sound_write(property, false, true).is_some()))
        || measured_write(class, property, true).is_some()
}

/// A script's write that changes a member [`write`] prices by its measurement on both sides, `[client, server]` in us, measured
/// as `SOUND_TIME_POSITION_WRITE` (a 0.747 headless client and its server, several sessions of each, the median of 15 samples):
/// an AnimationTrack's TimePosition, Priority and Looped (ANIMATION_TRACK_WRITE: a track whose asset had not arrived, playing or
/// stopped; one that changes nothing costs a quiet write), and a FloatCurve's Name 0.26-0.28 and 0.48-0.51 (a Folder's and a
/// NumberValue's 0.19-0.20 and 0.40-0.44 keep Name's 0.30). Their setters store the value and assign_member prices the write.
pub fn measured_write(class: &str, property: &str, server: bool) -> Option<f64> {
    let [client, server_price] = match (class, property) {
        ("AnimationTrack", "TimePosition" | "Priority" | "Looped") => ANIMATION_TRACK_WRITE,
        ("FloatCurve", "Name") => [0.27e-6, 0.50e-6],
        _ => return None,
    };
    Some(if server { server_price } else { client })
}
/// [`measured_write`]'s AnimationTrack members (three sessions of each side): TimePosition 0.63-0.72 us on a client and 0.96-1.28
/// on a server, Priority 0.62-0.76 and 0.87-1.10, Looped 0.65-0.71 and 1.08-1.13. TimePosition written NaN changes nothing and is
/// quiet (animation/mod.rs).
pub const ANIMATION_TRACK_WRITE: [f64; 2] = [0.65e-6, 1.02e-6];

/// Instance.new by class, in the parity bench: a Part 0.83 us, a MeshPart 1.89, a Model 0.58, a
/// Frame 1.07, an ImageLabel 0.65 and ImageButton 1.07, a TextButton 1.44, a ScreenGui 1.54, a BillboardGui 1.18, a UIListLayout 1.41,
/// a UIGradient 0.92, UIPadding and UIScale 0.72-0.78, a Motor6D 0.91, a Weld 0.52, and a Folder, Attachment, Bone, BindableEvent,
/// NumberValue, light, Highlight, Trail, Sparkles or WeldConstraint 0.32-0.38 (median 0.36). Humanoid, Animator and SurfaceAppearance keep a
/// Studio client's figures (no row).
pub fn created(reflection: &Reflection, class: ClassId) -> f64 {
    1e-6 * match &*reflection.class(class).name {
        "Humanoid" => 4.3,
        "TextLabel" | "TextButton" | "TextBox" => 1.60,
        "MeshPart" => 1.65,
        "ScreenGui" => 1.38,
        "BillboardGui" | "SurfaceGui" => 1.18,
        "Animator" => 1.6,
        "UIListLayout" | "UIGridLayout" | "UITableLayout" | "UIPageLayout" => 1.41,
        "ImageButton" => 0.84,
        "ImageLabel" => 0.65,
        "UIGradient" => 0.92,
        "Motor6D" => 0.91,
        "Model" => 0.52,
        "Weld" => 0.52,
        "SurfaceAppearance" => 1.2,
        _ if reflection.is_a(class, "BasePart") => 0.83,
        _ if reflection.is_a(class, "GuiObject") => 1.07,
        _ if reflection.is_a(class, "UIComponent") => 0.75,
        _ => 0.37,
    }
}

/// An instance copied by Clone, in the parity bench: a Part 3.46 us alone, 3.44 a part in a Folder or
/// Model of parts (the Folder or Model 0.48), a MeshPart 5.83, a ParticleEmitter 3.04, a TextLabel 4.69, a UIGradient 2.47, an Attachment
/// or Beam inside an effect's part 1.27; a GUI card's frames, image and UI modifiers are the old edit table's figures scaled to the
/// card's 21.9 us. Humanoid, Motor6D, Sound, ScrollingFrame and the Value, Constraint and light classes keep the edit place's figures.
pub fn cloned(reflection: &Reflection, class: ClassId) -> f64 {
    clone_price(reflection.class(class), || reflection.is_a(class, "Constraint") || reflection.is_a(class, "Light"))
}

// The shared instance table and registered animation snapshots use the same per-node price.
fn clone_price(info: &crate::reflection::ClassInfo, light_or_constraint: impl FnOnce() -> bool) -> f64 {
    use crate::reflection::class_flags as cf;
    1e-6 * match &*info.name {
        // Same-frame repeats on a 0.751 playing client. Separate the keys from their nested poses
        // by copying the same sequence without the poses. Reading a cold source is extra (clone_cold).
        "Keyframe" => 1.12,
        "Pose" => 1.42,
        "Humanoid" => 9.5,
        "TextLabel" | "TextButton" | "TextBox" => 4.69,
        "MeshPart" => 5.83,
        "ScrollingFrame" => 5.6,
        "ImageLabel" | "ImageButton" => 3.0,
        "ParticleEmitter" => 3.04,
        "UIGradient" => 2.47,
        "Model" | "Folder" => 0.48,
        "Motor6D" => 2.3,
        "Attachment" | "Beam" => 1.27,
        "UIListLayout" | "ScreenGui" | "CanvasGroup" | "BillboardGui" | "SurfaceGui" => 3.3,
        "Sound" => 2.5,
        _ if info.flags & cf::BASE_PART != 0 => 3.44,
        _ if info.flags & cf::GUI_OBJECT != 0 => 2.9,
        _ if info.flags & cf::UI_COMPONENT != 0 => 1.5,
        _ if info.flags & cf::VALUE_BASE != 0 || light_or_constraint() => 1.25,
        _ => 1.8,
    }
}

/// A named method's call, beyond what it lists; [`CALL`] for one the table does not name.
pub fn method(name: &str) -> f64 {
    named_method(name).unwrap_or(CALL)
}

/// [`method`]'s price for the methods its table names
fn named_method(name: &str) -> Option<f64> {
    Some(1e-6 * match name {
        // (Model:PivotTo, ScaleTo, GetPivot and the rest of the Luau-served model methods price themselves,
        // services.luau Priced; a Part's PivotTo too)
        "Fire" => 0.045 + FIRE * 1e6,
        // (the parity bench, beyond the Luau around the call: IsA 25 ns, GetFullName 102, GetPlayers 69, HasTag 41-43, GetTags of a
        // part with none 73, AddTag 393, RemoveTag 156 [single recorded row method.CollectionService.RemoveTag = 170.1 ns whole],
        // Emit(1) 383, Camera:WorldToViewportPoint 200, GetAttribute 38-40, TweenService:Create 1.31 us;
        // a ray and a bounds query by what they meet, `RAY_MET` and `QUERY_BOX_PART`; IsDescendantOf has rows only in the held-out
        // third: a Studio client's 0.015)
        "IsA" => 0.025,
        "IsDescendantOf" | "IsAncestorOf" => 0.015,
        "GetChildren" | "GetDescendants" => 0.039,
        "FindFirstChild" | "FindFirstChildOfClass" | "FindFirstChildWhichIsA" | "FindFirstAncestor" | "FindFirstAncestorOfClass" | "FindFirstAncestorWhichIsA" => 0.048,
        // (the bench's row, Workspace.ParityScene.Tree100.N1_1.N2_1, less its 5 names and 39 bytes: [`full_name`])
        "GetFullName" => 0.102 - (5.0 * FULL_NAME_NAME + 39.0 * FULL_NAME_BYTE) * 1e6,
        "GetPlayers" => 0.069,
        "HasTag" => 0.042,
        "GetTags" => 0.073,
        "AddTag" => 0.39,
        "RemoveTag" => 0.155,
        "Emit" => 0.29,
        "WorldToViewportPoint" | "WorldToScreenPoint" | "ViewportPointToRay" | "ScreenPointToRay" => 0.20,
        "GetAttribute" => 0.047,
        "Create" => 1.31,
        // (a miss with no filter: the bench's held-out 0.17 us, a headless 0.747 client 0.19 to 0.23; its miss with an Include
        // filter of one part, 0.27 here before, is this and the list's read, PARAMS_LIST: 0.31 to 0.33 on the same client)
        "Raycast" => 0.19,
        // (the bench's misses: a ray's, since PARAMS_LIST is priced separately; what they cross: SPHERE_CROSSED, BLOCK_CROSSED)
        "Blockcast" | "Spherecast" | "Shapecast" => 0.19,
        "GetPartBoundsInBox" | "GetPartBoundsInRadius" => 0.15,
        "GetPartsInPart" => 0.243,
        // (the Region3 queries and ArePartsTouchingOthers: an empty call in a playing client, less the 0.09 us its GetPartBoundsInBox took
        // over this table's 0.15 beside it (0.40, 0.42 and 0.27 us); what they find: `REGION_FOUND`, `TOUCHING_LIST`)
        "FindPartsInRegion3" | "FindPartsInRegion3WithIgnoreList" | "FindPartsInRegion3WithWhiteList" | "findPartsInRegion3" => 0.31,
        "IsRegion3Empty" | "IsRegion3EmptyWithIgnoreList" => 0.33,
        "ArePartsTouchingOthers" => 0.18,
        // (HttpService:JSONEncode and JSONDecode: the call, and by what they handle `json`)
        "JSONEncode" | "JSONDecode" => JSON_CALL * 1e6,
        // (TweenService:GetValue of a linear alpha 51.8 ns whole, 27 beyond the Luau around it)
        "GetValue" => 0.027,
        // ReflectionService:GetClass's call; what its lookup and answer add is `REFLECTED_NAME_BYTE`'s and after
        "GetClass" => 0.033,
        // (the member queries' lookup: a name no class has, 0.06 us whole on a client and 0.01 of Luau here; what an answer makes is
        // `REFLECTED_MEMBER_LIST`'s and after)
        "GetPropertiesOfClass" | "GetMethodsOfClass" | "GetEventsOfClass" => 0.05,
        // (EncodingService:GetDecompressedBufferSize, 0.045-0.05 us in all on a headless 0.747 client, three sessions; its other members
        // add what they handle: `hash_algorithm_prices` and after)
        "GetDecompressedBufferSize" => 0.035,
        // (SharedTableRegistry, whose methods are the engine's Luau (services.luau): a playing client and a server, Studio 0.747, two
        // sessions each, 1,000 calls a sample beside a part's unchanged CastShadow write: GetSharedTable 0.16-0.19 us, SetSharedTable of
        // the table the name holds 0.42-0.44)
        "GetSharedTable" => 0.15,
        "SetSharedTable" => 0.41,
        // (TeleportService's settings, services.luau: two headless 0.747 clients and servers, 300 calls a sample, scaled as
        // `TELEPORT_REFUSED_SERVER`'s: a write of a number or of a table of two 12.9 to 14.2 us, a read 0.06 to 0.15; an argument
        // TeleportAsync cannot cast 4.8 to 5.2 whole, ReserveServer's 4.4 to 4.7)
        "SetTeleportSetting" => 13.3,
        "GetTeleportSetting" => 0.03,
        "TeleportAsync" => 1.4,
        "ReserveServer" | "ReserveServerAsync" => 1.0,
        // the Luau-served model queries add their own MODEL_QUERY
        "GetPivot" | "GetScale" | "GetBoundingBox" | "GetExtentsSize" | "PivotTo" | "ScaleTo" => 0.0,
        // (the part methods of world/parts.rs and gravity.rs: a headless 0.747 client, two sessions, the median of 9 samples of 200 calls
        // less an empty loop; what they list: `CONNECTED_PART`, `JOINT_LISTED`)
        "GetRootPart" => 0.055,
        // (Humanoid's, two headless 0.747 client sessions as `DAMAGE_TAKEN`'s: GetState 0.097 us whole, ChangeState 0.130,
        // SetStateEnabled 0.174, GetStateEnabled 0.137, TakeDamage 0.09 to 0.12 when it changes nothing)
        "GetState" => 0.066,
        "ChangeState" => 0.075,
        "SetStateEnabled" => 0.106,
        "GetStateEnabled" => 0.082,
        "TakeDamage" | "takeDamage" => 0.07,
        "GetConnectedParts" => 0.278,
        "GetJoints" => 0.175,
        "GetNoCollisionConstraints" => 0.14,
        "IsGrounded" => 0.055,
        "GetRenderCFrame" | "GetClosestPointOnSurface" => 0.07,
        "GetVelocityAtPosition" => 0.065,
        "AngularAccelerationToTorque" | "TorqueToAngularAcceleration" => 0.085,
        "CanCollideWith" => 0.09,
        // EditableMesh (capture, a 13,515-vertex mesh; playtest the two weights calls 0.84 us)
        "GetVertexBoneWeights" => 0.44,
        "GetVertexBones" => 0.55,
        "GetFaceVertices" => 0.3,
        "GetFaceColors" => 0.22,
        "GetFaceNormals" | "GetFaceUVs" => 0.22,
        "GetPosition" | "GetNormal" | "GetUV" => 0.33,
        "GetBoneName" => 1.0,
        "GetColor" | "GetColorAlpha" => 0.09,
        "SetColorAlpha" | "SetColor" => 0.1,
        "SetFaceColors" | "SetFaceNormals" | "SetFaceUVs" => 0.15,
        "SetPosition" | "SetNormal" | "SetUV" => 0.15,
        "RemoveFace" => 0.29,
        // LocalizationTable, Translator and LocalizationService (a 0.747 playing client; what they read and write besides:
        // `LOCALIZATION_ENTRY_SET` and after): GetTranslator 0.83-1.15 us (a new instance; the service's translators priced
        // alike, unmeasured: GetTranslatorForLocaleAsync waits on the web), GetString 0.12-0.18, SetEntry of a key it has
        // 0.24-0.41 whatever the table's size (the other entry methods priced alike), GetContents 0.17 beyond its bytes, a
        // FormatByKey with no parameters 0.36-0.64, Translate 9.1-9.7 on a loaded machine whatever it found
        "SetEntries" | "SetContents" => 1.0,
        "GetEntries" | "GetTableEntries" => 0.3,
        "GetTranslator" | "GetTranslatorForPlayer" | "GetTranslatorForPlayerAsync" | "GetTranslatorForLocaleAsync" => 0.85,
        "GetString" => 0.13,
        "SetEntry" | "SetEntryValue" | "SetEntryContext" | "SetEntryKey" | "SetEntrySource" | "SetEntryExample" | "RemoveEntry" | "RemoveEntryValue"
        | "RemoveTargetLocale" => 0.3,
        "GetContents" => 0.17,
        "FormatByKey" => 0.45,
        "Translate" => 8.0,
        // (PathfindingService and Path: `PATH_PARAMETERS`)
        "CreatePath" => 0.6,
        "GetWaypoints" | "GetPointCoordinates" => 0.08,
        "CheckOcclusionAsync" => 0.108,
        // (the text filter, TextService's and Chat's: `TEXT_FILTER_RESULT`)
        "FilterStringAsync" => 0.24,
        "FilterStringForBroadcast" => 0.18,
        "GetNonChatStringForBroadcastAsync" => 0.066,
        "GetNonChatStringForUserAsync" | "GetChatForUserAsync" => 0.13,
        // (ContextActionService: `ACTION_INPUT`; SetCore: `NOTIFICATION_SENT`)
        "BindAction" | "BindActionAtPriority" | "BindActionToInputTypes" => 0.1,
        "UnbindAction" => 0.05,
        "UnbindAllActions" | "UnbindActivate" => 0.036,
        "GetBoundActionInfo" => 0.21,
        "GetAllBoundActionInfo" => 0.18,
        "SetTitle" | "SetImage" => 0.69,
        "SetDescription" => 0.75,
        "GetButton" => 0.145,
        "BindActivate" => 0.078,
        "GetCurrentLocalToolIcon" => 0.07,
        "SetCore" => 2.1,
        // (StyleRule's and StyleBase's, beyond the Luau around them: two headless 0.747 client sessions, 2,000 calls a sample less an
        // empty loop: SetProperty of the same or a new value 0.45-0.48 us, GetProperty 0.10-0.16, GetProperties of one entry 0.65-0.68,
        // GetStyleRules of one rule 0.30-0.77; a Selector write is a GUI-less instance's write, 0.28-0.34, and SetAttribute's price
        // stands for a token's, 0.52-0.57)
        "SetProperty" => 0.46,
        "GetProperty" => 0.12,
        "GetProperties" => 0.66,
        "GetStyleRules" => 0.30,
        _ => return None,
    })
}

/// The bench lists players on Players. Team filters its own members and borrows that price.
pub fn method_kinds_for(reflection: &Reflection, class: ClassId, name: &str) -> u8 {
    if name == "GetPlayers" && reflection.is_a(class, "Team") {
        return kind::DEFAULTED;
    }
    method_kinds(name)
}

/// Where [`method`]'s price for `name` came from ([`kind`] bits): a method the table does not name borrows [`CALL`], Shapecast the
/// Blockcast's, and the localization methods priced alike another's (defaulted); EditableMesh's methods and IsDescendantOf / IsAncestorOf were measured in a Studio capture or playtest
/// (Studio-era); the Region3 queries (FindPartsInRegion3, its WithIgnoreList / WithWhiteList variants and
/// findPartsInRegion3, IsRegion3Empty, IsRegion3EmptyWithIgnoreList) and ArePartsTouchingOthers were timed with os.clock in a Studio
/// 0.748 playing client (world/region.rs: `REGION_FOUND`, `TOUCHING_LIST`); the rest in the parity bench's client sessions.
pub fn method_kinds(name: &str) -> u8 {
    match name {
        "Shapecast" | "GetTranslatorForPlayer" | "GetTranslatorForPlayerAsync" | "GetTranslatorForLocaleAsync" | "SetEntryValue" | "SetEntryContext"
        | "SetEntryKey" | "SetEntrySource" | "SetEntryExample" | "RemoveEntry" | "RemoveEntryValue" | "RemoveTargetLocale" => kind::DEFAULTED,
        "IsDescendantOf" | "IsAncestorOf" | "GetVertexBoneWeights" | "GetVertexBones" | "GetFaceVertices" | "GetFaceColors" | "GetFaceNormals"
        | "GetFaceUVs" | "GetPosition" | "GetNormal" | "GetUV" | "GetBoneName" | "GetColor" | "GetColorAlpha" | "SetColorAlpha" | "SetColor"
        | "SetFaceColors" | "SetFaceNormals" | "SetFaceUVs" | "SetPosition" | "SetNormal" | "SetUV" | "RemoveFace" => kind::STUDIO,
        _ if named_method(name).is_some() => 0,
        _ => kind::DEFAULTED,
    }
}

/// Where [`write`]'s price came from: a part's Size in the Workspace is Studio's ratio to CFrame applied to the bench's CFrame
/// (defaulted), and a property of a class the table does not name borrows 0.30 us (defaulted); a changed Text write with AutoLocalize is
/// the bench's; a member of [`measured_whole`] was measured by itself; the rest the parity bench measured.
pub fn write_kinds(reflection: &Reflection, class: ClassId, property: &str, changed: bool, placed: bool) -> u8 {
    if !changed || property == "Name" || measured_whole(&reflection.class(class).name, property) {
        return 0;
    }
    if reflection.is_a(class, "BasePart") {
        return if placed && property == "Size" { kind::DEFAULTED } else { 0 };
    }
    let named = (property == "Transform" && (reflection.is_a(class, "Motor6D") || reflection.is_a(class, "Bone")))
        || ((property == "C0" || property == "C1") && reflection.is_a(class, "JointInstance"))
        || (property == "Text" && matches!(&*reflection.class(class).name, "TextLabel" | "TextButton" | "TextBox"))
        || (&*reflection.class(class).name == "Camera" && camera_write(property, placed).is_some())
        || reflection.is_a(class, "Attachment")
        || reflection.is_a(class, "GuiObject")
        || reflection.is_a(class, "UIComponent")
        || ["ParticleEmitter", "Beam", "Trail", "Light", "Highlight", "Fire", "Smoke", "Sparkles"].iter().any(|kind| reflection.is_a(class, kind));
    if named { 0 } else { kind::DEFAULTED }
}

/// Where [`created`]'s price came from: Humanoid, Animator and SurfaceAppearance keep a Studio client's figures (Studio-era)
pub fn created_kinds(reflection: &Reflection, class: ClassId) -> u8 {
    match &*reflection.class(class).name {
        "Humanoid" | "Animator" | "SurfaceAppearance" => kind::STUDIO,
        _ => 0,
    }
}

/// Where [`cloned`]'s price came from: Humanoid, Motor6D, Sound, ScrollingFrame, an image or a GUI card's parts, the layouts and the
/// Value, Constraint and light classes keep the edit place's figures (Studio-era); a class the table does not name borrows 1.8 us
/// (defaulted)
pub fn cloned_kinds(reflection: &Reflection, class: ClassId) -> u8 {
    match &*reflection.class(class).name {
        "Keyframe" | "Pose" => 0,
        "TextLabel" | "TextButton" | "TextBox" | "MeshPart" | "ParticleEmitter" | "UIGradient" | "Model" | "Folder" | "Attachment" | "Beam" => 0,
        "Humanoid" | "ScrollingFrame" | "ImageLabel" | "ImageButton" | "Motor6D" | "UIListLayout" | "ScreenGui" | "CanvasGroup" | "BillboardGui" | "SurfaceGui"
        | "Sound" => kind::STUDIO,
        _ if reflection.is_a(class, "BasePart") => 0,
        _ if reflection.is_a(class, "GuiObject") || reflection.is_a(class, "UIComponent") => kind::STUDIO,
        _ if reflection.is_a(class, "ValueBase") || reflection.is_a(class, "Constraint") || reflection.is_a(class, "Light") => kind::STUDIO,
        _ => kind::DEFAULTED,
    }
}

/// A subtree entering or leaving the DataModel: `MOVE_BASE` once and an instance of it by class, in the parity bench
/// (a move in and a move out, averaged): a Folder 0.52 us, a Folder of 10 NumberValues 0.96 (so 0.044 an instance), a Part 1.47, a
/// Model of 3 parts 4.12 (so 1.10 a part, the lone Part 1.0), a Frame into a ScreenGui 1.17, an Attachment into a part 0.58. A Studio
/// capture read these 5-60x dearer (2.7-14.0 us an instance): its Explorer adds and removes a row for each. An unanchored part
/// resting on others costs far more to take out (capture: 0.5-1.3 ms), which is not modelled. The move's ancestor chains are priced
/// apart (`reparent_chains`), so `MOVE_BASE` is the bench's 0.47 us less what the bench's own chains cost (nil to a Folder 4
/// ancestors deep in the workspace and back, averaged).
pub fn moved(reflection: &Reflection, class: ClassId) -> f64 {
    1e-6 * if reflection.is_a(class, "BasePart") {
        1.20
    } else if reflection.is_a(class, "GuiObject") {
        0.78
    } else if reflection.is_a(class, "Attachment") {
        0.12
    } else {
        0.055
    }
}

/// The client the prices were measured in, as the profile's headline names it: the parity bench's sessions (tools/cost-parity,
/// reference/), a playing client (Studio 0.744's engine, and 0.747's since string.split's refit) rendering a game's match place on one
/// desktop PC, not Studio
pub const REFERENCE_CLIENT: &str = "a rendered playing client (Studio 0.744 and 0.747 engines) of a game's match place, one desktop PC";

/// A component's band in [`BENCH_BANDS`]
pub struct BenchBand {
    pub component: &'static str,
    /// The rows it was measured on
    pub rows: usize,
    /// r-engine / client at the 10th and the 90th percentile (the range, for Studio-era)
    pub low: f64,
    pub high: f64,
}

/// r-engine / client by component of the work clock, on rows no fit saw ([`BenchBand`]: rows, 10th percentile, 90th percentile). Luau, engine,
/// dispatch and collector are the parity bench's held-out rows (a third of the corpus by a hash of the names; each row against the
/// fastest of the reference sessions in tools/cost-parity/reference): Luau the language and library rows the clock prices (lang, native,
/// lib, libsize, loop; the large buffer rows, which count bytes it prices at nothing, are left out, as a profile prints those bytes as
/// unpriced: [`LUAU_BUFFER_FRESH_BYTE`]), engine the engine calls' families (read, write, method, find, attr, create, clone, parent, destroy, tween, datatype, json),
/// dispatch the signal and task rows, collector the churn rows (gc). Cold is not a test of the cold charges alone: it is the macro
/// bench's 13 held-out rows (notes/macro: nine attacks' casts, a card grid and a server loop), the whole work clock on a game's code
/// where cold charges weigh most, against a client's script time, measured with the prices before the size fit. Studio-era is the
/// Studio playtest client's prices against the bench's interpreted rows (their range: the only rows that test a Studio-era price), and
/// defaulted what a borrowed price reads against what the bench measured for the calls it would stand in for (the 55 method rows at
/// CALL's 58 ns). A profile weighs them by its own work (profiler/report.rs fidelity_json). Luau, engine, dispatch and collector are
/// read against the 0.744 and the 0.747 sessions (bands.py --priced).
pub const BENCH_BANDS: &[BenchBand] = &[
    BenchBand { component: "luau", rows: 78, low: 0.51, high: 1.42 },
    BenchBand { component: "engine", rows: 94, low: 0.67, high: 1.29 },
    BenchBand { component: "collector", rows: 4, low: 0.70, high: 0.96 },
    BenchBand { component: "cold", rows: 13, low: 0.53, high: 1.06 },
    BenchBand { component: "dispatch", rows: 6, low: 0.88, high: 1.92 },
    BenchBand { component: "studio", rows: 35, low: 0.45, high: 2.1 },
    BenchBand { component: "defaulted", rows: 55, low: 0.01, high: 1.42 },
];
/// r-engine / client over all 182 held-out rows of the parity bench (against the fastest of the 0.744 and 0.747 sessions, 10th to 90th
/// percentile; median |err| 16.5 %, median |ln(r-engine/client)| 15.8 %, p90/p10 2.14x, including all 7 held-out large buffer rows, priced
/// across cache tiers).
pub const FIDELITY_BAND: (f64, f64) = (0.63, 1.35);

/// What the work clock is beside a client's own time where no profile weighs it by its own work (`r-engine profile try`'s comparison): the
/// held-out bands above, and what is not modelled. A profile's summary gives its own band (profiler/report.rs fidelity_json), so nobody
/// reads the clock as a client's where it is not one.
pub const FIDELITY: &str = "fidelity: the work clock reads 0.63-1.35x a client's time on all 182 held-out rows of the parity bench (10th to 90th percentile; Luau 0.51-1.42x including cache-tiered large buffers, engine calls 0.67-1.29x, the collector 0.70-0.96x, dispatch 0.88-1.92x), and a game's held-out per-frame code and attack casts 0.53-1.06x with their cold charges (measured before the size fit); a profile weighs these by its own work (profile.json fidelity). Not modelled: code and data a client finds cold after frames unused (a held-out cast's own Luau reads 0.3-1.0x a client), where data lies in memory (made together in one loop it reads dear), what a layout leaves warm, and the cold of each node a large walk visits (priced once a call). Size a cut in a client";

/// What the Luau VM did since it started (vendor/luau0-src, patches/luau/02-work-counters.patch: lua_workcounters)
pub use crate::luau::ffi::{lua_WorkCounters as VmCounters, lua_workcounters};

/// What [`luau`] reads of a VM's counters as they were at some moment, kept to price that moment later (the script
/// timeout's start of a resumption: watchdog.rs `begin`).
///
/// A copy of the whole struct is 6,360 bytes, made at every resumption for a price that is asked for only when a
/// resumption runs long. [`luau`] reads less than a third of it: the opcode slots the VM has opcodes for of `ops` and
/// `nativeops` ([`ACTIVE_OP_SLOTS`]; the slots past them only when one of them counts, which no VM's do), the hostops no
/// opcode reaches (four library counters, three integer key counts, three error counts and [`FIRST_SPECIAL_SLOT`] on) and 23 counts beside them. Those are what is copied, 2,096 bytes, and the
/// price is [`luau`]'s own of them: the same sum of the same numbers.
pub struct KeptCounters {
    counters: Box<VmCounters>,
    /// Whether the kept `ops` and `nativeops` hold counts past [`ACTIVE_OP_SLOTS`]
    #[doc(hidden)]
    pub tails: [bool; 2],
}

impl Default for KeptCounters {
    fn default() -> Self {
        // (all integers: zero is a valid VmCounters)
        KeptCounters { counters: Box::new(unsafe { std::mem::zeroed() }), tails: [false; 2] }
    }
}

impl KeptCounters {
    /// Keeps `live` as it is now.
    #[inline]
    pub fn keep(&mut self, live: &VmCounters) {
        #[inline]
        fn ops(live: &[u64; 256], kept: &mut [u64; 256], tail: &mut bool) {
            kept[..ACTIVE_OP_SLOTS].copy_from_slice(&live[..ACTIVE_OP_SLOTS]);
            if live[ACTIVE_OP_SLOTS..].iter().fold(0u64, |acc, &count| acc | count) != 0 {
                kept[ACTIVE_OP_SLOTS..].copy_from_slice(&live[ACTIVE_OP_SLOTS..]);
                *tail = true;
            } else if *tail {
                kept[ACTIVE_OP_SLOTS..].fill(0);
                *tail = false;
            }
        }
        let kept = &mut *self.counters;
        ops(&live.ops, &mut kept.ops, &mut self.tails[0]);
        ops(&live.nativeops, &mut kept.nativeops, &mut self.tails[1]);
        kept.hostops[FORMAT_OTHER_SLOT..=HASH_REHASHED_OTHER_SLOT].copy_from_slice(&live.hostops[FORMAT_OTHER_SLOT..=HASH_REHASHED_OTHER_SLOT]);
        kept.hostops[INTEGER_EMPTY_SLOT..ERROR_GATE_SLOT].copy_from_slice(&live.hostops[INTEGER_EMPTY_SLOT..ERROR_GATE_SLOT]);
        kept.hostops[FIRST_SPECIAL_SLOT..].copy_from_slice(&live.hostops[FIRST_SPECIAL_SLOT..]);
        kept.ccalls = live.ccalls;
        kept.hostcalls = live.hostcalls;
        kept.objects = live.objects;
        kept.stored = live.stored;
        kept.rehashed = live.rehashed;
        kept.hostnanos = live.hostnanos;
        kept.vectormagnitudes = live.vectormagnitudes;
        kept.vectorunits = live.vectorunits;
        kept.vectormethods = live.vectormethods;
        kept.slowimports = live.slowimports;
        kept.numtostr = live.numtostr;
        kept.sortcompares = live.sortcompares;
        kept.sortcalls = live.sortcalls;
        kept.createitems = live.createitems;
        kept.cloneitems = live.cloneitems;
        kept.concatitems = live.concatitems;
        kept.splitparts = live.splitparts;
        kept.formats = live.formats;
        kept.newstrings = live.newstrings;
        kept.coldtables = live.coldtables;
        kept.coldclosures = live.coldclosures;
        kept.coldprotos = live.coldprotos;
        kept.coldcode = live.coldcode;
    }

    /// [`luau`] of the counters as they were kept
    #[inline]
    pub fn seconds(&self) -> f64 {
        luau(&self.counters)
    }
}

use crate::luau::ffi::{lua_coldframe, lua_coldstep, lua_coldtracking, lua_setgcclock,
    lua_sethostcfunctions, lua_setsafeglobalbase, lua_setsafesandbox, lua_setworkcounting,
    lua_setworkexempt, lua_setworknative, lua_workmute};

/// Turns the VM's cold touches on or off (patches/luau/13-cold-touches.patch `lua_coldtracking`): on, the first touch in a frame of a table, Luau closure
/// or function made before the frame is counted (VmCounters `coldtables` and below) and priced ([`luau`]). A host that charges scripts'
/// Luau (it interprets them) turns it on; nothing a script reads changes either way.
pub fn cold_tracking(lua: &crate::luau::Lua, on: bool) {
    unsafe { lua_coldtracking(lua.state(), on as std::ffi::c_int) }
}

/// A frame begins for the VM's cold touches: every object is cold again ([`cold_tracking`]).
pub fn cold_frame(lua: &crate::luau::Lua) {
    unsafe {
        settle_new_data(lua_workcounters(lua.state()));
        lua_coldframe(lua.state())
    }
}

/// The running frame goes on after other work of the engine's: every object is cold again, in the same frame (a function its first
/// part ran is no rare one: [`LUAU_RARE_PROTO`]). A playing client's scripts run in two parts of a frame: input and the render step's
/// before the engine prepares the picture, the simulation's events and Heartbeat's after it. What the first part used is out of the
/// caches again for the second: client 0.751, a game's Heartbeat system read `Workspace.CurrentCamera` in 2.9 us and the camera's CFrame
/// in 1.5 to 1.9, right after a render step that had read both.
pub fn cold_step(lua: &crate::luau::Lua) {
    unsafe {
        settle_new_data(lua_workcounters(lua.state()));
        lua_coldstep(lua.state())
    }
}

/// The garbage collector's clock: the scripts' own Luau work so far, measured at fixed prices ([`collector_work`]).
/// Luau paces its collector by the time a cycle took (lgc.cpp getheaptrigger: the allocation rate and the mark phase's length set
/// the next cycle's trigger), read from the wall clock, so on a busy machine the collector stepped at other points in every run:
/// `string.sub` and the other allocating fast calls give way to their C function while a step is due, a string is made again or
/// found alive, and the work clock's counts moved by a few instructions and calls; a script that slices its work by an os.clock
/// budget then took other frames (a cutscene recorded differently in 1 run of 20 to 2 of 3 cold runs, and between a one-shot run and
/// a warm service's). On this clock it steps at the same points in every run. The engine calls' charges stay out of it: the engine's
/// own bookkeeping charges some (mounting the harness enters the DataModel), and a one-shot run and a service do that differently.
struct GcClock {
    counters: *const VmCounters,
}

unsafe extern "C-unwind" fn gc_clock(ud: *mut std::ffi::c_void) -> f64 {
    // (called from inside an allocation: reads the VM's own counters, nothing that could be borrowed or raise)
    let clock = unsafe { &*(ud as *const GcClock) };
    collector_work(unsafe { &*clock.counters })
}

/// Number of leading opcode slots covering all Luau opcodes (`LOP__COUNT == 95`, bit 7 is `LUAU_INSN_COLD`).
#[doc(hidden)]
pub const ACTIVE_OP_SLOTS: usize = 96;

#[inline]
fn sum_op_prices(counts: &[u64; 256], prices: &[f64; 256]) -> f64 {
    let mut sum: f64 = counts[..ACTIVE_OP_SLOTS]
        .iter()
        .zip(prices[..ACTIVE_OP_SLOTS].iter())
        .map(|(&count, &price)| count as f64 * price)
        .sum();
    if counts[ACTIVE_OP_SLOTS..].iter().fold(0u64, |acc, &v| acc | v) != 0 {
        for (&count, &price) in counts[ACTIVE_OP_SLOTS..].iter().zip(prices[ACTIVE_OP_SLOTS..].iter()) {
            sum += count as f64 * price;
        }
    }
    sum
}

/// The scripts' work as the collector's clock measures it: the counters at the prices the work clock had when the collector took
/// this clock (an instruction 1.6 ns, a call 8.5 more, a fast call 2.3 more, an object 22, ...; a native module's instructions as
/// interpreted ones), not [`luau`]'s, so that a price measured anew does not move where the collector steps: its points move what
/// the counters see (an allocating fast call gives way to its C function while a step is due) and every memory reading a script
/// takes. (Priced at [`luau`]'s, the parity bench's 24 new strings read -208 bytes: a step fell inside every round.)
pub fn collector_work(c: &VmCounters) -> f64 {
    const CALLS: [usize; 2] = [20, 21];
    const FASTCALLS: [usize; 5] = [60, 68, 73, 74, 75];
    let ops: u64 = c.ops.iter().sum::<u64>() + c.nativeops.iter().sum::<u64>();
    let calls: u64 = CALLS.iter().map(|&op| c.ops[op] + c.nativeops[op]).sum();
    let fastcalls: u64 = FASTCALLS.iter().map(|&op| c.ops[op] + c.nativeops[op]).sum();
    1e-9 * (ops as f64 * 1.6
        + calls as f64 * 8.5
        + fastcalls as f64 * 2.3
        + c.objects as f64 * 22.0
        + c.stored as f64 * 0.4
        + c.rehashed as f64 * 12.0
        + c.ccalls as f64 * 5.0
        + c.hostcalls as f64 * 15.0
        + c.hostnanos as f64
        + c.vectormagnitudes as f64 * 12.5
        + c.vectorunits as f64 * 9.1
        - c.vectormethods as f64 * 9.0)
}

/// The addresses [`mark_host_functions`] has marked: what the VM knows the engine's own C functions by
static HOST_FUNCTIONS: std::sync::Mutex<std::collections::BTreeSet<usize>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// The addresses the VM knows the engine's own C functions by, for the test that looks each of them up from what a script holds
/// (engine_function_tests.rs)
#[doc(hidden)]
pub fn host_functions() -> std::collections::BTreeSet<usize> {
    HOST_FUNCTIONS.lock().unwrap_or_else(|poison| poison.into_inner()).clone()
}

/// Register the addresses that serve engine operations for the VM's library counts.
pub fn mark_host_functions(functions: &[crate::luau::ffi::lua_CFunction]) {
    let trampoline = crate::luau::Lua::host_trampoline();
    HOST_FUNCTIONS.lock().unwrap_or_else(|poison| poison.into_inner()).extend(functions.iter().chain([&trampoline]).map(|&function| function as *const () as usize));
    unsafe { lua_sethostcfunctions(functions.as_ptr(), functions.len() as std::ffi::c_int, Some(trampoline)) };
}

pub fn install_gc_clock(lua: &crate::luau::Lua, counters: *const VmCounters) -> crate::luau::Result<()> {
    struct Owned(#[allow(dead_code)] Box<GcClock>);
    let clock = Box::new(GcClock { counters });
    let ud = &*clock as *const GcClock as usize;
    lua.set_app_data(Owned(clock))?;
    unsafe { lua.with_state(0, |state| lua_setgcclock(state, Some(gc_clock), ud as *mut std::ffi::c_void)) }
}

/// Mutes (or unmutes) the native datatype charges of the VM while the engine's Luau prices a call as a whole (`R.Mute`).
pub fn mute_host_nanos(lua: &crate::luau::Lua, on: bool) {
    unsafe { lua_workmute(lua.state(), on as std::ffi::c_int) }
}

/// Turns the VM's work counters on or off (patches/luau/21-work-counting-toggle.patch).
/// Off, scripts run without per-instruction or per-allocation counting and the collector paces itself by the wall clock.
pub fn set_work_counting(lua: &crate::luau::Lua, on: bool) {
    unsafe {
        let _ = lua.with_state(0, |state| {
            lua_setworkcounting(state, on as std::ffi::c_int);
            if !on {
                lua_setgcclock(state, None, std::ptr::null_mut());
            }
        });
    }
}

/// Whether chunks loaded from here on count what a code generator would compile as native code, so it is priced with
/// [`NATIVE_OPS`] (patches/luau/43-work-native-switch.patch): off for a VM of a device that runs no native code.
pub fn set_work_native(lua: &crate::luau::Lua, on: bool) {
    unsafe {
        let _ = lua.with_state(0, |state| lua_setworknative(state, on as std::ffi::c_int));
    }
}

/// Marks a Luau chunk (compiled with mutable sandbox globals) so `setfenv` can preserve `safeenv`
/// when the target sandbox environment only overrides those globals over the immutable shared base.
pub fn set_safe_sandbox(lua: &crate::luau::Lua, function: &crate::luau::Function) -> crate::luau::Result<()> {
    unsafe { lua.with_state(1, |state| {
        lua.push_value(&crate::luau::Value::Function(function.clone()))?;
        lua_setsafesandbox(state, -1);
        Ok(())
    })? }
}

/// Registers the immutable shared global base table for safe-sandbox `setfenv` preservation.
pub fn set_safe_global_base(lua: &crate::luau::Lua, table: &crate::luau::Table) -> crate::luau::Result<()> {
    unsafe {
        lua.with_state(1, |state| {
            lua.push_value(&crate::luau::Value::Table(table.clone()))?;
            crate::luau::ffi::lua_setreadonly(state, -1, 1);
            crate::luau::ffi::lua_setsafeenv(state, -1, 1);
            lua_setsafeglobalbase(state, -1);
            Ok(())
        })?
    }
}

/// Marks the engine's own Luau (the prelude, services, vector3.luau, record wrappers): Studio runs
/// that work in C++, so its instructions and what it allocates are not charged as a script's; a
/// script's call into it is ([`LUAU_HOSTCALL`]).
pub fn engine_luau(lua: &crate::luau::Lua, function: crate::luau::Function) -> crate::luau::Result<crate::luau::Function> {
    unsafe { lua.with_protected_state(1, |state| {
        lua.push_value(&crate::luau::Value::Function(function.clone()))?;
        lua_setworkexempt(state, -1);
        Ok::<_, crate::luau::Error>(())
    })?? };
    Ok(function)
}

/// The seconds scripts' own Luau work so far cost: each instruction by its kind ([`INTERPRETED_OPS`], and [`NATIVE_OPS`] for a
/// `--!native` module's, which a client compiles to machine code and runs 0.8-7.8x faster), the objects and table storage it makes,
/// the C and engine functions it calls, the imports it looks up ([`LUAU_SLOW_IMPORT`]) and the library's own loops (sorting, string
/// making, formatting: [`LUAU_NUMBER_STRING`] and below), which no instruction count sees. Linear in the counts ([`counted`]) but for
/// what new data adds in a game ([`new_data`]).
pub fn luau(c: &VmCounters) -> f64 {
    counted(c) + new_data_seconds(c)
}

/// [`luau`] without what new data adds ([`new_data`]): a weighted sum of the counts, which the profiler books count by count
/// (profiler/vm.rs `prices`)
pub fn counted(c: &VmCounters) -> f64 {
    let first = FirstUses::of(c);
    let interpreted: f64 = sum_op_prices(&c.ops, &INTERPRETED_OPS);
    let native: f64 = if c.nativeops.iter().fold(0u64, |acc, &v| acc | v) != 0 {
        sum_op_prices(&c.nativeops, &NATIVE_OPS)
    } else {
        0.0
    };
    1e-9 * (interpreted
        + native
        + c.objects as f64 * LUAU_OBJECT
        + c.stored as f64 * LUAU_STORED
        + c.rehashed as f64 * LUAU_REHASHED
        + c.ccalls as f64 * LUAU_CCALL
        + c.hostcalls as f64 * LUAU_HOSTCALL
        + c.hostnanos as f64
        + c.vectormagnitudes as f64 * VECTOR_MAGNITUDE
        + c.vectorunits as f64 * VECTOR_UNIT
        + c.vectormethods as f64 * VECTOR_METHOD
        + c.slowimports as f64 * LUAU_SLOW_IMPORT
        + c.numtostr as f64 * LUAU_NUMBER_STRING
        + c.newstrings as f64 * LUAU_NEW_STRING
        + c.sortcompares as f64 * LUAU_SORT_COMPARE
        + c.sortcalls as f64 * LUAU_SORT_CALL
        + c.createitems as f64 * LUAU_CREATE_ITEM
        + c.cloneitems as f64 * LUAU_CLONE_ITEM
        + c.concatitems as f64 * LUAU_CONCAT_ITEM
        + c.splitparts as f64 * LUAU_SPLIT_PART
        + c.formats as f64 * LUAU_FORMAT_TWO_STRINGS
        + c.hostops[FORMAT_DECIMAL_SLOT] as f64 * (LUAU_FORMAT_DECIMAL - LUAU_FORMAT_TWO_STRINGS)
        + c.hostops[FORMAT_OTHER_SLOT] as f64 * (LUAU_FORMAT - LUAU_FORMAT_TWO_STRINGS)
        + c.coldtables as f64 * first.table
        + c.coldclosures as f64 * first.closure
        + c.coldprotos as f64 * first.proto
        + c.coldcode as f64 * first.code
        + c.hostops[COLD_CFUNCS_SLOT] as f64 * first.cfunc
        + c.hostops[COLD_HOSTFUNCS_SLOT] as f64 * first.hostfunc
        + c.hostops[RARE_CFUNCS_SLOT] as f64 * first.rare_cfunc
        + c.hostops[RARE_HOSTFUNCS_SLOT] as f64 * first.rare_hostfunc
        + c.hostops[RARE_PROTOS_SLOT] as f64 * first.rare_proto
        + c.hostops[COLD_LINES_SLOT] as f64 * first.line
        + c.hostops[COLD_FEW_SLOT] as f64 * first.few
        + c.hostops[COLD_MOVED_SLOT] as f64 * first.moved
        + c.hostops[SCANNED_SLOT] as f64 * LUAU_SCANNED
        + c.hostops[MOVED_SLOT] as f64 * LUAU_MOVED
        + c.hostops[STRBYTES_SLOT] as f64 * LUAU_STRING_BYTE
        + c.hostops[STRSCANNED_SLOT] as f64 * LUAU_STRING_SCANNED
        + c.hostops[MATCHSTEPS_SLOT] as f64 * LUAU_MATCH_STEP
        + c.hostops[BUFBYTES_SLOT] as f64 * LUAU_BUFFER_BYTE
        + c.hostops[ALLOCBYTES_SLOT] as f64 * LUAU_ALLOCATED_BYTE
        + c.hostops[GCOBJECTS_SLOT] as f64 * LUAU_COLLECTOR_OBJECT
        + c.hostops[LIBOBJECTS_SLOT] as f64 * LUAU_LIBRARY_OBJECT
        + c.hostops[CASEBYTES_SLOT] as f64 * LUAU_CASE_BYTE
        + c.hostops[UTF8BYTES_SLOT] as f64 * LUAU_UTF8_BYTE
        + c.hostops[UTF8CHARS_SLOT] as f64 * LUAU_UTF8_CHAR
        + c.hostops[STRCHARS_SLOT] as f64 * LUAU_STRING_CHAR
        + c.hostops[BYTEVALUES_SLOT] as f64 * LUAU_BYTE_VALUE
        + c.hostops[BUFFERS_SLOT] as f64 * LUAU_SMALL_BUFFER
        + c.hostops[BUFFER_OVER_256_SLOT] as f64 * (LUAU_BUFFER - LUAU_SMALL_BUFFER)
        + c.hostops[FIELD_HITS_SLOT] as f64 * LUAU_FIELD_HIT
        + c.hostops[INTEGER_EMPTY_SLOT] as f64 * LUAU_INTEGER_EMPTY
        + c.hostops[INTEGER_MISSES_SLOT] as f64 * LUAU_INTEGER_MISS
        + c.hostops[INTEGER_HITS_SLOT] as f64 * LUAU_INTEGER_HIT
        + c.hostops[MATCHCLASSES_SLOT] as f64 * LUAU_MATCH_CLASS
        + c.hostops[HASHREHASHED_SLOT] as f64 * LUAU_HASH_SAME8_REHASHED
        + c.hostops[HASH_REHASHED_OTHER_SLOT] as f64 * (LUAU_HASH_REHASHED - LUAU_HASH_SAME8_REHASHED)
        + c.hostops[LARGEBLOCKS_SLOT] as f64 * LUAU_LARGE_BLOCK
        + c.hostops[BUFFRESH_SLOT] as f64 * LUAU_BUFFER_FRESH_BYTE
        + c.hostops[BUFBIGCOPY_SLOT] as f64 * LUAU_BUFFER_BIG_COPY_BYTE
        + c.hostops[LARGEBUFFER_SLOT] as f64 * LUAU_LARGE_BUFFER
        + c.hostops[BUFDRAMCOPY_SLOT] as f64 * LUAU_BUFFER_DRAM_COPY_BYTE
        + c.hostops[SCRIPT_ERRORS_SLOT] as f64 * (SCRIPT_ERROR * 1e9)
        + c.hostops[ERROR_BEATS_SLOT] as f64 * 20_000.0
        + c.hostops[EARLY_BEATS_SLOT] as f64 * 120_000.0
        + c.hostops[EARLY_ERRORS_SLOT] as f64 * 120_000.0
        + c.hostops[VM_CALLS_SLOT] as f64 * LUAU_VM_CALL)
}

/// How many of the instructions scripts ran read data that is new to the frame: all of them, up to as many as the frame ran for the first
/// time and [`DATA_TABLE`] for each table it touched first. A game's scripts read each frame through tables, arrays and values nothing
/// touched since the frame before, and no count tells every line of them: an instruction there costs [`FirstUses::data`] more on
/// average. A loop that goes over the same data again meets nothing new and pays its instructions' own prices (client 0.751: a function
/// called 1 to 64 times on one object in a frame, 0.09 us a call after the first, its hot price; on another object each time 1.0 us).
pub fn new_data(c: &VmCounters) -> u64 {
    let since = |now: u64, slot: usize| now.wrapping_sub(c.hostops[slot]);
    c.hostops[DATA_SLOT].wrapping_add(since(ran(c), DATA_RAN_SLOT).min(since(data_room(c), DATA_ROOM_SLOT)))
}

/// Every instruction scripts ran, interpreted or native
fn ran(c: &VmCounters) -> u64 {
    c.ops.iter().sum::<u64>() + c.nativeops.iter().sum::<u64>()
}

fn data_room(c: &VmCounters) -> u64 {
    c.coldcode.wrapping_add(c.coldtables.wrapping_mul(DATA_TABLE))
}

/// The instructions whose data one table new to the frame makes new ([`new_data`]): its own fields and what they lead to
pub const DATA_TABLE: u64 = 32;

/// What [`new_data`] adds to [`luau`], in seconds at desktop prices
fn new_data_seconds(c: &VmCounters) -> f64 {
    let price = FirstUses::of(c).data;
    if price == 0.0 { 0.0 } else { 1e-9 * price * new_data(c) as f64 }
}

/// A frame, or a playing client's second part of one ([`cold_step`]), begins: what it reads is new to it ([`new_data`]).
///
/// # Safety
/// `counters` are a live VM's ([`lua_workcounters`]), and nothing reads them meanwhile.
#[doc(hidden)]
pub unsafe fn settle_new_data(counters: *const VmCounters) {
    let counters = unsafe { &mut *counters.cast_mut() };
    let marks = [new_data(counters), ran(counters), data_room(counters)];
    for (slot, mark) in [DATA_SLOT, DATA_RAN_SLOT, DATA_ROOM_SLOT].into_iter().zip(marks) {
        counters.hostops[slot] = mark;
    }
}

/// The collector's charge so far on the work clock (seconds at desktop prices): the objects the scripts' work allocated at
/// [`LUAU_COLLECTOR_OBJECT`] (a profile's `collector_ms`; it is inside [`luau`]'s total)
pub fn collector_seconds(c: &VmCounters) -> f64 {
    1e-9 * c.hostops[GCOBJECTS_SLOT] as f64 * LUAU_COLLECTOR_OBJECT
}

/// The VM's cold and first-use charges so far on the work clock (seconds at desktop prices): tables, closures and functions first
/// touched in a frame, their further lines, the code functions ran first in it, the first calls of C and engine functions, and what a
/// game's new data adds ([`luau`]'s cold terms)
pub fn cold_seconds(c: &VmCounters) -> f64 {
    let first = FirstUses::of(c);
    1e-9 * (c.coldtables as f64 * first.table
        + c.coldclosures as f64 * first.closure
        + c.coldprotos as f64 * first.proto
        + c.coldcode as f64 * first.code
        + c.hostops[COLD_CFUNCS_SLOT] as f64 * first.cfunc
        + c.hostops[COLD_HOSTFUNCS_SLOT] as f64 * first.hostfunc
        + c.hostops[RARE_CFUNCS_SLOT] as f64 * first.rare_cfunc
        + c.hostops[RARE_HOSTFUNCS_SLOT] as f64 * first.rare_hostfunc
        + c.hostops[RARE_PROTOS_SLOT] as f64 * first.rare_proto
        + c.hostops[COLD_LINES_SLOT] as f64 * first.line
        + c.hostops[COLD_FEW_SLOT] as f64 * first.few
        + c.hostops[COLD_MOVED_SLOT] as f64 * first.moved)
        + new_data_seconds(c)
}

/// The kinds of each 8-byte slot of [`VmCounters`] for a profile's bookings ([`kind`] bits; profiler/vm.rs `split`): the cold and
/// first-use counts and the collector's objects. Every other VM count (including `hostcalls`, `vectormagnitudes`, and `vectorunits`)
/// is priced from the parity bench's client sessions.
pub fn slot_kinds() -> Vec<i8> {
    use std::mem::offset_of;
    let slots = std::mem::size_of::<VmCounters>() / 8;
    let mut kinds = vec![0i8; slots];
    let slot = |offset: usize| offset / 8;
    let hostops = slot(offset_of!(VmCounters, hostops));
    for offset in [offset_of!(VmCounters, coldtables), offset_of!(VmCounters, coldclosures), offset_of!(VmCounters, coldprotos), offset_of!(VmCounters, coldcode)] {
        kinds[slot(offset)] = kind::COLD as i8;
    }
    let cold = [COLD_CFUNCS_SLOT, COLD_HOSTFUNCS_SLOT, RARE_CFUNCS_SLOT, RARE_HOSTFUNCS_SLOT, RARE_PROTOS_SLOT, COLD_LINES_SLOT, COLD_FEW_SLOT, COLD_MOVED_SLOT];
    for special in cold {
        kinds[hostops + special] = kind::COLD as i8;
    }
    kinds[hostops + GCOBJECTS_SLOT] = kind::COLLECTOR as i8;
    kinds
}

/// The slots of [`VmCounters`]'s hostops no opcode reaches, where the VM counts a script's first call in a frame of a C function
/// and of a function of the engine's own Luau (patches/luau/13-cold-touches.patch LUA_WORK_COLDCFUNCS, LUA_WORK_COLDHOSTFUNCS): the counters keep
/// their size, since the VM state's size counts in what collectgarbage("count") reads.
pub const COLD_CFUNCS_SLOT: usize = 255;
pub const COLD_HOSTFUNCS_SLOT: usize = 254;
/// ... and the functions of a script whose code ran first in a frame without having run in the frame before (LUA_WORK_RAREPROTOS)
pub const RARE_PROTOS_SLOT: usize = 253;
/// ... and what the library and engine calls a script makes do by the size of their input (patches/luau/15-input-size-work.patch,
/// lua.h LUA_WORK_SCANNED and below): table elements table.find compared; elements table.insert / table.remove at a position moved,
/// table.move copied, table.unpack / table.pack / string.byte pushed and table.clear cleared; bytes of the strings the script's work
/// made or looked up (built, hashed, compared: concatenation, the string library, the engine's strings); bytes a plain search or a
/// utf8 function read; the pattern matcher's steps; bytes a buffer function zeroed, filled, copied or wrote; the bytes of every object
/// and table part the script's work allocated; every object it allocated again, for the collector; objects library calls made for it
pub const SCANNED_SLOT: usize = 252;
pub const MOVED_SLOT: usize = 251;
pub const STRBYTES_SLOT: usize = 250;
pub const STRSCANNED_SLOT: usize = 249;
pub const MATCHSTEPS_SLOT: usize = 248;
pub const BUFBYTES_SLOT: usize = 247;
pub const ALLOCBYTES_SLOT: usize = 246;
pub const GCOBJECTS_SLOT: usize = 245;
pub const LIBOBJECTS_SLOT: usize = 244;
/// ... bytes string.upper / lower converted, bytes a utf8 function decoded or stepped over, codepoints utf8.char encoded, characters
/// string.char made, values string.byte pushed, buffers made, and the pattern matcher's steps that tested a character class
pub const CASEBYTES_SLOT: usize = 243;
pub const UTF8BYTES_SLOT: usize = 242;
pub const UTF8CHARS_SLOT: usize = 241;
pub const STRCHARS_SLOT: usize = 240;
pub const BYTEVALUES_SLOT: usize = 239;
pub const BUFFERS_SLOT: usize = 238;
pub const MATCHCLASSES_SLOT: usize = 237;
/// ... of the keys a script's table growth rehashed (`rehashed`), those it put in a hash part; and the allocations of a script's work
/// too large for Luau's own pages (over 1,024 bytes), each a block of the host's allocator
pub const HASHREHASHED_SLOT: usize = 236;
pub const LARGEBLOCKS_SLOT: usize = 235;
/// ... and of the bytes buffer functions handled, a new buffer's past Luau's own pages (over 1 KB), each large buffer (>= 64 KB),
/// and a copy's, a fill's or a written string's in a call over 64 KB (L2/L3 tier) and over 1 MB (DRAM tier)
/// (lua.h LUA_WORK_BUFFRESH, LUA_WORK_BUFBIGCOPY, LUA_WORK_LARGEBUFFER, LUA_WORK_BUFDRAMCOPY)
pub const BUFFRESH_SLOT: usize = 234;
pub const BUFBIGCOPY_SLOT: usize = 233;
pub const LARGEBUFFER_SLOT: usize = 232;
pub const BUFDRAMCOPY_SLOT: usize = 231;
/// ... and the errors thrown while a script's Luau is the innermost Luau frame (patches/luau/29-script-error-work.patch,
/// lua.h LUA_WORK_SCRIPTERRORS): [`SCRIPT_ERROR`] each
pub const SCRIPT_ERRORS_SLOT: usize = 230;
/// ... and the calls of a script's Luau functions the VM makes with no CALL instruction: metamethods, `__iter`, and a loop's own iterator
/// function at each step (patches/luau/47-vm-calls.patch, lua.h LUA_WORK_VMCALLS): [`LUAU_VM_CALL`] each
pub const VM_CALLS_SLOT: usize = 229;
/// ... and of [`COLD_CFUNCS_SLOT`] and [`COLD_HOSTFUNCS_SLOT`], the functions no script called in the frame before either
/// (patches/luau/48-rare-library-calls.patch, lua.h LUA_WORK_RARECFUNCS, LUA_WORK_RAREHOSTFUNCS)
pub const RARE_CFUNCS_SLOT: usize = 228;
pub const RARE_HOSTFUNCS_SLOT: usize = 227;
/// ... and what a frame reaches of a table made before it beyond the table's first touch: the further cache lines of its hash part
/// lookups reach, in a part of 64 slots or more and in one of 8 to 32, and the elements its first table.insert or table.remove at a
/// position moves (patches/luau/49-cold-table-lines.patch and 53-cold-small-parts.patch, lua.h LUA_WORK_COLDLINES, LUA_WORK_COLDFEW,
/// LUA_WORK_COLDMOVED): [`LUAU_COLD_LINE`], [`LUAU_COLD_FEW`] and [`LUAU_COLD_MOVED`] each
pub const COLD_LINES_SLOT: usize = 226;
pub const COLD_MOVED_SLOT: usize = 225;
pub const COLD_FEW_SLOT: usize = 224;
/// Interpreted GETTABLEKS hits on a plain table (patches/luau/55-field-hits.patch and 56-clocked-field-hits.patch).
pub const FIELD_HITS_SLOT: usize = 223;
/// How much of a game the place is, in thousandths ([`FirstUses`]): a setting of the engine's ([`place_weight`]) that lies with the
/// counts it prices, in a slot no opcode reaches and the VM counts nothing in
pub const PLACE_SLOT: usize = 220;
/// ... and so do the instructions whose data was new to their frame, up to the running one ([`new_data`]), and the instructions and the
/// room for them counted when it began
pub const DATA_SLOT: usize = 219;
pub const DATA_RAN_SLOT: usize = 222;
pub const DATA_ROOM_SLOT: usize = 221;
/// The high range of hostops holding scalar counts (lua.h LUA_WORK_FIRSTSLOT is the first of them that the VM counts in)
pub const FIRST_SPECIAL_SLOT: usize = DATA_SLOT;

/// Subsets of formats outside two string interpolations (patches/luau/75-format-tiers.patch).
pub const FORMAT_OTHER_SLOT: usize = 116;
pub const FORMAT_DECIMAL_SLOT: usize = 117;
/// Subsets of BUFFERS_SLOT and HASHREHASHED_SLOT outside their small tiers (patches/luau/74-buffer-hash-tiers.patch).
pub const BUFFER_OVER_256_SLOT: usize = 118;
pub const HASH_REHASHED_OTHER_SLOT: usize = 119;
/// Dynamic integer reads outside the array. Count an unallocated hash separately (patches/luau/58-integer-hits.patch).
pub const INTEGER_EMPTY_SLOT: usize = 121;
pub const INTEGER_MISSES_SLOT: usize = 122;
pub const INTEGER_HITS_SLOT: usize = 123;
/// Three error counts and a switch (patches/luau/57-script-error-beats.patch).
/// In Studio play each side spends extra on the first 32 throws across all coroutines, and on the first throw in each
/// heartbeat. That first throw costs more again if it is one of the first 32. The switch is off (0), open (1) or paid (2).
pub const ERROR_BEATS_SLOT: usize = 124;
pub const EARLY_BEATS_SLOT: usize = 125;
pub const EARLY_ERRORS_SLOT: usize = 126;
pub const ERROR_GATE_SLOT: usize = 127;

/// Unpriced calibration data in spare hostops (patches/luau/76 through 78). No profiler dirty bits.
pub const SHAPES_SLOT: usize = 134;
pub const SHAPES_BANK: usize = 42;
pub const CHILD_WRAPPERS_SLOT: usize = SHAPES_SLOT + 2 * SHAPES_BANK;
pub const SHAPES_COUNT: usize = CHILD_WRAPPERS_SLOT + 1 - SHAPES_SLOT;
const _: () = assert!(CHILD_WRAPPERS_SLOT + 1 == FIRST_SPECIAL_SLOT);

/// The engine instructions hostops counted: its opcodes' slots, without the slots that count other work
pub fn host_instructions(c: &VmCounters) -> u64 {
    c.hostops[..FORMAT_OTHER_SLOT].iter().chain(&c.hostops[HASH_REHASHED_OTHER_SLOT + 1..INTEGER_EMPTY_SLOT]).chain(&c.hostops[ERROR_GATE_SLOT + 1..SHAPES_SLOT]).sum::<u64>()
}

/// Cold per-frame Luau, in nanoseconds: what a client pays the first time in a frame a script touches a table, calls a Luau closure or
/// runs a function made before the frame (VmCounters `coldtables` and below; patches/luau/13-cold-touches.patch `lua_coldframe`), beyond the hot
/// prices above. A client runs its engine work (layout, rendering, physics) between two frames' scripts, so code that runs once a
/// frame over data it made over time finds both out of the CPU's caches, which a hot loop never does. Measured in rendered clients of
/// a game's lobby and match place (Studio 0.744; notes/macro coldprobe, six sessions): records walked once a frame cost
/// over the same walk hot 14 ns a record made together in one loop, 50-70 spread among other allocations, 85-180 made one a frame,
/// 140-210 made over many frames between instances and other allocations (a walk of the same records as a list costs the same:
/// it is where they lie, not the walk), more for wide records (16 keys: 110-125); a closure 41-59 ns (made spread), a module's
/// function about 16 with its closure (made together at load), and a long function of one pattern 0.85 ns an instruction of its code (600
/// statements once a frame: 5.5 ns a statement against 2.5; [`LUAU_COLD_CODE`] is of varied code). A game's per-frame data is made over time: the table price is the
/// spread end, which the game's own per-frame code bears out (notes/macro: a gradient step's 900 records 207-238 ns each over the
/// hot prices, the per-frame code of a scrolled grid, of an effect system and of a server's enemy loop at 0.76-1.07x a client with
/// it). Data made together in one loop reads up to 14x dear: the VM does not see where an object lies.
pub const LUAU_COLD_TABLE: f64 = 200.0;
/// A further cache line of a large table's hash part (64 slots or more) that a frame's lookups reach, by keys other than strings, beyond
/// the one [`LUAU_COLD_TABLE`] pays. Client 0.751, 40 sets of 50 tables kept from earlier frames, each read once a frame, the first pass
/// less a second right after, at the speed of cold data in the session (1.10): one lookup a set 0.25 us, four 0.58, so 0.11 each lookup
/// after the first, nearly all on a line of their own (a second session: 0.12, 0.11 and 0.14 for sets of 50, 200 and 800, 0.07 of 25, 0.04
/// of 12, and the same for keys that are numbers). A record's fields read by constant names cost 0.03-0.04 a further line (64 fields:
/// 0.13 us for one, 0.34 for eight) and an array's elements 0.05: not charged.
pub const LUAU_COLD_LINE: f64 = 110.0;
/// ... and of a smaller one's (8 to 32 slots), which the same client read at 0.07 us (a set of 25) and 0.04 (one of 12): a whole small part
/// is fetched with its first line where the CPU's larger caches still hold it. Where nothing does (the caches emptied before each
/// pass), a small part's further line costs what a large one's does: 0.18 to 0.21 us for sets of 6 to 25, 0.22 and 0.24 for 50 and 200.
pub const LUAU_COLD_FEW: f64 = 55.0;
/// An element the frame's first table.insert or table.remove at a position moves in a list of 8 or more made before the frame, beyond
/// [`LUAU_MOVED`]. The same client in another session (cold data at 1.17): 40 lists of 50, one element put first and the last taken out,
/// 0.395 us a list the first pass over the second, where the first touch alone read 0.204: 0.19 for the 50 moved, 3.8 ns each. Two more
/// probes of a third session, whose further lines of a set read at [`LUAU_COLD_LINE`] (0.10 to 0.12): lists of 8, 25, 50 and 100 at
/// 0.217, 0.250, 0.312 and 0.417, 2.2 to 2.3 ns an element (one of 200 0.437: no more past 100, not modelled), and a scheduler's timing
/// of a system with its list of 50 less without it 0.20, the first touch alone. The median of the three.
pub const LUAU_COLD_MOVED: f64 = 2.3;
/// A script's first call in a frame of a C function (the libraries, the task and coroutine functions) and of an operation of a
/// datatype the engine serves (a constructor, a method, an operator, a property's getter), made before the frame, in nanoseconds: the engine's
/// code for it
/// runs cold, as an Instance member's does ([`FIRST_CALL`]). A function a script calls every frame is found in a cache the frame before
/// left; one no script called in the frame before costs [`LUAU_RARE_CFUNC`] or [`LUAU_RARE_HOSTFUNC`] more, as a script's own function
/// does ([`LUAU_RARE_PROTO`]). Measured on client 0.751, 40 functions, a case of its own each, the frame's first call less a second
/// right after and less a case that calls nothing, in two sessions over the factor their function code ran at (within 0.1 us of each
/// other but for string.format), every frame and one frame in 44: pcall 0.45 and 0.79 us, ipairs 0.38 and 0.46, next 0.31 and 0.49,
/// table.find 0.21 and 0.46, table.remove 0.25 and 0.74, table.clone 0.63 and 1.23, table.concat 0.80 and 1.63, table.create 0.18 and
/// 0.94, string.find 0.44 and 0.81, string.split 0.77 and 1.97, string.format 2.1 and 3.0, math.random 0.39 and 0.62, coroutine.resume
/// 0.75 and 0.99, task.spawn 1.15 and 3.2, coroutine.create 1.9 and 2.3 (the median 0.31 and 0.79); CFrame.new 0.66 and 1.01, Color3.new
/// 0.37 and 0.89, UDim2.fromScale 0.40 and 1.0. One price for all: string.format and the functions that make or start a thread cost up
/// to six times it every frame. (Studio 0.744's pathprobe, which read 2.5 us at the median for C functions called now and then, had
/// more of those among its nine.) A builtin a script's fast call runs (table.insert, math.floor, typeof) is the VM's own code here and pays
/// none (this client's table.insert 0.15 and 0.43, typeof and math.sin nothing: not modelled).
/// A property's getter pays the same (patches/luau/50-cold-getters.patch): two systems of a game that read Position and LookVector (one
/// UpVector too) of two CFrames once a frame, take the vectors' difference, its Magnitude and a Dot, read 1.7 to 2.5 us in client 0.751
/// where these are the frame's first (two sessions, two phases each: one system on the client 2.5, 1.9, 2.0 and 1.7, the other on the
/// server 2.4, 2.5, 2.5 and 2.3) and 0.6 to 0.8 where another system read them shortly before. Only the Dot's first call was charged as
/// cold. What the VM answers itself here (the difference, Magnitude) still pays none: by hand 0.2 to 1.1 of it stays missing.
pub const LUAU_COLD_CFUNC: f64 = 330.0;
pub const LUAU_COLD_HOSTFUNC: f64 = 440.0;
/// What the first call of such a function adds when no script called it in the frame before, in nanoseconds ([`LUAU_COLD_CFUNC`]).
/// The host's own Luau counts as rare every time.
pub const LUAU_RARE_CFUNC: f64 = 450.0;
pub const LUAU_RARE_HOSTFUNC: f64 = 460.0;
/// What a function's first run in a frame adds when its code did not run in the frame before, in nanoseconds: per-frame code finds its
/// code in a cache the frame before left (the prices above, as the coldprobe measured: a module's function about 16 ns with its
/// closure), and code a cast runs now and then, an effect's setup, finds it nowhere. The pathprobe's call of a function of 30
/// instructions whose code last ran about 20 frames before, from a case function that last ran then too: 1.75 us its first call in a
/// frame, 0.35 the next closure of it: 0.7 us each of the two functions.
pub const LUAU_RARE_PROTO: f64 = 700.0;
pub const LUAU_COLD_CLOSURE: f64 = 30.0;
/// The function a closure runs, beside its closure and its code: a game's per-frame functions lie each in a module of its own, loaded
/// between other allocations. Client 0.751, two sessions, 192 ModuleScripts required one a frame, each function called twice in every
/// frame, the frame's first call less the second, the median of 490 frames, at the speed of cold data in the session (1.40 and 1.10 times
/// slower than coldprobe's rows on record): a function of three instructions 0.31 and 0.34 us in all, one of 60 more 0.36 and 0.35, four
/// functions of one module that call each other 0.97 and 1.02 with the module's table. Functions made together in one script cost a
/// client 0.04-0.06 with their closures: those read dear, as records made together do ([`LUAU_COLD_TABLE`]).
pub const LUAU_COLD_PROTO: f64 = 240.0;
/// An instruction of a function's code the first time a frame runs it. Client 0.751: functions whose statements follow no common pattern
/// (a mix of reads, writes, arithmetic and calls drawn anew for each), once a frame, the first run less the average of the runs after it,
/// at the speed of the session's cold code: 3.7 ns an instruction from 5 to 40 statements, 2.2 from 40 to 80, 1.7 to 160; from 5 to 80,
/// what a game's per-frame functions run, 2.95. The 0.85 before was read off 600 statements of one pattern, whose code a client
/// fetches ahead and whose branches it guesses from the first ones: code of that kind reads dear, by up to 3.5 times.
pub const LUAU_COLD_CODE: f64 = 3.0;

/// What a frame's first uses of the engine cost in a place, by the prices of a small one. An engine path's and a class's ([`PATH_FIRST`],
/// [`first_cloned`]) and a cold instance's write (`cold_write_extra`) were measured in a game and hold in both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineUses {
    /// How many times its price an instance's first touch costs, made together with the one before ([`COLD_TOUCH`], [`COLD_TOUCH_GUI`]) ...
    pub together: f64,
    /// ... or alone ([`COLD_TOUCH_ALONE`]), and what more an operation reads of one alone ([`Touched::alone_more`])
    pub alone: f64,
    pub more: f64,
    /// ... and what it reads of a [`Side`] no operation of the frame has read, of an instance the frame has touched: 0 where only an
    /// instance touched alone pays for it
    pub apart: f64,
    /// ... a member's second use ([`AGAIN`]), and a profiler label's first ([`LABEL_FIRST`])
    pub again: f64,
    pub label: f64,
    /// A member's first use: how many times its price ([`FIRST_READ`] and after), and the share of what it takes with emptied caches
    /// ([`emptied_read`] and after), by [`MemberUse`]
    pub first: f64,
    pub emptied: [f64; 3],
}

impl EngineUses {
    /// A member's first use, at `price` in a small place and `emptied` with emptied caches (both with [`AGAIN`]'s part): never less than
    /// in the small one
    #[inline]
    fn first(&self, price: f64, kind: MemberUse, emptied: f64) -> f64 {
        (price * self.first + emptied * self.emptied[kind as usize]).max(price)
    }
}

/// What a frame's first uses cost in a place: the VM's in nanoseconds ([`LUAU_COLD_TABLE`] and the rest above), what an instruction costs
/// more whose data is new to the frame ([`new_data`]), and the engine's ([`EngineUses`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirstUses {
    pub table: f64,
    pub line: f64,
    pub few: f64,
    pub moved: f64,
    pub closure: f64,
    pub proto: f64,
    pub code: f64,
    pub cfunc: f64,
    pub hostfunc: f64,
    pub rare_cfunc: f64,
    pub rare_hostfunc: f64,
    pub rare_proto: f64,
    pub data: f64,
    pub engine: EngineUses,
}

/// In a place with little in it, where the prices above were measured: between two frames' scripts the engine works on so little
/// that what the scripts use is still in the CPU's larger caches.
pub const SMALL_PLACE: FirstUses = FirstUses {
    table: LUAU_COLD_TABLE,
    line: LUAU_COLD_LINE,
    few: LUAU_COLD_FEW,
    moved: LUAU_COLD_MOVED,
    closure: LUAU_COLD_CLOSURE,
    proto: LUAU_COLD_PROTO,
    code: LUAU_COLD_CODE,
    cfunc: LUAU_COLD_CFUNC,
    hostfunc: LUAU_COLD_HOSTFUNC,
    rare_cfunc: LUAU_RARE_CFUNC,
    rare_hostfunc: LUAU_RARE_HOSTFUNC,
    rare_proto: LUAU_RARE_PROTO,
    data: 0.0,
    engine: EngineUses { together: 1.0, alone: 1.0, more: 1.0, apart: 0.0, again: 1.0, label: 1.0, first: 1.0, emptied: [0.0; 3] },
};

/// In a game: its world, interface and effects go through the caches between two frames' scripts, and what a script uses comes from
/// main memory. Fitted to a game's own frame (client 0.751, os.clock round each of its 121 per-frame systems on both sides: its lobby, a
/// battle's entry, the battle, and a cutscene's loading, play and end), what a system took against what r-engine counted in it. A take
/// of a busy PC is brought to a quiet one's speed by its own lobby. With a small place's prices r-engine read half of every phase
/// (0.49 to 0.53 of the client's, 0.52 to 0.55 of the server's); with these 0.96 to 1.04, and a system of 2 us or more 9 % off at the
/// median on the client and 7 % on the server. What made the difference is data new to the frame, not repeated code: a function called 1 to 64
/// times on one object costs its hot price at once, each further object about 1 us a pass, so `data` stops at 32 instructions a new table.
/// A member's first use is a share of what it takes with the caches emptied before it.
pub const GAME: FirstUses = FirstUses {
    table: 218.0,
    line: 340.0,
    few: 180.0,
    moved: 4.0,
    closure: 234.0,
    proto: 235.0,
    code: 14.6,
    cfunc: 1270.0,
    hostfunc: 1075.0,
    rare_cfunc: LUAU_RARE_CFUNC,
    rare_hostfunc: LUAU_RARE_HOSTFUNC,
    rare_proto: LUAU_RARE_PROTO,
    data: 1.6,
    engine: EngineUses { together: 1.3, alone: 1.33, more: 4.05, apart: 3.25, again: 2.84, label: 1.57, first: 0.0, emptied: [0.109, 0.115, 0.198] },
};

/// How much dearer they are in a game's client than on its server: it draws while its scripts run. With one set of prices for both
/// sides the client's phases read 6 to 7 % lower beside the measured ones than the server's.
pub const GAME_CLIENT: f64 = 1.065;

/// The instances up to which a place is a small one ([`SMALL_PLACE`]), and from which it is a game ([`GAME`]); between them its first
/// uses cost a mix of the two. The client of the empty place the first were measured in holds 1,000, that of the game the second were
/// measured in 5,200.
pub const PLACE_INSTANCES: [f64; 2] = [1_500.0, 5_000.0];

/// How much of a game a side of a place is that holds `instances` when its first frame begins, in thousandths ([`PLACE_SLOT`])
pub fn place_weight(instances: usize) -> u64 {
    let [small, game] = PLACE_INSTANCES;
    (((instances as f64 - small) / (game - small)).clamp(0.0, 1.0) * 1_000.0).round() as u64
}

/// The value of [`PLACE_SLOT`] for a side of a place that holds `instances`: its weight ([`place_weight`]), and whether it is a game's
/// client ([`GAME_CLIENT`])
pub fn place_of(instances: usize, client: bool) -> u64 {
    match place_weight(instances) {
        0 => 0,
        weight => weight | u64::from(client) << 16,
    }
}

impl FirstUses {
    /// The prices of a place ([`place_of`])
    pub fn at(place: u64) -> FirstUses {
        let (weight, client) = (place & 0xffff, place >> 16 & 1 != 0);
        if weight == 0 {
            return SMALL_PLACE;
        }
        if weight >= 1_000 && !client {
            return GAME;
        }
        let share = weight.min(1_000) as f64 / 1_000.0;
        let dearer = if client { GAME_CLIENT } else { 1.0 };
        let mix = |small: f64, game: f64| small + (game * dearer - small) * share;
        let (small, game) = (SMALL_PLACE, GAME);
        FirstUses {
            table: mix(small.table, game.table),
            line: mix(small.line, game.line),
            few: mix(small.few, game.few),
            moved: mix(small.moved, game.moved),
            closure: mix(small.closure, game.closure),
            proto: mix(small.proto, game.proto),
            code: mix(small.code, game.code),
            cfunc: mix(small.cfunc, game.cfunc),
            hostfunc: mix(small.hostfunc, game.hostfunc),
            rare_cfunc: mix(small.rare_cfunc, game.rare_cfunc),
            rare_hostfunc: mix(small.rare_hostfunc, game.rare_hostfunc),
            rare_proto: mix(small.rare_proto, game.rare_proto),
            data: mix(small.data, game.data),
            engine: EngineUses {
                together: mix(small.engine.together, game.engine.together),
                alone: mix(small.engine.alone, game.engine.alone),
                more: mix(small.engine.more, game.engine.more),
                apart: mix(small.engine.apart, game.engine.apart),
                again: mix(small.engine.again, game.engine.again),
                label: mix(small.engine.label, game.engine.label),
                first: mix(small.engine.first, game.engine.first),
                emptied: std::array::from_fn(|kind| mix(small.engine.emptied[kind], game.engine.emptied[kind])),
            },
        }
    }

    /// The prices the counters' own place has
    #[inline]
    pub fn of(c: &VmCounters) -> FirstUses {
        FirstUses::at(c.hostops[PLACE_SLOT])
    }
}

/// Tells the counters of a VM what place they count in ([`PLACE_SLOT`]).
///
/// # Safety
/// `counters` are a live VM's ([`lua_workcounters`]), and nothing reads them meanwhile.
pub unsafe fn set_place(counters: *const VmCounters, place: u64) {
    unsafe { (*counters.cast_mut()).hostops[PLACE_SLOT] = place };
}

/// A call of a script's Luau function the VM makes itself, in nanoseconds, beyond the function's own instructions: a metamethod, an
/// `__iter`, or a loop's iterator function at a step. No CALL instruction counts it. Measured on client 0.751, each in a hot loop less the
/// loop, beside r-engine's own price of the same loop (the client's language rows ran 1.39 times r-engine's in that session, taken
/// out): an `__index` function 12.8 more than r-engine counted, `__newindex` 12.2, `__len` 10.4, `__add` 13.4, `__eq` 16.8, an
/// iterator function 8.4 a step; the median 12. What a `:` call or a `__call` costs is a CALL's own price.
pub const LUAU_VM_CALL: f64 = 12.0;

/// The kinds of instruction priced apart (tools/cost-parity/fit.py CLASSES), by opcode (Luau's Bytecode.h order): what a code generator
/// turns into a few machine instructions (arithmetic, moves, jumps, comparisons), `%` / `//` / `^`, keyed table reads and writes,
/// dynamic ones, allocations (a table, closure, concatenation, varargs), calls and returns, a generalized loop's step, a builtin's
/// fast call, globals and imports, and a method call's lookup. The opcodes Luau 0.746 added take their kind's class: CALLFB is the
/// call a client's compiler emits (LuauEmitCallFeedback), the userdata ones a host's direct member access, the class ones
/// user-defined classes (a debug flag). NAMECALL is priced apart: 0.746's interpreter dispatches the CALL after it as an instruction
/// of its own, where 0.694 fell through to it and counted the two as one NAMECALL, the count the call class's interpreted price was
/// fitted on; so that price is the CALL's, and the lookup's is the rest of what the fit gave a method call (nothing). Native code
/// always ran the two apart. FASTPCALL, which 0.747's compiler emits for every pcall and xpcall, is a call too, and the VM counts the
/// C call of pcall it stands for: a pcall costs its call and that C call (only the import the fallback carries is skipped), about what
/// a 0.747 client's costs (the parity bench's lang.call.pcall 18.9 ns against the client's 18.3).
const fn op_class(op: usize) -> usize {
    match op {
        // MOD, POW, MODK, POWK, IDIV, IDIVK
        37 | 38 | 43 | 44 | 81 | 82 => 1,
        // GETTABLEKS, SETTABLEKS, GETTABLEN, SETTABLEN, LENGTH, SETLIST, GETUDATAKS, SETUDATAKS, GETPRIVATEFIELD, SETPRIVATEFIELD
        15..=18 | 52 | 55 | 83 | 84 | 93 | 94 => 2,
        // GETTABLE, SETTABLE
        13 | 14 => 3,
        // NEWCLOSURE, CONCAT, NEWTABLE, DUPTABLE, GETVARARGS, DUPCLOSURE, NEWCLASS, CONSTRUCT
        19 | 49 | 53 | 54 | 63 | 64 | 90 | 91 => 4,
        // CALL, RETURN, NATIVECALL, NAMECALLUDATA, CALLFB, FASTPCALL
        21 | 22 | 62 | 85 | 87 | 89 => 5,
        // FORGLOOP, FORGPREP_INEXT, FORGPREP_NEXT, FORGPREP
        58 | 59 | 61 | 76 => 6,
        // FASTCALL3, FASTCALL, FASTCALL1, FASTCALL2, FASTCALL2K
        60 | 68 | 73 | 74 | 75 => 7,
        // GETGLOBAL, SETGLOBAL, GETIMPORT
        7 | 8 | 12 => 8,
        // NAMECALL
        20 => 9,
        _ => 0,
    }
}

/// An opcode's price from its class's ([`op_class`]'s order)
const fn priced(by_class: [f64; 10]) -> [f64; 256] {
    let mut prices = [0.0; 256];
    let mut op = 0;
    while op < 256 {
        prices[op] = by_class[op_class(op)];
        op += 1;
    }
    // CONCAT still joins the operands when the result is interned. In the 0.747 client references,
    // lang.string.concat took 34.91 ns against 27.86 with the existing conversion and byte prices.
    prices[49] += 7.05;
    prices
}

/// Nanoseconds an interpreted instruction costs, by opcode: a fit on the parity bench's interpreted language rows (31 workloads and
/// the same loops in a module getfenv deoptimized; non-negative least squares on relative error, fit.py luau --free slowimport; a
/// rendered client of a game's match place, three sessions of the whole corpus) of a price for each kind of instruction, the other
/// counts at their prices: the 21 fit rows within 7.8 % at the median (the worst a trigonometry loop, 0.62x: math.sin's own work is a
/// fast call's price here), the 14 held-out rows 22.9 % (the worst a loop that calls a local function, 0.29x). Arithmetic, moves,
/// jumps and comparisons 0.48 ns; `%` / `//` / `^` 5.5; a keyed table read or write 2.5, a dynamic one 2.2; a call or return 4.9 (a
/// method call's NAMECALL nothing more: its CALL is the call); a generalized loop's step 2.5; a builtin's fast call 3.8; a global or a resolved import 1.4; an allocation nothing
/// beyond its object ([`LUAU_OBJECT`]) except the join in CONCAT. The prices fitted before, on a Studio playtest client (tools/luau-cost: 1.6 an instruction, 8.5
/// a call more, 2.3 a fast call more), read the bench's interpreted rows 0.45-2.1x (a math loop 2.0x, a recursive call 1.9x).
pub const INTERPRETED_OPS: [f64; 256] = priced([0.48, 5.46, 2.45, 2.20, 0.0, 4.89, 2.54, 3.75, 1.36, 0.0]);

/// A named field found on a plain table beyond a numeric index. The extra time per read in matched
/// loops of 8K and 32K reads in three 0.751 clients was 0.60-0.63 ns. A vector or Instance also uses GETTABLEKS.
pub const LUAU_FIELD_HIT: f64 = 0.61;

/// Extra nanoseconds over an array read. Matched integer table reads in Studio 0.751.
pub const LUAU_INTEGER_HIT: f64 = 9.14;
/// A miss with allocated storage, including cleared slots. The small difference from a hit varies by run.
pub const LUAU_INTEGER_MISS: f64 = 8.27;
/// An integer outside the array costs extra even without a hash allocation (same key vs array nil).
pub const LUAU_INTEGER_EMPTY: f64 = 2.58;

/// Nanoseconds an instruction of a native module costs, by opcode: the same fit on the bench's native rows (fit.py luau --native; the
/// 20 fit rows within 30.5 % at the median, the worst a dynamic key's loop 0.27x; the 9 held-out rows 39 %, the worst a closure's
/// loop 1.7x). A code generator turns arithmetic, moves, jumps and keyed table reads into a few machine instructions (0.42 ns), a dynamic
/// key's lookup and `%` / `//` / `^` stay calls into the VM (0.65-0.75), an allocation (a table, closure, concatenation) 1.7 more than
/// its object, a call or return 3.3 and a generalized loop's step 1.9; imports are resolved at load (0.27) and a builtin's fast call is
/// inlined (0.19).
pub const NATIVE_OPS: [f64; 256] = priced([0.43, 0.65, 0.42, 0.75, 1.74, 3.25, 1.93, 0.90, 0.27, 3.25]);

/// A GETIMPORT that looks its global up (vm counter `slowimports`): a safe environment's imports are resolved when the script loads,
/// as Roblox resolves them, and read as a constant ([`INTERPRETED_OPS`]' global class); one getfenv or setfenv made unsafe looks every
/// import up again, and so does an import that was nil at load (the parity bench: two imports a loop step 4.6 ns in a module, 21.4 in
/// one that called getfenv first; the fit above gives a looked-up import 7.9 more than a resolved one).
pub const LUAU_SLOW_IMPORT: f64 = 7.9;

/// The library's own work, in nanoseconds, beyond its C call and the objects it makes: a fit on the parity bench's 25 fit rows that do
/// such work (the same sessions; fit.py library: within 4.1 % at the median; the 10 held-out rows 17.3 %, the worst table.clone of a
/// hash 0.59x). A number made a string (tostring(n), `..` on a number) 18; a string no live string equals (Luau interns strings) 171
/// (`tostring` of a new number 219 ns in all, `"n" .. i` 412: a client that has run a game's worth of work pays that, and one that has
/// run only these rows a third of it, 83 and 140); table.sort's comparison 1.1 (100 numbers 1.25 us) and its call of a comparison
/// function 9.7 (50 elements 4.7 us); table.create's element 4.3 (100: 0.43 us), table.clone's slot 4.3 (an array of 10: 56 ns),
/// table.concat's item 7.1 (20: 154 ns); string.split's part 25.4 (five: 140 ns) and string.format's call 102 (an interpolated string is
/// one: 280 ns with two values, a float's %.2f 335; the specifiers' kinds differ too much for a price by count, and the fit gives them none).
/// table.create's element and table.concat's item are fitted again with the size prices below, at several sizes (1.95 and 5.0).
/// string.split's part is fitted again on a 0.747 client, whose string.split is Luau 747's faster one: 11.7,
/// every other price as here, on the bench's split rows at 5, 100 and 10,000 parts (three rendered sessions of the whole corpus in the
/// match place, reference/client-747-full-*; 75 ns, 1.85 us and 142 us a call), where 25.4 read them 1.5-2.2x a client's; the held-out
/// rows at 10 and 1,000 parts read 1.04x and 1.13x (1.92x and 2.29x before).
pub const LUAU_NUMBER_STRING: f64 = 18.0;
pub const LUAU_NEW_STRING: f64 = 150.0;
pub const LUAU_SORT_COMPARE: f64 = 0.90;
pub const LUAU_SORT_CALL: f64 = 9.7;
pub const LUAU_CREATE_ITEM: f64 = 2.30;
pub const LUAU_CLONE_ITEM: f64 = 2.4;
pub const LUAU_CONCAT_ITEM: f64 = 5.0;
pub const LUAU_SPLIT_PART: f64 = 11.7;
pub const LUAU_FORMAT: f64 = 102.0;
/// Studio 0.751 paired calls with warmed outputs, less the VM's other work. Plain %d (5 and 7 digits,
/// two quiet sessions) and two %* string arguments (three-session median). New strings still pay separately.
pub const LUAU_FORMAT_DECIMAL: f64 = 47.313477;
pub const LUAU_FORMAT_TWO_STRINGS: f64 = 32.812256;

/// What library and engine calls do by the size of their input, in nanoseconds (the VM's counts: [`SCANNED_SLOT`] and below), fitted
/// on the parity bench's `libsize`, `json` and `gc` rows, each workload at three to five sizes (tools/cost-parity/fit.py sizes; numbers
/// in its comments). A flat price per call read table.find of 100,000 elements and of 10 alike (6 us), `s ..= piece` building 16,000
/// pieces at 1.0x n where a client's time grows as n^2, and gsub, upper and rep on 1 MB at 6 us where a client takes 0.3-7 ms.
/// A table element table.find compared, and one table.insert / table.remove at a position moved, table.move copied, table.unpack /
/// pack / string.byte pushed or table.clear cleared
pub const LUAU_SCANNED: f64 = 0.357;
pub const LUAU_MOVED: f64 = 0.21;
/// A byte of a string a script's work made or looked up (built, hashed and compared; copied when new), a byte a plain search or a utf8
/// function read without making a string, a step of the pattern matcher (an item tried at a position), a byte a buffer function
/// zeroed, filled, copied or wrote
pub const LUAU_STRING_BYTE: f64 = 0.169;
pub const LUAU_STRING_SCANNED: f64 = 0.024;
pub const LUAU_MATCH_STEP: f64 = 0.70;
pub const LUAU_BUFFER_BYTE: f64 = 0.004;
/// A byte of an object or table part a script's work allocated (its instructions' and its library and engine calls'), beyond the
/// object's price ([`LUAU_OBJECT`], [`LUAU_LIBRARY_OBJECT`]): what touching fresh memory costs
pub const LUAU_ALLOCATED_BYTE: f64 = 0.061;
/// The collector's work for an object a script's work allocated, its instructions' or its library and engine calls' (lua.h
/// LUA_WORK_GCOBJECTS), booked to the code that allocated it: sweeping it once it is garbage, and marking it while it lives. On the
/// parity bench's churn rows on a heap of about 50 MB (`gc.churn.*.big_heap`) r-engine's VM, which runs the client's collector, spends 17.5 %
/// of a loop of four-slot tables in collector steps, and that share of a client's 49.4 ns is 8.6 ns a table. It is a price an object, not
/// a byte: a collector frees a large block at once (a client builds a 1 MB string.format, 3.7 MB of buffers, in 271 us in all, where
/// 0.12 ns a byte read 440 us for the collector alone), and the big-heap rows of 1 KB strings and 128-slot tables read what their small
/// heap twins read (815 and 832 ns, 551 and 668), so marking a game-sized heap adds little a byte allocated. The collector's own pace is
/// not this clock's (it stays [`collector_work`]'s).
pub const LUAU_COLLECTOR_OBJECT: f64 = 8.6;
/// An object a library or engine call made for a script (a string, a table JSONDecode built, a buffer), beyond its bytes and its
/// collector's share
pub const LUAU_LIBRARY_OBJECT: f64 = 5.99;
/// A byte string.upper or string.lower converted (a C library call a character), a byte a utf8 function decoded, a codepoint
/// utf8.char encoded, a character string.char made of an argument, a value string.byte pushed, a buffer made (beyond its bytes), a
/// byte a library function wrote into a string it builds piece by piece or copied as that buffer grew, and a pattern step that tested
/// a character class
pub const LUAU_CASE_BYTE: f64 = 1.485;
pub const LUAU_UTF8_BYTE: f64 = 0.979;
pub const LUAU_UTF8_CHAR: f64 = 6.71;
pub const LUAU_STRING_CHAR: f64 = 2.16;
pub const LUAU_BYTE_VALUE: f64 = 1.46;
/// Studio 0.751, mean residual for create and fromstring at 16, 32 and 256 bytes after the other work prices.
pub const LUAU_SMALL_BUFFER: f64 = 24.13;
pub const LUAU_BUFFER: f64 = 1774.0;
pub const LUAU_MATCH_CLASS: f64 = 6.33;
/// A key a table's growth reinserted into its hash part, beyond [`LUAU_REHASHED`] (an array slot is copied; a key is hashed again)
pub const LUAU_HASH_REHASHED: f64 = 15.43;
/// Noninteger eight-node rebuilds under nil writes (Studio 0.751): (482.62 - 393.80) ns / 88 keys.
pub const LUAU_HASH_SAME8_REHASHED: f64 = 1.01;
/// An allocation too large for Luau's own pages (over 1,024 bytes: a string or buffer of 1 KB, a table part of 64 slots or more),
/// beyond its bytes: a block of the host's allocator, made and freed apart (fitted with the rest)
pub const LUAU_LARGE_BLOCK: f64 = 79.8;
/// Cache-tiered pricing for large buffer operations (patches/luau/25-buffer-cache-tiers.patch), fitted on the parity bench's
/// non-held-out buffer rows (64 KB to 4 MB against the fastest kept client sessions):
/// - A new buffer past Luau's small pages (> 1 KB) pays `LUAU_BUFFER_FRESH_BYTE` on top of `LUAU_ALLOCATED_BYTE` + `LUAU_BUFFER_BYTE`
///   (~0.091 ns/byte total for fresh memory zeroing), plus `LUAU_LARGE_BUFFER` once when >= 64 KB (allocator/OS large-segment setup).
/// - A buffer.copy, buffer.fill or buffer.writestring call pays `LUAU_BUFFER_BYTE` (0.004 ns/byte) within L1/L2 (<= 64 KB), plus
///   `LUAU_BUFFER_BIG_COPY_BYTE` (0.002 ns/byte -> 0.006 total) in L2/L3 (64 KB..1 MB), plus `LUAU_BUFFER_DRAM_COPY_BYTE`
///   (0.030 ns/byte -> 0.036 total) above 1 MB (DRAM bandwidth).
pub const LUAU_BUFFER_FRESH_BYTE: f64 = 0.026;
pub const LUAU_BUFFER_BIG_COPY_BYTE: f64 = 0.002;
pub const LUAU_LARGE_BUFFER: f64 = 18_000.0;
pub const LUAU_BUFFER_DRAM_COPY_BYTE: f64 = 0.030;

/// An object a script's instruction makes, beyond its bytes and its collector's share ([`LUAU_ALLOCATED_BYTE`],
/// [`LUAU_COLLECTOR_OBJECT`]: 14.6 ns an object in all), and a byte of table storage beyond its allocated byte (array and hash parts):
/// fitted with the size prices (above), where the Studio playtest's fit had 22 and 0.4
pub const LUAU_OBJECT: f64 = 5.99;
pub const LUAU_STORED: f64 = 0.079;
/// A key moved when a table grows, beyond [`LUAU_HASH_REHASHED`] for one put in a hash part: nothing (an array slot's copy is in its
/// bytes; the Studio playtest's fit had 12, and the bench's held-out list growth read 2.8x a client); a C function call (the Instance
/// API's own costs come on top: READ, CALL, ...): fitted with the size prices, the library's calls with them
pub const LUAU_REHASHED: f64 = 0.0;
pub const LUAU_CCALL: f64 = 5.77;
/// A datatype's operation the engine's Luau serves, client-calibrated on the parity bench's non-held-out datatype rows.
pub const LUAU_HOSTCALL: f64 = 12.0;
/// `.Magnitude` and `.Unit` on a Vector3, which the VM answers itself (patches/luau/05-vector-members.patch, luaV_vectormember),
/// client-calibrated on the parity bench's non-held-out vector rows.
pub const VECTOR_MAGNITUDE: f64 = 9.0;
pub const VECTOR_UNIT: f64 = 10.0;
/// A method call on a Vector3 (`a:Dot(b)`) beyond what its instructions and C call count: nothing. Its NAMECALL and CALL at
/// [`INTERPRETED_OPS`]' call price and the C call read `Dot` at about 11 ns, as Studio's client (`Dot`, `Cross` and `Max` 9.4-12.2 ns
/// whole) and the parity bench (Dot 11.7, Cross 12.0: held-out rows) do; the older call price (8.5 ns more a call) needed -9 here.
pub const VECTOR_METHOD: f64 = 0.0;
