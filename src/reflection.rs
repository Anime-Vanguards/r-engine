//! Class database: the live engine's ReflectionService dump (`data/reflection.json`) merged over
//! rbx-dom's database for classes the plugin security context cannot see (e.g. Player).
//!
//! Member names are interned once per process into [`NameId`]s; the names every engine subsystem
//! reads natively (layout, export, behaviours) are pre-interned at fixed ids ([`K`]) so hot paths
//! compare integers, never strings.
//!
//! # Metadata for tools
//!
//! Everything the database knows about classes, members and enums can be read, for an editor, a documentation generator
//! or a linter: each class's and property's display data (the Properties panel's category, deprecation), the permits a
//! game script has (what it may do with a member, and with which security capabilities), each method's, event's and
//! callback's parameters, types and defaults, where each member comes from ([`MemberOrigin`]), rbx-dom's tags and
//! serialization ([`ClassTags`], [`DomProperty`]), and enums with their items and legacy names. Members are listed in a
//! stable order (the root class's first, each class's in the dump's order: [`Reflection::members`]).
//!
#![cfg_attr(not(doctest), doc = include_str!("../docs/examples/reflection.md"))]

use std::sync::{Arc, OnceLock};

use rbx_dom_weak::types::Variant;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;

#[doc(hidden)]
pub mod members;

pub use members::{
    CallbackInfo, ClassTags, DisplayData, DomProperty, EventInfo, MemberKind, MemberOrigin, MethodInfo, ParameterInfo, Permits, PropertyTags,
    ReflectedMember, Scriptability, Serialization, TypeInfo, display_text,
};

pub type ClassId = u32;

/// The classes the engine names in its own code, by a number instead of a string: [`Reflection::k`] answers a class's
/// id from a table filled once when the reflection loads, where `class_id("ModuleScript")` hashes the name at every
/// call (a mount asks for a Folder's or a ModuleScript's class at every file, a require at every module).
macro_rules! well_known_classes {
    ($($name:ident),* $(,)?) => {
        /// A class the engine names in its own code ([`Reflection::k`], [`Reflection::is_k`]).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub enum KClass {
            $($name),*
        }

        impl KClass {
            /// Every well-known class, in its number's order
            pub const ALL: &'static [KClass] = &[$(KClass::$name),*];

            /// The class's name, as the reflection and scripts name it
            pub const fn name(self) -> &'static str {
                match self {
                    $(KClass::$name => stringify!($name)),*
                }
            }
        }
    };
}

well_known_classes!(
    Instance, DataModel, Workspace, WorldRoot, WorldModel, Model, Folder, BasePart, Part, MeshPart, WedgePart, TrussPart, Terrain,
    Camera, Attachment, Bone, JointInstance, Motor6D, Weld, Constraint, Light, DataModelMesh, Humanoid, Player, Players, PlayerGui,
    PlayerScripts, Backpack, StarterGui, ReplicatedStorage, LuaSourceContainer, BaseScript, ModuleScript, Script, LocalScript, Actor,
    ValueBase, ObjectValue, GuiBase2d, GuiObject, LayerCollector, ScreenGui, Frame, UIComponent, Sound, ParticleEmitter, Tween,
    ScriptContext, BillboardGui, TextLabel,
);
pub use r_engine_support::ids::{EnumItemId, NameId};
pub type EnumId = u32;

/// Declares the pre-interned member names: `K::Size as NameId` is the id of "Size".
macro_rules! known_names {
    ($($name:ident),* $(,)?) => {
        #[repr(u32)]
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum K { $($name),* }
        /// Names of [`K`], in id order.
        pub const KNOWN_NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}


known_names!(
    // Instance
    Name, Parent, ClassName, Archivable, Changed, ChildAdded, ChildRemoved, DescendantAdded,
    DescendantRemoving, AncestryChanged, Destroying, AttributeChanged, Source, Value,
    // Instance methods (behaviours)
    GetChildren, GetDescendants, FindFirstChild, FindFirstChildOfClass, FindFirstChildWhichIsA,
    FindFirstDescendant, FindFirstAncestor, FindFirstAncestorOfClass, FindFirstAncestorWhichIsA,
    IsA, IsDescendantOf, IsAncestorOf, GetFullName, Clone, Destroy, Remove, ClearAllChildren,
    WaitForChild, GetPropertyChangedSignal, GetAttribute, GetAttributes, SetAttribute,
    GetAttributeChangedSignal, AddTag, RemoveTag, HasTag, GetTags, GetActor, IsPropertyModified,
    ResetPropertyToDefault, GetDebugId, GetStyled, children, clone, destroy, remove,
    findFirstChild, getChildren, isA, isDescendantOf,
    // DataModel / services
    GetService, service, FindService, IsLoaded, Workspace, BindToClose, GetJobsInfo, PlaceId,
    GameId, JobId, CreatorId, CreatorType, PlaceVersion, PrivateServerId, PrivateServerOwnerId,
    CurrentCamera, ViewportSize, DistributedGameTime, GetServerTimeNow, GetRealPhysicsFPS,
    LocalPlayer, localPlayer, GetPlayers, GetPlayerByUserId, DisplayName, UserId,
    IsStudio, IsClient, IsServer, IsRunning, IsRunMode, IsEdit, BindToRenderStep,
    UnbindFromRenderStep, Heartbeat, RenderStepped, PreRender, PreAnimation, Stepped,
    PreSimulation, PostSimulation, Fire, Event, Invoke, OnInvoke,
    // GuiBase2d / GuiObject / LayerCollector (layout + export)
    AbsolutePosition, AbsoluteSize, AbsoluteRotation, AnchorPoint, Position, Size, Rotation,
    Visible, ZIndex, LayoutOrder, BackgroundColor3, BackgroundTransparency, BorderColor3,
    BorderSizePixel, BorderMode, ClipsDescendants, AutomaticSize, SizeConstraint, Enabled,
    DisplayOrder, ZIndexBehavior, IgnoreGuiInset, ResetOnSpawn, Transparency,
    // Text / image
    Text, RichText, TextScaled, TextWrapped, TextSize, TextColor3, TextTransparency,
    TextXAlignment, TextYAlignment, FontFace, Font, TextBounds, Image, ImageContent,
    ImageColor3, ImageTransparency, ImageRectOffset, ImageRectSize, ScaleType, SliceCenter,
    SliceScale, TileSize, ResampleMode,
    // Decorations
    CornerRadius, TopLeftRadius, TopRightRadius, BottomRightRadius, BottomLeftRadius, Thickness,
    Color, LineJoinMode, ApplyStrokeMode, BorderStrokePosition, StrokeSizingMode, BorderOffset,
    Offset, BlurRadius, Spread, Inset, ShowBehindParent, Mode, GroupColor3, GroupTransparency,
    // ScrollingFrame
    CanvasPosition, CanvasSize, ScrollBarImageColor3, ScrollBarImageTransparency, TopImage,
    MidImage, BottomImage, ScrollingEnabled, VerticalScrollBarPosition, ScrollingDirection,
    ScrollBarThickness,
    // UIScale
    Scale,
    // Humanoid
    Health, MaxHealth, WalkToPoint,
    // A text object's ContentText (gui/rich_text.rs)
    ContentText,
    // A SpecialMesh's shape and the ids that make it a FileMesh (derived::file_mesh)
    MeshType, MeshId, TextureId,
    // BodyColors, in this order (services/body_colors.rs COLORS)
    HeadColor3, TorsoColor3, LeftArmColor3, RightArmColor3, LeftLegColor3, RightLegColor3,
    AutoLocalize,
);

/// A property's script-visible type as `Coerce` distinguishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptType {
    Number,
    String,
    Boolean,
    EnumItem,
    Instance,
    Content,
    /// `any`, `Variant`, empty, `Tuple`, `Dictionary`, `Array`: stored as given
    Any,
    Vector3,
    // Types whose mismatch is an assignment error
    Font,
    UDim2,
    UDim,
    Vector2,
    Color3,
    Rect,
    ColorSequence,
    NumberSequence,
    NumberRange,
    CFrame,
    BrickColor,
    /// Any other type name: mismatches are stored anyway (as the Luau runtime does)
    Other,
}

impl ScriptType {
    fn parse(name: &str) -> Self {
        match name {
            "number" => Self::Number,
            "string" => Self::String,
            "boolean" => Self::Boolean,
            "EnumItem" => Self::EnumItem,
            "Instance" => Self::Instance,
            "Content" => Self::Content,
            "any" | "Variant" | "" | "Tuple" | "Dictionary" | "Array" => Self::Any,
            "Vector3" => Self::Vector3,
            "Font" => Self::Font,
            "UDim2" => Self::UDim2,
            "UDim" => Self::UDim,
            "Vector2" => Self::Vector2,
            "Color3" => Self::Color3,
            "Rect" => Self::Rect,
            "ColorSequence" => Self::ColorSequence,
            "NumberSequence" => Self::NumberSequence,
            "NumberRange" => Self::NumberRange,
            "CFrame" => Self::CFrame,
            "BrickColor" => Self::BrickColor,
            _ => Self::Other,
        }
    }

    /// Types whose mismatched assignments raise ("Unable to assign property X. T expected").
    pub fn strict(self) -> bool {
        matches!(
            self,
            Self::Font
                | Self::UDim2
                | Self::UDim
                | Self::Vector2
                | Self::Color3
                | Self::Vector3
                | Self::Rect
                | Self::ColorSequence
                | Self::NumberSequence
                | Self::NumberRange
                | Self::CFrame
                | Self::BrickColor
        )
    }
}

/// Engine storage kinds `Coerce` treats specially.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineType {
    /// int, int32, Int32: truncated toward zero, out of range (or not finite) the minimum
    Integer,
    /// int64, Int64: rounded half away from zero, out of range (or not finite) zero
    Int64,
    /// float: single precision (TextSize of text objects: whole 1..100)
    Float,
    ContentId,
    Other,
}

/// A property of a class (ReflectedProperty), merged from the dump, rbx-dom and the engine's own list ([`MemberOrigin`]).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PropertyInfo {
    pub name: NameId,
    pub script_type: ScriptType,
    /// The script type as named in the database (error messages, typeof comparisons)
    pub script_type_name: Box<str>,
    pub engine_type: EngineType,
    pub engine_type_name: Box<str>,
    /// The enum named by the dump (may name an enum that does not exist)
    pub enum_name: Option<Box<str>>,
    pub enum_type: Option<EnumId>,
    pub read_only: bool,
    /// Scripts can read it: the dump permits Read (NotScriptable properties such as PVInstance.Origin
    /// and Model.WorldPivotData permit nothing, so `part.Origin` finds a child named Origin)
    pub scriptable: bool,
    pub serialized: bool,
    /// The class that declares it
    pub owner: ClassId,
    /// The class an Instance-typed property names (`InstanceType`: Model.PrimaryPart's is BasePart, Instance.Parent's
    /// Instance)
    pub instance_type: Option<Box<str>>,
    /// The class an Instance written to it must be of ([`Self::instance_type`]'s); None for a property any Instance may be written to
    #[doc(hidden)]
    pub instance_class: Option<ClassId>,
    /// The dump's display data, as [`ClassInfo::display`] ([`DisplayData`]): every property of the dump has a Category, and a
    /// deprecated one a DeprecationMessage ([`Self::category`], [`Self::deprecation_message`]); none for the others
    pub display: DisplayData,
    /// `Read`, `Write` and `ReadParallel`, with their capabilities ([`Permits`]); none for a property the dump does not list
    pub permits: Permits,
    pub origin: MemberOrigin,
    /// The range a number (a Vector2 or Vector3: each axis; a NumberRange: each end) written to it or given it by a style is kept in ([`Limits::of`])
    pub limits: Limits,
    /// The numbers a script's write of is passed over ([`Refuses::of`])
    pub refuses: Refuses,
}

/// The numbers a property takes no write of: it keeps what it held, no Changed fires and nothing is raised.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refuses {
    Nothing,
    NotANumber,
    /// Not-a-number and both infinities
    NotFinite,
    /// Less than 0 (not-a-number is stored)
    Negative,
    /// 0 or less (not-a-number is stored)
    NotPositive,
    /// 0 or less, and not-a-number
    NotAboveZero,
    MoreThan(f32),
}

impl Refuses {
    /// What number property `name` refuses as class `owner` declares it. Measured with [`Limits::of`]'s table, on an instance that held
    /// another value (Studio 0.751, a play test's client and its server alike: every number property of these classes, but for the
    /// TimePosition of a VideoPlayer and a VideoFrame and Camera.HeadScale, which keep not-a-number). A Vector3's and a NumberRange's
    /// are for any axis or end (tools/parity/probes/studio_property_corners.luau).
    fn of(owner: &str, name: &str) -> Self {
        match (owner, name) {
            ("BasePart", "AssemblyAngularVelocity" | "AssemblyLinearVelocity" | "RotVelocity" | "Velocity")
            | ("ControllerPartSensor", "HitNormal")
            | ("Dialog", "TriggerOffset")
            | ("LinearVelocity", "LineDirection") => Refuses::NotFinite,
            ("Decal", "Shiny") | ("MaterialVariant" | "TerrainDetail", "StudsPerTile") => Refuses::NotPositive,
            ("Decal", "Specular") => Refuses::Negative,
            ("FloorWire", "StudsBetweenTextures") | ("Texture", "StudsPerTileU" | "StudsPerTileV") => Refuses::NotAboveZero,
            ("AirController" | "ClimbController" | "GroundController" | "SwimController", name) if name.ends_with("Torque") || name.ends_with("Force") => Refuses::NotANumber,
            ("GroundController", "AccelerationLean" | "Friction") => Refuses::NotANumber,
            ("AirController" | "AnimationPlayer" | "ClimbController" | "ControllerBase" | "ControllerManager" | "GroundController" | "SwimController", _)
            | ("ControllerPartSensor", "SearchDistance")
            | ("WireframeHandleAdornment", "Thickness") => Refuses::NotFinite,
            ("VideoFrame" | "VideoPlayer", "TimePosition") => Refuses::Nothing,
            ("Sound" | "SoundGroup" | "TextGenerator" | "VideoFrame" | "VideoPlayer", _)
            | ("Camera", "DiagonalFieldOfView" | "FieldOfView" | "MaxAxisFieldOfView")
            | ("Humanoid", "HipHeight")
            | ("WrapLayer", "TargetShaping") => Refuses::NotANumber,
            (owner, _) if owner.starts_with("Audio") || owner.ends_with("SoundEffect") => Refuses::NotANumber,
            _ => Refuses::Nothing,
        }
    }

    #[inline]
    pub fn passes_over(self, number: f64) -> bool {
        // (as the float32 it would be stored as: a BaseMoveSpeed of 1e300 is refused like an infinity,
        // tools/parity/probes/studio_property_limits_rest.luau)
        let number = number as f32;
        match self {
            Refuses::Nothing => false,
            Refuses::NotANumber => number.is_nan(),
            Refuses::NotFinite => !number.is_finite(),
            Refuses::Negative => number < 0.0,
            Refuses::NotPositive => number <= 0.0,
            Refuses::NotAboveZero => number.is_nan() || number <= 0.0,
            Refuses::MoreThan(most) => number > most,
        }
    }
}

/// The range a property keeps a number in, a written one and a styled one alike (lua/convert.rs number_for, styles/cast.rs). Measured
/// in a 0.747 playing client and its server (Roblox, script identity 2; tools/parity/probes/style_clamps.luau and
/// style_values.luau, twice on each side): an end is kept for a number past it, infinity too, and not-a-number stays (an int
/// property's not-a-number is first its least value, which then reads as the lower end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limits {
    None,
    Range(f64, f64),
    /// As Range, but not-a-number is kept as the lower end (Humanoid.WalkSpeed = 0 / 0 reads 0)
    Held(f64, f64),
    /// More than 0, or refused: a write raises "UIAspectRatioConstraint.AspectRatio set to a non-positive value. Value must be a
    /// positive." and the property keeps what it holds; a style's is not applied
    Positive,
    /// 0 or more, or refused: a write raises "UIGridLayout.FillDirectionMaxCells must be set to a non-negative number"
    NotNegative,
    /// A Vector3 that points somewhere: one of next to no length is (-1, -1, -1) ([`Limits::direction`])
    Direction,
    /// A direction, kept one long; a write of one whose square is less than this is passed over ([`PropertyInfo::passes_over`])
    Unit(f32),
    /// As Unit(f32::MIN_POSITIVE), made one long twice over, which moves its last digits ((1, 1, 0) is 0.70710683 twice)
    UnitTwice,
    /// A direction, kept one long; one whose square is next to nothing, or not a number, is (1, 0, 0)
    Pointed,
    /// As Pointed, but one whose square is less than this is (1, 0), and not-a-number stays
    PointedFrom(f32),
    /// A ControllerManager's movement, kept one long above 0.99998 (api_controller_write_band)
    Short,
    /// A Vector3 whose axes are 0 where they are not finite
    Finite,
}

impl Limits {
    /// The limits of property `name` as class `owner` declares it: ImageTransparency, ScrollBarImageTransparency, GroupTransparency and
    /// UIShadow's and UIBlur's Transparency from 0 to 1; AnchorPoint's axes from 0 to 1; LineHeight 0 to 3; MaxVisibleGraphemes -1 at
    /// least; ScrollBarThickness 0 at least; BorderSizePixel 0 to 100; UITextSizeConstraint's MaxTextSize and MinTextSize 1 to 100;
    /// UIScale.Scale float32(1e-7) to 1000; UIAspectRatioConstraint.AspectRatio more than 0. BackgroundTransparency, TextTransparency,
    /// TextStrokeTransparency, UIStroke's Transparency and Thickness, Rotation and the others keep any number.
    fn of(owner: &str, name: &str) -> Self {
        match (owner, name) {
            ("ImageLabel" | "ImageButton" | "ViewportFrame", "ImageTransparency")
            | ("ScrollingFrame", "ScrollBarImageTransparency")
            | ("CanvasGroup", "GroupTransparency")
            | ("UIShadow" | "UIBlur", "Transparency")
            | ("GuiObject", "AnchorPoint") => Limits::Range(0.0, 1.0),
            // (the docs give "Valid values range from 1.0 to 3.0" but not what a value below 1 does: kept as it was until a recording
            // says)
            ("TextLabel" | "TextButton" | "TextBox", "LineHeight") => Limits::Range(0.0, 3.0),
            ("TextLabel" | "TextButton" | "TextBox", "MaxVisibleGraphemes") => Limits::Range(-1.0, f64::INFINITY),
            ("ScrollingFrame", "ScrollBarThickness") => Limits::Range(0.0, f64::INFINITY),
            ("GuiObject", "BorderSizePixel") => Limits::Range(0.0, 100.0),
            // (the docs give MaxTextSize "defaults to 1000 pixels", but the train's parity probes keep a client's 100 at most:
            // kept as it was until a Studio recording says)
            ("UITextSizeConstraint", "MaxTextSize" | "MinTextSize") => Limits::Range(1.0, 100.0),
            // (documented, not measured: "must be non-negative", "clamped to a minimum of 0.01")
            ("UIGridLayout", "FillDirectionMaxCells") => Limits::NotNegative,
            ("UIPageLayout", "TweenTime") => Limits::Held(0.01_f32 as f64, f64::INFINITY),
            // (what these make of a direction or a number they don't store as given, Studio 0.751, a play test's client and its server
            // alike: tools/parity/probes/studio_property_corners.luau)
            ("Accoutrement", "AttachmentForward" | "AttachmentRight" | "AttachmentUp") => Limits::Pointed,
            ("ControllerManager", "FacingDirection" | "UpDirection") => Limits::Unit(1e-5),
            ("ControllerManager", "MovingDirection") => Limits::Short,
            ("ControllerPartSensor", "HitNormal") => Limits::Unit(f32::MIN_POSITIVE),
            ("DataModelMesh", "Scale") => Limits::Finite,
            ("LinearVelocity", "LineDirection") => Limits::UnitTwice,
            ("Pose", "MaskWeight") => Limits::Held(0.0, 0.0),
            ("UIDragDetector", "DragAxis") => Limits::PointedFrom(1e-5),
            ("UIScale", "Scale") => Limits::Range(1e-7_f32 as f64, 1000.0),
            // (UIGradient.Scale is not kept here, though its page says "clamped to a minimum of 0.001": Studio 0.751.630 reads 0,
            // -2 and 0.0005 back as written, ui-world/defaults 2026-12-18-030430-9cf5cc; a gradient is drawn at 0.001 at least)
            ("UIAspectRatioConstraint", "AspectRatio") => Limits::Positive,
            ("ViewportFrame", "LightDirection") => Limits::Direction,
            // (its page: "constrained to values between 0° and 89°"; Studio 0.751 keeps 89.9, tools/parity/probes/studio_property_limits.luau)
            ("Humanoid", "MaxSlopeAngle") => Limits::Range(0.0, 89.9_f32 as f64),
            // (documented: "clamped to the range [0, 64]", "a maximum value of 10 and a
            // minimum value of 0". StarterPlayer.CharacterJumpPower's "minimum of 0, and maximum of 1000" is not kept: a Studio 0.751
            // play test's client, and our own automation tool's server, read 2000 and -5 back as written,
            // tools/parity/probes/studio_players_defaults.luau)
            ("ProximityPromptService", "MaxIndicatorsVisible") => Limits::Range(0.0, 64.0),
            ("UserInputService", "MouseDeltaSensitivity") => Limits::Range(0.0, 10.0),
            // (documented, not measured, each on its class's reference page: "limited to the range of -25 to 25", "clamped between 0
            // and 1"; a light's on Lighting.ExtendLightRangeTo120's, "always 120 studs", its lower end measured with the table below)
            ("PointLight" | "SpotLight" | "SurfaceLight", "Range") => Limits::Range(0.0, 120.0),
            ("Beam" | "Trail", "LightInfluence") => Limits::Range(0.0, 1.0),
            ("Fire", "Heat") => Limits::Range(-25.0, 25.0),
            // ("It must be in the range of 2 to 30", "[0, 1]", "[-25, 25]", "[0.1, 100]"). The pages give each TimeScale of Fire, Smoke,
            // Sparkles and Explosion as "a value between 0 and 1", but a Studio 0.751 play test's client and our own automation tool's
            // server keep 2 and -1 as written (tools/parity/probes/studio_fx_ranges.luau), so those four keep any number
            ("Fire", "Size") => Limits::Range(2.0, 30.0),
            ("Smoke", "Opacity") => Limits::Range(0.0, 1.0),
            ("Smoke", "RiseVelocity") => Limits::Range(-25.0, 25.0),
            ("Smoke", "Size") => Limits::Range(0.1_f32 as f64, 100.0),
            ("Atmosphere", "StartDistance") => Limits::Held(0.0, f64::INFINITY),
            ("Lighting", "AmbientOcclusionIntensity") => Limits::Range(0.0, 1.0),
            // (measured: a Studio 0.751 play test's client and our own automation tool's server keep a write past an end at it,
            // tools/parity/probes/studio_fx_ranges.luau; Clouds.Cover's page: "Valid range is from 0 to 1", Trail's and Beam's
            // Brightness "any number within the range of 0 to 10000". An end with no write past it in the probe is open)
            ("Clouds", "Cover") => Limits::Range(0.0, 1.0),
            ("Sky", "StarCount") => Limits::Range(0.0, 5000.0),
            ("Explosion", "BlastRadius") => Limits::Range(0.0, 100.0),
            // (studio_scale_to_members, Studio 0.751)
            ("SurfaceGui", "PixelsPerStud") => Limits::Range(1.0, 10000.0),
            ("Explosion", "DestroyJointRadiusPercent") => Limits::Range(0.0, 1.0),
            ("Trail", "Lifetime") => Limits::Range(0.01_f32 as f64, 20.0),
            ("Trail" | "Beam", "Brightness") => Limits::Range(0.0, 10000.0),
            ("Trail" | "Beam", "LightEmission") => Limits::Range(0.0, 1.0),
            ("Beam", "Segments") => Limits::Range(1.0, 1000.0),
            ("Light", "Brightness") => Limits::Range(0.0, f64::INFINITY),
            ("SpotLight" | "SurfaceLight", "Angle") => Limits::Range(0.0, 180.0),
            ("Sky", "SunAngularSize") => Limits::Range(0.0, 60.0),
            ("Dialog", "TriggerDistance") => Limits::Range(0.0, 400.0),
            // (each "Ranges from ... to ..." of its reference page, AudioReverb.yaml, AudioFader.yaml and AudioEqualizer.yaml (MidRange:
            // "Both crossover frequencies range from 200 to 20,000", each end of the NumberRange); a Studio 0.751 play test's client and our
            // own automation tool's server keep a write past either end at it: tools/parity/probes/studio_sound_ranges.luau)
            ("AudioReverb", "DecayRatio" | "Density" | "Diffusion") => Limits::Range(0.1_f32 as f64, 1.0),
            ("AudioReverb", "DecayTime") => Limits::Range(0.1_f32 as f64, 20.0),
            ("AudioReverb", "DryLevel" | "WetLevel") => Limits::Range(-80.0, 20.0),
            ("AudioReverb", "EarlyDelayTime") => Limits::Range(0.0, 0.3_f32 as f64),
            ("AudioReverb", "LateDelayTime") => Limits::Range(0.0, 0.1_f32 as f64),
            ("AudioReverb", "HighCutFrequency" | "LowShelfFrequency" | "ReferenceFrequency") => Limits::Range(20.0, 20000.0),
            ("AudioReverb", "LowShelfGain") => Limits::Range(-36.0, 12.0),
            ("AudioFader", "Volume") => Limits::Range(0.0, 10.0),
            ("AudioEqualizer", "HighGain" | "LowGain" | "MidGain") => Limits::Range(-80.0, 10.0),
            ("AudioEqualizer", "MidRange") => Limits::Range(200.0, 20000.0),
            // (measured, Studio 0.751, a play test's client and its server alike: every number, Vector2, Vector3, NumberRange and
            // NumberSequence property a game script can write, 957 of them on 184 classes, each written 18 numbers from -1e9 to 1e9, the
            // infinities and not-a-number, on a new instance and on one that held another value; these are the ones that keep a range and are not
            // above. The ones a game's scripts write are in tools/parity/probes/studio_property_limits.luau. The ones that leave a write
            // of not-a-number or of an infinity: [`Refuses::of`])
            ("AlignOrientation", "MaxAngularVelocity" | "MaxTorque")
            | ("AlignPosition", "MaxAxesForce" | "MaxForce" | "MaxVelocity")
            | ("AngularVelocity", "MaxTorque")
            | ("AnimationConstraint", "AngularDamping" | "AngularStrength" | "LinearDamping" | "LinearStrength" | "MaxForce" | "MaxTorque")
            | ("BallSocketConstraint", "MaxFrictionTorque" | "Radius")
            | ("Beam", "Width0" | "Width1")
            | ("BillboardGui", "DistanceLowerLimit" | "DistanceStep")
            | ("ControllerPartSensor", "LadderSearchHeight" | "LadderSearchOffset")
            | ("CylindricalConstraint", "AngularSpeed" | "MotorMaxTorque" | "ServoMaxTorque")
            | ("DragDetector", "MaxForce" | "MaxTorque")
            | ("HingeConstraint", "AngularSpeed" | "MotorMaxTorque" | "Radius" | "ServoMaxTorque")
            | ("Humanoid", "HealthDisplayDistance" | "JumpHeight" | "NameDisplayDistance" | "WalkSpeed")
            | ("LineForce", "MaxForce")
            | ("RodConstraint", "Thickness")
            | ("RopeConstraint", "Length" | "Thickness" | "WinchForce" | "WinchSpeed" | "WinchTarget")
            | ("SlidingBallConstraint", "MotorMaxAcceleration" | "MotorMaxForce" | "ServoMaxForce" | "Size" | "Speed")
            | ("SpringConstraint", "Damping" | "MaxForce" | "MinLength" | "Radius" | "Stiffness" | "Thickness")
            | ("TorsionSpringConstraint", "Damping" | "MaxTorque" | "Radius" | "Stiffness")
            | ("Trail", "MaxLength" | "MinLength")
            | ("UIDragDetector", "SelectionModeRotateSpeed")
            | ("UniversalConstraint", "Radius") => Limits::Held(0.0, f64::INFINITY),
            ("Beam" | "Trail", "TextureLength")
            | ("HapticEffect", "Radius")
            | ("SpringConstraint", "FreeLength" | "MaxLength") => Limits::Held(0.1_f32 as f64, f64::INFINITY),
            ("SkateboardPlatform", "Steer" | "Throttle") => Limits::Held(-1.0, 1.0),
            ("ParticleEmitter", "FlipbookSizeX" | "FlipbookSizeY") => Limits::Held(1.0, 64.0),
            ("BasePart", "CollisionGroupId") => Limits::Held(-1.0, 31.0),
            ("RodConstraint", "Length") => Limits::Held(0.2_f32 as f64, f64::INFINITY),
            ("PyramidHandleAdornment", "Sides") => Limits::Held(3.0, 32.0),
            ("Atmosphere", "Density" | "Offset")
            | ("BasePart", "Elasticity")
            | ("Beam" | "Decal" | "Explosion" | "Fire" | "ParticleEmitter" | "Smoke" | "Sparkles" | "Trail", "LocalTransparencyModifier")
            | ("Clouds", "Density")
            | ("ColorCorrectionEffect", "ColorLutIntensity")
            | ("DepthOfFieldEffect", "FarIntensity" | "NearIntensity")
            | ("DragDetector", "TrackballRadialPullFactor" | "TrackballRollFactor")
            | ("FaceControls", _)
            | ("InputActionLabel", "ImageTransparency" | "TextTransparency")
            | ("InputBinding", "PressedThreshold" | "ReleasedThreshold")
            | ("VideoDisplay", "VideoTransparency") => Limits::Range(0.0, 1.0),
            ("AirController", "BalanceMaxTorque" | "BalanceSpeed" | "MoveMaxForce" | "TurnMaxTorque" | "TurnSpeedFactor")
            | ("ClimbController", "AccelerationTime" | "BalanceMaxTorque" | "BalanceSpeed" | "MoveMaxForce")
            | ("ControllerBase", "MoveSpeedFactor")
            | ("ControllerManager", "BaseMoveSpeed" | "BaseTurnSpeed")
            | ("GroundController", "AccelerationTime" | "BalanceMaxTorque" | "BalanceSpeed" | "DecelerationTime" | "GroundOffset" | "StandForce" | "StandSpeed" | "TurnSpeedFactor")
            | ("SwimController", "AccelerationTime" | "PitchMaxTorque" | "PitchSpeedFactor" | "RollMaxTorque" | "RollSpeedFactor")
            | ("WireframeHandleAdornment", "Thickness") => Limits::Range(0.0, f64::INFINITY),
            ("AudioChorus", "Depth" | "Mix")
            | ("AudioDistortion", "Level")
            | ("AudioEcho", "Feedback")
            | ("AudioFlanger", "Mix")
            | ("AudioTremolo", "Depth" | "Duty" | "Shape" | "Square")
            | ("GroundController", "AccelerationLean")
            | ("VideoPlayer", "PlaybackSpeed")
            | ("WrapLayer", "TargetShaping") => Limits::Range(0.0, 1.0),
            ("Sound", "EmitterSize" | "MaxDistance" | "MinDistance" | "RollOffMaxDistance" | "RollOffMinDistance")
            | ("VideoFrame", "RollOffMaxDistance" | "RollOffMinDistance") => Limits::Range(0.0, f32::MAX as f64),
            ("AudioEcho", "DryLevel" | "WetLevel") => Limits::Range(-80.0, 10.0),
            ("AudioDeviceInput" | "AudioTextToSpeech" | "AudioWindSynthesizer" | "VideoPlayer", "Volume") => Limits::Range(0.0, 3.0),
            ("AudioChorus" | "AudioFlanger", "Rate")
            | ("AudioTextToSpeech", "PlaybackSpeed")
            | ("AudioTremolo", "Frequency") => Limits::Range(0.0, 20.0),
            ("BillboardGui" | "ParticleEmitter" | "SurfaceGui", "Brightness") => Limits::Range(0.0, 10000.0),
            ("MaterialVariant" | "SurfaceAppearance" | "TerrainDetail", "EmissiveStrength") => Limits::Range(0.0, f64::INFINITY),
            ("AudioEcho", "DelayTime")
            | ("AudioGate", "Attack" | "Release") => Limits::Range(0.001_f32 as f64, 5.0),
            ("CylindricalConstraint" | "HingeConstraint", "AngularResponsiveness")
            | ("RopeConstraint", "WinchResponsiveness") => Limits::Range(5.0, 200.0),
            ("DragDetector", "MaxDragAngle" | "MinDragAngle") => Limits::Range(-180.0, 180.0),
            ("AudioCompressor", "MakeupGain")
            | ("AudioFilter", "Gain") => Limits::Range(-30.0, 30.0),
            ("AudioTremolo", "Skew")
            | ("WrapLayer", "Puffiness") => Limits::Range(-1.0, 1.0),
            ("VideoFrame", "Volume") => Limits::Range(0.0, 10.0),
            ("Atmosphere", "Glare" | "Haze") => Limits::Range(0.0, 10.0),
            ("CylinderHandleAdornment", "Angle")
            | ("Decal", "Rotation") => Limits::Range(0.0, 360.0),
            ("CylindricalConstraint", "MotorMaxAngularAcceleration")
            | ("HingeConstraint", "MotorMaxAcceleration") => Limits::Range(0.0, 500000.0),
            ("AudioPitchShifter", "Pitch")
            | ("AudioTextToSpeech", "Speed") => Limits::Range(0.5, 2.0),
            ("ControllerPartSensor", "SearchDistance") => Limits::Range(f64::NEG_INFINITY, 15000.0),
            ("Humanoid", "HipHeight") => Limits::Range(-2048.0, 2048.0),
            ("DepthOfFieldEffect", "InFocusRadius") => Limits::Range(-500.0, 500.0),
            ("AudioGate", "Threshold") => Limits::Range(-80.0, 30.0),
            ("AudioCompressor", "Threshold") => Limits::Range(-60.0, 0.0),
            ("AudioLimiter", "MaxLevel") => Limits::Range(-12.0, 0.0),
            ("AudioTextToSpeech", "Pitch") => Limits::Range(-12.0, 12.0),
            ("GroundController", "Friction") => Limits::Range(0.0, 2.0),
            ("BasePart", "Friction") => Limits::Range(0.0, 2.0),
            ("TorsionSpringConstraint", "Coils") => Limits::Range(0.0, 8.0),
            ("Sky", "MoonAngularSize") => Limits::Range(0.0, 60.0),
            ("GroundController", "FrictionWeight") => Limits::Range(0.0, 100.0),
            ("Path2D", "Thickness") => Limits::Range(0.0, 100.0),
            ("UIStroke", "ZIndex") => Limits::Range(0.0, f64::INFINITY),
            ("DepthOfFieldEffect", "FocusDistance") => Limits::Range(0.0, 500.0),
            ("Humanoid", "JumpPower") => Limits::Range(0.0, 1000.0),
            ("AudioEcho", "RampTime") => Limits::Range(0.0, 60000.0),
            ("SurfaceGui", "MaxDistance") => Limits::Range(0.0, 1e38_f32 as f64),
            ("AudioCompressor", "Attack") => Limits::Range(0.0001_f32 as f64, 0.5),
            ("AudioLimiter", "Release") => Limits::Range(0.001_f32 as f64, 1.0),
            ("AudioFlanger", "Depth") => Limits::Range(0.01_f32 as f64, 1.0),
            ("AudioCompressor", "Release") => Limits::Range(0.01_f32 as f64, 5.0),
            ("AudioFilter", "Q") => Limits::Range(0.1_f32 as f64, 10.0),
            ("TextGenerator", "Temperature") => Limits::Range(0.4_f32 as f64, 1.0),
            ("TextGenerator", "TopP") => Limits::Range(0.5, 1.0),
            ("InputBinding", "ResponseCurve") => Limits::Range(1.0, 10.0),
            ("AudioCompressor", "Ratio") => Limits::Range(1.0, 50.0),
            ("InputActionLabel", "TextSize") => Limits::Range(1.0, 200.0),
            ("AudioFilter", "Frequency") => Limits::Range(20.0, 22000.0),
            _ => Limits::None,
        }
    }

    /// `number` kept within the range (not-a-number stays, or is the lower end: [`Limits::Held`])
    #[inline]
    pub fn keep(self, number: f64) -> f64 {
        match self {
            Limits::Range(low, high) => number.clamp(low, high),
            Limits::Held(low, high) => number.max(low).min(high),
            Limits::Finite if !number.is_finite() => 0.0,
            _ => number,
        }
    }

    /// The Vector3 a property of these limits keeps of a written or styled one (a Vector2's third axis is 0). ViewportFrame.LightDirection keeps one of any
    /// length down to 0.0031622937 studs, infinities and not-a-number too, and is its default for a shorter one (Studio 0.751, a play
    /// test's client and its server alike, the least one kept along six ways: tools/parity/probes/light_direction.luau). The sum is in
    /// float32: a float64's would keep one the client drops.
    #[inline]
    pub fn direction(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let given = [x, y, z];
        let square = x * x + y * y + z * z;
        let unit = |v: [f32; 3]| {
            let inverse = 1.0 / (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            v.map(|axis| axis * inverse)
        };
        match self {
            Limits::Direction if square <= 1e-5 * (square + 1.0) && square.is_finite() => [-1.0; 3],
            Limits::Unit(least) if square >= least => unit(given),
            Limits::UnitTwice if square >= f32::MIN_POSITIVE => unit(unit(given)),
            // (1e-18 long is too short, 1e-10 is not)
            Limits::Pointed => if square > 1e-30 { unit(given) } else { [1.0, 0.0, 0.0] },
            Limits::PointedFrom(least) if square < least => [1.0, 0.0, 0.0],
            // A cardinal DragAxis is exactly one long, even when multiplying by the reciprocal
            // length would leave it a float step short (studio_property_corners.luau).
            Limits::PointedFrom(_) if square.is_finite() && (x == 0.0 || y == 0.0) => given.map(|axis| axis / square.sqrt()),
            Limits::PointedFrom(_) => unit(given),
            Limits::Short if square.sqrt() > 0.99998 => unit(given),
            _ => given,
        }
    }
}

/// The numeric components a property can refuse, supplied by the stored value.
#[doc(hidden)]
pub trait PropertyValue {
    fn refused_by(&self, property: &PropertyInfo) -> bool;
}

impl<T: PropertyValue + ?Sized> PropertyValue for &T {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for &mut T {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for Box<T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::rc::Rc<T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::sync::Arc<T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + Clone> PropertyValue for std::borrow::Cow<'_, T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::cell::Ref<'_, T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::cell::RefMut<'_, T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::sync::MutexGuard<'_, T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::sync::RwLockReadGuard<'_, T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl<T: PropertyValue + ?Sized> PropertyValue for std::sync::RwLockWriteGuard<'_, T> {
    #[inline]
    fn refused_by(&self, property: &PropertyInfo) -> bool {
        (**self).refused_by(property)
    }
}

impl PropertyInfo {
    /// Whether a script's write of `value`, as the property would store it, changes nothing without a word: a number, axis or end it
    /// refuses ([`Refuses`]), or a direction too short to make one long ([`Limits::Unit`]).
    #[inline]
    pub fn passes_over(&self, value: &(impl PropertyValue + ?Sized)) -> bool {
        value.refused_by(self)
    }

    /// The type a client names when it refuses a value for the property ("Unable to assign property Attachment0. Attachment
    /// expected, got table"): the engine's own type, an Instance-typed property's class. Measured in Roblox 0.747, two
    /// sessions of a client and two of a server: every property a game script reaches whose write can be refused for its type,
    /// 834 of them, each written 46 kinds of value (an Instance, content or datatype property) or 7 (the others).
    #[doc(hidden)]
    pub fn cast_type(&self) -> &str {
        match self.script_type {
            ScriptType::Instance => self.instance_type.as_deref().unwrap_or("Instance"),
            ScriptType::CFrame => "CoordinateFrame",
            ScriptType::Rect => "Rect2D",
            ScriptType::String if self.engine_type == EngineType::ContentId => "ContentId",
            _ => &self.script_type_name,
        }
    }
}

/// A default as recorded: the dump's JSON encoding, an rbx-dom value (Lune supplement), or an
/// undecodable entry kept so `raw_defaults.contains_key` matches raw JSON lookup during inheritance.
#[derive(Clone, Debug)]
pub enum RawDefault {
    Json(serde_json::Value),
    Dom(Variant),
    /// An rbx-dom enum default resolved to the interned item
    EnumItem(EnumItemId),
    /// Recorded in the dump, but undecodable (e.g. `null` or an unsupported `$t`)
    None,
}

/// How a class's instances refuse a Parent write (instance::set_parent; measured in a 0.747 playing client and server, every
/// service a game script gets and every locked instance the engine makes: tools/parity/probes/parent_locks.luau).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParentLock {
    /// What the engine locks (the DataModel, a destroyed instance, the PlayerMouse, a service of
    /// [`INSTANCE_LOCKED_SERVICES`]) refuses as an instance, after a write of the parent it has passed as no change: "The
    /// Parent property of Workspace is locked, current parent: <its parent>, new parent NULL"
    Instance,
    /// A service the engine locked refuses by its class, every write, the parent it has too: "Cannot change Parent of type
    /// Lighting" (the settings services and UserGameSettings too)
    Service,
    /// Every instance of the class in place refuses by its class, as a [`ParentLock::Service`] does ([`CLASS_LOCKED`]); no
    /// script makes one (none is creatable)
    Class,
}

/// The services a 0.747 client and server lock as an instance (they accept the parent they have and name it in the lock's
/// message); the other 112 services they answer GetService with refuse by class. Nothing in the API dump tells the two apart
/// (security, superclass, serialization, being there at the start), so the list is measured: tools/parity/probes/parent_locks.luau,
/// and a server's SpawnerService, which its first character load makes (loopback/character_placement.luau).
pub const INSTANCE_LOCKED_SERVICES: &[&str] = &[
    "AnimationClipProvider", "AssetService", "CollectionService", "ContentProvider", "ContextActionService", "CookiesService",
    "Debris", "GuidRegistryService", "HeightmapImporterService", "KeyboardService", "KeyframeSequenceProvider",
    "MemoryStoreService", "PermissionsService", "PhysicsService", "Players", "ProximityPromptService", "RunService",
    "ScriptService", "Selection", "SpawnerService", "StarterGui", "StarterPack", "Stats", "TeleportService", "TestService", "TextService",
    "TouchInputService", "TweenService", "VirtualInputManager", "Workspace",
];

/// The classes other than services that refuse every Parent write by class (measured in a 0.747 client and server:
/// "Cannot change Parent of type Terrain"); a player's Backpack and StarterGear, the Camera and the Player have no lock.
pub const CLASS_LOCKED: &[&str] = &[
    "BubbleChatConfiguration", "ChannelTabsConfiguration", "ChatInputBarConfiguration", "ChatWindowConfiguration", "ClientReplicator", "PlayerGui",
    "PlayerScripts", "ScreenshotHud", "ServerReplicator", "StarterCharacterScripts", "StarterPlayerScripts", "Terrain", "TextFilterResult", "Translator",
];

/// Precomputed per-class hot-path predicates (`ClassInfo::flags`), filled once when a [`Reflection`] loads so write
/// pricing, reparent checks and event dispatch read a single bitmask instead of hashing class names.
#[doc(hidden)]
pub mod class_flags {
    pub const BASE_PART: u32 = 1 << 0;
    pub const CAMERA: u32 = 1 << 1;
    pub const ATTACHMENT: u32 = 1 << 2;
    pub const GUI_OBJECT: u32 = 1 << 3;
    pub const TEXT_OBJECT: u32 = 1 << 4;
    pub const UI_COMPONENT: u32 = 1 << 5;
    pub const EFFECT: u32 = 1 << 6;
    pub const TOGGLE_EFFECT: u32 = 1 << 7;
    pub const JOINT: u32 = 1 << 8;
    pub const TRANSFORM: u32 = 1 << 9;
    pub const ANIMATION_TRACK: u32 = 1 << 10;
    pub const FLOAT_CURVE: u32 = 1 << 11;
    pub const VALUE_BASE: u32 = 1 << 12;
    pub const SETTINGS_ROOT: u32 = 1 << 13;
    pub const MODEL_NOT_WORLD: u32 = 1 << 14;
    pub const TRUSS_PART: u32 = 1 << 15;
    /// A LayerCollector (ScreenGui, SurfaceGui, BillboardGui): a GUI object below one is drawn and laid out (cost.rs GUI_PLAIN)
    pub const LAYER_COLLECTOR: u32 = 1 << 16;
    /// A Tool or subclass (Flag): guards ContextActionService and tool hooks on `reparent`
    pub const TOOL: u32 = 1 << 17;
    /// PlayerGui or Workspace: changed text below it can incur the client lookup.
    pub const TEXT_ROOT: u32 = 1 << 18;
    pub const CONTROLLER_MANAGER: u32 = 1 << 19;
}

/// Precomputed per-class parent-rule tags (`ClassInfo::parent_rule`) checked by `instance::parent_rule`.
#[doc(hidden)]
pub mod parent_rules {
    pub const CHILD_MASK: u8 = 0x0F;
    pub const AD_PORTAL: u8 = 1;
    pub const ANIMATOR: u8 = 2;
    pub const BONE: u8 = 3;
    pub const BASE_WRAP: u8 = 4;
    pub const SURFACE_APPEARANCE: u8 = 5;
    /// `TextChannelWindow` parent: accepts only classes with `TEXT_CHANNEL_CHILD`
    pub const TEXT_CHANNEL_WINDOW: u8 = 1 << 7;
    /// Allowed child of `TextChannelWindow`
    pub const TEXT_CHANNEL_CHILD: u8 = 1 << 6;
}

/// A class: the dump's (ReflectedClass) merged over rbx-dom's ([`ClassInfo::reflected`] tells them apart).
#[derive(Debug)]
#[non_exhaustive]
pub struct ClassInfo {
    pub id: ClassId,
    pub name: Box<str>,
    pub superclass: Option<ClassId>,
    pub creatable: bool,
    pub service: bool,
    /// Roblox tags the class itself NotReplicated (rbx-dom's tag; a subclass has its own: Object is tagged, Instance is not)
    pub not_replicated: bool,
    /// How its instances refuse a Parent write ([`ParentLock`])
    pub parent_lock: ParentLock,
    /// Its instances are copied by nothing ([`crate::instance::UNCOPIED`])
    pub uncopied: bool,
    /// Its properties a clone does not copy, its ancestors' too ([`crate::instance::UNSAVED`])
    #[doc(hidden)]
    pub unsaved: Box<[NameId]>,
    /// Hot-path class flags ([`class_flags`])
    #[doc(hidden)]
    pub flags: u32,
    /// Hot-path parent rule tags ([`parent_rules`])
    #[doc(hidden)]
    pub parent_rule: u8,
    ancestors: Box<[u64]>,
    /// Resolved (inherited) members
    pub properties: FxHashMap<NameId, u32>,
    pub events: FxHashSet<NameId>,
    pub methods: FxHashSet<NameId>,
    pub callbacks: FxHashSet<NameId>,
    /// Own recorded defaults (`None`: the class has no default table at all)
    pub raw_defaults: Option<FxHashMap<NameId, RawDefault>>,
    /// The dump lists it: ReflectionService (GetClass, GetClasses) reports it. The classes only rbx-dom describes are the ones a
    /// script cannot get there (Player, CoreGui, UserGameSettings: GetClass gives nil for them in a playing client)
    pub reflected: bool,
    /// The dump's `serialized` (ReflectedClass.Serialized)
    pub serialized: bool,
    /// The dump's `display` as (key, text) pairs (ReflectedClass.Display: Category, and DeprecationMessage where the class has one;
    /// [`Self::category`], [`Self::deprecation_message`])
    pub display: DisplayData,
    /// The dump's `permits` (ReflectedClass.Permits: `New`, `GetService`; [`Permits`]); none for a class only rbx-dom describes
    pub permits: Permits,
    /// Every class whose superclass this is, rbx-dom's included, in name order (ReflectedClass.Subclasses)
    pub subclasses: Box<[ClassId]>,
    /// The dump's own deprecated lower-case members (inherited) and the member each stands for, by kind
    /// ([`Reflection::property_alias`], [`Reflection::method_alias`]): `brickColor` is BrickColor, `getService` GetService
    /// (a method's with the class its behaviour is looked up from, [`Reflection::alias_lookup_class`])
    property_aliases: FxHashMap<NameId, NameId>,
    method_aliases: FxHashMap<NameId, (NameId, ClassId)>,
    own_properties: Vec<u32>,
    own_events: Vec<NameId>,
    own_methods: Vec<NameId>,
    own_callbacks: Vec<NameId>,
}

impl ClassInfo {
    /// `Class.Ancestors[Name]` (the class itself included).
    #[inline]
    pub fn is_a(&self, class: ClassId) -> bool {
        let word = (class / 64) as usize;
        word < self.ancestors.len() && self.ancestors[word] & (1u64 << (class % 64)) != 0
    }
}

/// An enum (`Enum.<Name>`).
#[derive(Debug)]
#[non_exhaustive]
pub struct EnumInfo {
    pub id: EnumId,
    pub name: Box<str>,
    /// Enumerated items (GetEnumItems order; aliases excluded: [`Reflection::enum_items_of`], [`Reflection::legacy_names`])
    pub items: Vec<EnumItemId>,
    /// Items by name, legacy names included
    pub by_name: FxHashMap<Box<str>, EnumItemId>,
    pub by_value: FxHashMap<i64, EnumItemId>,
}

/// An enum item (`Enum.<Enum>.<Name>`).
#[derive(Debug)]
#[non_exhaustive]
pub struct EnumItemInfo {
    pub id: EnumItemId,
    pub name: Box<str>,
    pub value: f64,
    pub enum_type: EnumId,
}

/// The database used by readers that only need metadata.
pub type Reflection = Database<()>;

/// The class, member and enum database. `D` chooses how to decode a default. It owns no data,
/// so readers and the runtime can share a single allocation and all the same lazy indexes.
#[repr(C)]
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct Database<D> {
    defaults: std::marker::PhantomData<fn() -> D>,
    pub version: String,
    pub classes: Vec<ClassInfo>,
    pub properties: Vec<PropertyInfo>,
    class_ids: FxHashMap<Box<str>, ClassId>,
    names: Vec<Box<str>>,
    name_ids: FxHashMap<Box<str>, NameId>,
    pub enums: Vec<EnumInfo>,
    pub enum_items: Vec<EnumItemInfo>,
    enum_ids: FxHashMap<Box<str>, EnumId>,
    /// data/font-enums.json `fromEnum`: Enum.Font name -> (family, weight, style)
    pub font_enum_faces: FxHashMap<Box<str>, (Box<str>, Box<str>, Box<str>)>,
    /// The dump's deprecated event names that fire with ChildAdded and with a value object's Changed (lua's
    /// `instance.childAdded`, `IntValue.changed`): signals of their own the engine fires beside the others
    pub child_added_alias: Option<NameId>,
    pub changed_alias: Option<NameId>,
    /// The methods, events and callbacks with all the dump says of them, built on first use (members.rs)
    #[doc(hidden)]
    pub members: OnceLock<members::Members>,
    /// The dump they are built from (the compiled-in one; [`Self::from_dump`] builds them at once)
    #[doc(hidden)]
    pub member_source: DumpSource,
    /// The names a client knows ([`Self::knows_name`]), built on first use
    known_names: OnceLock<FxHashSet<Box<str>>>,
    /// What a property's Read and Write permits need, by its declaring class ([`CAPABILITY_PROPERTIES`], [`Self::restriction`])
    restrictions: FxHashMap<(ClassId, NameId), Restriction>,
    /// The ids of the well-known classes this reflection has, by [`KClass`]'s number ([`Self::k`])
    #[doc(hidden)]
    pub well_known: Vec<Option<ClassId>>,
    /// Cached NameId of `PrimaryPart` (used on reparent)
    #[doc(hidden)]
    pub primary_part: Option<NameId>,
    /// What tells this reflection from every other the process made ([`Self::unique`])
    unique: Unique,
}

/// A number no other reflection of the process has: drawn when the reflection is made, never given again
#[derive(Debug)]
struct Unique(u64);

impl Default for Unique {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Unique(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// What a property's Read and Write permits need ([`CAPABILITY_PROPERTIES`]): the capabilities of each (services/reflection_data.rs
/// Caps), None for a permit the property lacks (a property with neither is no member scripts can use), and whether IsPropertyModified,
/// ResetPropertyToDefault and GetStyled take it for a property: all but a BinaryString (AudioEmitter.AngleAttenuation is none of theirs
/// where Instance.UniqueId, of a type with no script name either, is refused for its capability; measured).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restriction {
    pub read: Option<u64>,
    pub write: Option<u64>,
    pub named: bool,
}

/// The properties whose Read or Write permit needs a capability a game script lacks, and the hidden ones with no permit at all: (the
/// declaring class, the property, the Read permit's capabilities, the Write permit's (None for no such permit), whether the property-name
/// methods take it: [`Restriction::named`]), from data/reflection-security.json and data/reflection.json (tools/capability-properties.mjs
/// writes data/capability-properties.rs). A playing client and a server answer a game script's
/// access to each as the permits say (measured in Roblox 0.747, script identity 2: the 732 properties of 128 classes a game script
/// reaches of the 1,607 data/reflection-security.json lists, the same on both): a read of one whose Read permit needs a capability it lacks raises
/// "The current thread cannot read 'DataCost' (lacking capability LocalUser)", before a child of that name is looked for, and
/// a write "The current thread cannot write 'DataCost' (lacking capability LocalUser)", naming the Read permit's capability
/// whatever the Write permit needs (UniqueId's needs RobloxEngine and names RobloxScript, the Read's), before the value is cast
/// and whether or not the property is read only; a property it reads whose Write permit needs one raises
/// "The current thread cannot write 'LightingStyle' (lacking capability PluginOrOpenCloud)" before the value is cast. A property
/// with neither permit is no member (`DataModel.ForceR15 is not a valid member`), and its name finds a child.
/// Engine::resolve_member applies them (instance.rs), and the property-name methods (lua/instance.rs property_name_arg).
pub const CAPABILITY_PROPERTIES: &[(&str, &str, Option<&str>, Option<&str>, bool)] = include!("../data/capability-properties.rs");

/// Classes rbx-dom's database (Roblox 751) describes beyond the dump's that its database 700 did not: the engine leaves them out
/// as it did then, so GetService, FindService and Instance.new answer for them as on database 700 (a name no class has, or a
/// service's through [`crate::services::HIDDEN_SERVICES`]: BranchService nil, VoxelBuffer and AvatarAbilityRules "is not a valid
/// Service name", and the plugin services an edit run makes, tools/parity/probes/plugin_services.luau). A Studio 0.751 has them
/// (data/reflection-security.json); what a game script gets of most is not recorded. The other classes it describes beyond the
/// dump are the ones a client was measured to know, with every name of database 700
/// (`rbx_dom_classes_beyond_the_dump_are_measured_ones`).
#[doc(hidden)]
pub const NEWER_CLASSES: &[&str] = &[
    "AnimatedImageService", "AnimationBinding", "AppAgeSignalsService", "AppHandle", "AssetQualityService", "AvatarAbilityRules",
    "BackendReplicatedStorage", "BackendServerScriptService", "BackendServerStorage", "BranchService", "CallingService",
    "ClientStorageService", "CloudClientService", "CloudExecutionService", "ComputeFunctionEditingService",
    "ComputeFunctionService", "CrossDMCommandService", "CustomFaceControls", "DataModelChangeLogService", "DataModelDiff",
    "DeferredAssetManagerService", "DesignFoundationsService", "DeviceDisplayService", "DisplayWakeLock", "EditorSourceService",
    "ExternalIdentityService", "FeatureMatchingSession", "FeatureSearchParams", "FileManagerService", "FilePickerService",
    "FileSyncReplicationService", "FollowRotationBoneBehavior", "FollowTwistBoneBehavior", "FriendsCallingInstance",
    "FriendsCallingParticipant", "FriendsCallingService", "GameDownloaderService", "GongService", "HeatmapQueryService",
    "HiddenPlayerService", "ImageScreenCaptureService", "InputDebugService", "InputReplayService", "InstanceFileSyncService",
    "IntentService", "InternalMessagingService", "InternalMessagingServiceVerifier", "LoadedFile", "LoadedFileService",
    "LuauExpression", "LuauExpressionService", "ModelInfoService", "NavigationGenerator", "NavigationLink",
    "NavigationMeshConfiguration", "NavigationModifier", "NavigationPathFollower", "NavigationService", "OutputLink",
    "ParticipantHandle", "PickedFile", "PinShortcutService", "PlaceSettings", "PlatformLibraries", "PluginConnection",
    "PluginConnectionService", "PluginService", "ProceduralBehaviorSchedulerService", "ProjectService", "RealtimeMedia",
    "RequestOrchestratorService", "RolloutValidation", "RolloutValidationService", "SceneSnapshot", "ScriptDebuggerService",
    "ScriptDiagnosticsService", "ScriptScannerService", "SessionStorage", "SlimAnimationDataEntity",
    "SlimAnimationReplicationService", "SlimDebugSettings", "SlimReplicationService", "StateMachineDefinition",
    "StudioActionOverride", "StudioCaptureService", "StudioDeviceSimulatorService", "StudioScreenshotCapture",
    "TestCoordinatorService", "TestDiscovery", "TestRunRequest", "VirtualFileSystem", "VoxelBuffer", "WindowProtocolService",
    "WrapContentProvider",
];

/// Services Studio keeps for its own tools that its own code gets in a play test (services/studio_view.rs), and that no source the
/// engine loads describes: rbx-dom's description of them is one of [`NEWER_CLASSES`]. Each is a class
/// with Instance's members alone, so that GetService can answer one; no other code gets one (services::hidden_service).
#[doc(hidden)]
pub const TOOL_SERVICES: &[&str] = &[
    "BranchService", "InstanceFileSyncService", "PlaceSettings", "PluginConnectionService", "ScriptDebuggerService", "StudioCaptureService",
    "StudioDeviceSimulatorService",
];

/// Whether the engine loads rbx-dom's description of a class (one the dump has, or one beyond it a client was measured to know).
#[doc(hidden)]
pub fn takes_dom_class(name: &str) -> bool {
    !NEWER_CLASSES.contains(&name)
}

/// Names a 0.747 client knows beside its classes', members', enums' and items' ([`Reflection::knows_name`]): the engine's value
/// type names and a few others, measured (a playing client and a server alike). Others that are neither (`boolean`, `void`,
/// `Objects`, `EnumItem`, `Enums`, `RBXScriptSignal`, `userdata`, `vector`, `game`, `print`, `math`, `Bright red`) it does not know.
const TYPE_NAMES: &[&str] = &[
    "string", "number", "bool", "int", "int64", "float", "double", "null", "nil", "function", "table", "thread", "buffer", "Tuple", "Array",
    "Dictionary", "Map", "Variant", "Content", "ProtectedString", "BinaryString", "SharedString", "Ray", "Region3", "NumberSequence",
    "ColorSequence", "PhysicalProperties", "DateTime", "RaycastParams", "OverlapParams", "EventInstance", "Path2DControlPoint",
    "SecurityCapabilities", "Signal", "Connection", "token", "Rect2D", "InstanceRef", "script", "settings", "stats", "time", "type", "x",
    "part", "folder", "roblox",
];

/// The dump the member info is built from, which Debug gives as its size only.
#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct DumpSource(Option<&'static [u8]>);

impl std::fmt::Debug for DumpSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.0 {
            Some(bytes) => write!(formatter, "DumpSource({} bytes)", bytes.len()),
            None => formatter.write_str("DumpSource(None)"),
        }
    }
}

/// Members services.luau gives behaviours that the Studio dump does not list (Player
/// methods are not in it), interned at load so behaviours can register them ([`BEHAVIOR_METHODS`] files them).
#[doc(hidden)]
pub const BEHAVIOR_ONLY_NAMES: &[&str] = &[
    "ClearCharacterAppearance",
    "DistanceFromCharacter", "GetFriendsOnline", "GetJoinData", "GetMouse", "GetNetworkPing", "GetRankInGroup",
    "GetRankInGroupAsync", "GetRoleInGroup", "GetRoleInGroupAsync", "HasAppearanceLoaded", "IsFriendsWith", "IsInGroup",
    "IsInGroupAsync", "IsVerified", "LoadCharacter", "LoadCharacterAsync", "LoadCharacterBlocking", "LoadCharacterWithHumanoidDescription",
    "LoadCharacterWithHumanoidDescriptionAsync",
    "LoadCharacterWithAvatarRulesAsync",
    "RequestStreamAroundAsync", "Kick", "Move", "AddReplicationFocus", "RemoveReplicationFocus",
    "IsFriendsWithAsync", "GetFriendsOnlineAsync", "GetFriendsInServerAsync", "GetFriendsInUniverseAsync",
    "GetFriendsWhoPlayedAsync",
    // (newer than the dump; a client's raises without server authority: lua/services.luau)
    "GetCameraState",
];

/// The methods a class has only through the engine's behaviours: a script calls them, and neither the dump nor rbx-dom
/// lists them for the class. The engine finds their behaviours; the metadata lists them as [`MemberOrigin::Engine`] members,
/// with no parameters or types (none are recorded). members.rs's tests check this list and [`BEHAVIOR_PROPERTIES`] against a
/// started engine's behaviours in the client, server and edit run contexts.
#[doc(hidden)]
pub const BEHAVIOR_METHODS: &[(&str, &[&str])] = &[
    ("Player", BEHAVIOR_ONLY_NAMES),
    ("NetworkServer", &["EncryptStringForPlayerId"]),
    ("PluginManager", &["CreatePlugin"]),
];

/// The properties a script reads (and writes) only through the engine's behaviours: (class, name, script type, engine type,
/// read-only, serialized). Scripts' Source, which the dump lists for no class (its engine type unrecorded), and TextBox's
/// LocalizedText, which the dump lists for TextLabel and TextButton only (the types and serialization are theirs).
#[doc(hidden)]
pub const BEHAVIOR_PROPERTIES: &[(&str, &str, &str, &str, bool, bool)] =
    &[("LuaSourceContainer", "Source", "string", "", false, true), ("TextBox", "LocalizedText", "string", "string", true, false)];

// Content properties whose string asset id has another name: (declaring class, Content property,
// string property). Measured in Studio (2026-10-12): setting the Content property
// reads back through the string one and the reverse.
const RENAMED_CONTENT: &[(&str, &str, &str)] = &[
    ("Sound", "AudioContent", "SoundId"),
    ("ShirtGraphic", "TextureContent", "Graphic"),
    ("Sky", "SkyboxBackContent", "SkyboxBk"),
    ("Sky", "SkyboxDownContent", "SkyboxDn"),
    ("Sky", "SkyboxFrontContent", "SkyboxFt"),
    ("Sky", "SkyboxLeftContent", "SkyboxLf"),
    ("Sky", "SkyboxRightContent", "SkyboxRt"),
    // Roblox's documentation (not measured): Decal.ColorMapContent is TextureContent renamed, the colour
    // map Texture holds (a Texture's too)
    ("Decal", "ColorMapContent", "Texture"),
];

// Legacy item names: each resolves to the item beside it, which reports its current name, and no enumeration, FromName
// or FromValue answers a legacy one. The names are the LegacyNames of Roblox's published API dump (0.747); all 73 measured
// in a 0.747 client (tools/parity/probes/enum_legacy.luau). KeyCode's value 0 is None there, and Unknown its legacy name.
#[rustfmt::skip]
const ITEM_ALIASES: &[(&str, &[(&str, &str)])] = &[
    ("AccessoryType", &[("TeeShirt", "TShirt")]),
    ("AssetType", &[("TeeShirt", "TShirt"), ("TeeShirtAccessory", "TShirtAccessory")]),
    ("AvatarAssetType", &[("TeeShirtAccessory", "TShirtAccessory")]),
    ("Axis", &[("Left", "X"), ("Right", "X"), ("Bottom", "Y"), ("Top", "Y"), ("Back", "Z"), ("Front", "Z")]),
    ("BinType", &[("Laser", "Script"), ("Rocket", "Script"), ("Slingshot", "Script")]),
    ("CatalogSortType", &[("RecentlyUpdated", "RecentlyCreated")]),
    // (the 0.747 dump's names of two)
    ("DomainType", &[("EXPERIENCE", "Experience"), ("OAUTH", "OAuth")]),
    ("ConnectionError", &[("DisconnectNoResponse", "DisconnectRaknetErrors")]),
    ("ContextActionPriority", &[("Default", "Medium")]),
    ("ControlMode", &[("Mouse Lock Switch", "MouseLockSwitch")]),
    ("DeveloperMemoryTag", &[("PhysicsParts", "BaseParts")]),
    ("ExplosionType", &[("CratersAndDebris", "Craters")]),
    ("ExternalEditorMode", &[("CustomEditor", "UserSelectedEditor")]),
    ("FluidForces", &[("Enabled", "Experimental")]),
    ("Font", &[("Montserrat", "Gotham"), ("GothamSemibold", "GothamMedium"), ("MontserratMedium", "GothamMedium"), ("MontserratBold", "GothamBold"), ("MontserratBlack", "GothamBlack")]),
    ("FormFactor", &[("Block", "Brick")]),
    ("InputType", &[("Action1", "NoInput"), ("Action2", "NoInput"), ("Action3", "NoInput"), ("Action4", "NoInput"), ("Action5", "NoInput"), ("LeftTread", "NoInput"), ("RightTread", "NoInput"), ("Steer", "NoInput"), ("Throtle", "NoInput"), ("Throttle", "NoInput"), ("UpDown", "NoInput")]),
    ("KeyCode", &[("Unknown", "None"), ("Touch", "TouchPosition")]),
    ("Material", &[("Corroded Metal", "CorrodedMetal"), ("Aluminum", "Foil")]),
    ("ModelLevelOfDetail", &[("Deactivated", "Disabled")]),
    ("QualityLevel", &[("Level  1", "Level01"), ("Level  2", "Level02"), ("Level  3", "Level03"), ("Level  4", "Level04"), ("Level  5", "Level05"), ("Level  6", "Level06"), ("Level  7", "Level07"), ("Level  8", "Level08"), ("Level  9", "Level09"), ("Level 10", "Level10"), ("Level 11", "Level11"), ("Level 12", "Level12"), ("Level 13", "Level13"), ("Level 14", "Level14"), ("Level 15", "Level15"), ("Level 16", "Level16"), ("Level 17", "Level17"), ("Level 18", "Level18"), ("Level 19", "Level19"), ("Level 20", "Level20"), ("Level 21", "Level21")]),
    ("RaycastFilterType", &[("Blacklist", "Exclude"), ("Whitelist", "Include")]),
    ("Style", &[("Alternating Supports", "AlternatingSupports"), ("Bridge Style Supports", "BridgeStyleSupports"), ("No Supports", "NoSupports")]),
    ("SurfaceType", &[("Spawn", "Smooth"), ("Unjoinable", "Smooth"), ("Bumps", "Glue")]),
    ("ThreadPoolConfig", &[("PartialThread", "Auto")]),
];

// Events of classes only rbx-dom describes.
const EVENT_SUPPLEMENT: &[(&str, &[&str])] = &[
    (
        "Player",
        &[
            "CharacterAdded",
            "CharacterRemoving",
            "CharacterAppearanceLoaded",
            "Chatted",
            "Idled",
            "OnTeleport",
        ],
    ),
    // (a game script on a client connects to both, and neither fires in a session that is joined: its scripts start after the client
    // connected; tools/parity/probes/studio_close_network.luau)
    ("NetworkClient", &["ConnectionAccepted", "ConnectionFailed"]),
    ("UserGameSettings", &["FullscreenChanged", "StudioModeChanged"]),
    // Fired when a plugin selects a different Studio.Theme (services/settings.rs).
    ("Studio", &["ThemeChanged"]),
];

// Defaults of classes only rbx-dom describes, where it records none: a player starts neutral, on no team (Neutral true,
// TeamColor White, measured in a 0.747 play session: services/teams.rs), and reads DeviceTrustLevel Pending
// (a 0.747 client's and server's player of an offline session: tools/parity/probes/player_members.luau), and loads its avatar's
// appearance (CanLoadCharacterAppearance true: a joining player's, tools/parity/probes/loopback/character_load.luau).
// And where rbx-dom's differ from a client's: the Lighting of a place that saves none, or saves one without values, reads Brightness 1, LightingStyle Realistic, PrioritizeLightingQuality true and ShadowColor
// (0.7, 0.7, 0.72), where rbx-dom has 1.98125, Soft, false and none (Roblox 0.747, a Rojo-built place of each kind, its server at
// its script's first line and its client at a ReplicatedFirst script's first line, at Loaded and 60 frames on, two sessions alike;
// the rest of rbx-dom's Lighting is what they read: docs/engine.md "Lighting a place does not save").
// A default the dump gives is the dump's: its row here gives way ([`Reflection::supplemented_defaults`]).

/// Defaults Roblox's documentation states (create.roblox.com/docs, creator-docs 922ac3d7; 998990ac for the 0.751 rows) where the dump
/// records another or, for a property it lacks, none; they replace the dump's: (class, property, enum, item).
#[doc(hidden)]
pub const DOCUMENTED_DEFAULTS: &[(&str, &str, &str, &str)] = &[
    // (GuiObject.InputSink: "It defaults to InputSink.None, except on GuiButton objects (ImageButton and TextButton)": a TextBox, no
    // GuiButton, reads Activate in Studio 0.751, a play test's client, as the dump has it: tools/parity/probes/studio_defaults_gui1.luau)
    // PlayerGui.ScreenOrientation: "This property defaults to Enum.ScreenOrientation|LandscapeSensor" (PlayerGui.yaml), where the dump
    // gives none and the enum's first item, LandscapeLeft, was read; CurrentScreenOrientation stays LandscapeLeft. A Studio 0.751
    // client on a desktop reads LandscapeSensor, its CurrentScreenOrientation LandscapeLeft and StarterGui's LandscapeSensor (recordings
    // automation/client/play_probe_041/20261218T120717Z and play_probe_056/20261218T122931Z, two takes each)
    ("PlayerGui", "ScreenOrientation", "ScreenOrientation", "LandscapeSensor"),
];

/// The supplements' defaults a dump leaves standing ([`Reflection::supplemented_defaults`])
struct SupplementedDefaults {
    values: Vec<(&'static str, &'static str, Variant)>,
    enums: Vec<&'static (&'static str, &'static str, &'static str, &'static str)>,
}

/// Of [`PROPERTY_SUPPLEMENT`]'s and rbx-dom's rows with no default of their own, the enums': (class, property, enum, item). By name, as
/// a bare number says no enum ([`crate::value::from_dom`] has no value for one).
#[doc(hidden)]
pub const ENUM_DEFAULT_SUPPLEMENT: &[(&str, &str, &str, &str)] = &[
    // ("It changes to Enum.PlayerPresence.Connected once the player's device has finished loading the experience and nothing else is
    // shown in front of it", Roblox's reference; a play test's client reads Connected, RUI-PLAY's docs_input_play_5, recorded with our
    // own automation tool. r-engine's players, a server's too, have no device still loading and nothing in front of the experience)
    ("Player", "Presence", "PlayerPresence", "Connected"),
    ("Player", "DeviceTrustLevel", "PlayerDeviceTrustLevel", "Pending"),
    ("Lighting", "LightingStyle", "LightingStyle", "Realistic"),
];

/// The others', as rbx-dom's values
#[doc(hidden)]
pub fn default_supplement() -> [(&'static str, &'static str, Variant); 8] {
    [
        // (what Studio 0.751 saves of a ViewportFrame never given a camera: 70 degrees, in radians)
        ("ViewportFrame", "CameraCFrame", Variant::CFrame(rbx_dom_weak::types::CFrame::identity())),
        ("ViewportFrame", "CameraFieldOfView", Variant::Float32(70.0 * std::f32::consts::PI / 180.0)),
        ("Player", "Neutral", Variant::Bool(true)),
        ("Player", "TeamColor", Variant::BrickColor(rbx_dom_weak::types::BrickColor::White)),
        ("Player", "CanLoadCharacterAppearance", Variant::Bool(true)),
        ("Lighting", "Brightness", Variant::Float32(1.0)),
        ("Lighting", "PrioritizeLightingQuality", Variant::Bool(true)),
        ("Lighting", "ShadowColor", Variant::Color3(rbx_dom_weak::types::Color3::new(0.7, 0.7, 0.72))),
    ]
}

// Methods the dump lacks: of classes only rbx-dom describes (it lists properties alone): UserGameSettings's and UserSettings' IsUserFeatureEnabled,
// which Roblox's PlayerModule calls (behaviours in lua/services.luau: the user features it asks answer as a measured client's),
// settings()' (services/settings.rs: GetMaxQualityLevel and GetAvailableThemes answer; GetFFlag and GetFVariable are not
// emulated, since r-engine knows no other flag values), and ScriptEditorService's, which Studio's own code calls (data/reflection-security.json's;
// services/script_editor.rs emulates GetEditorSource and UpdateSourceAsync)
const METHOD_SUPPLEMENT: &[(&str, &[&str])] = &[
    (
        "UserGameSettings",
        &[
            "GetCameraYInvertValue",
            "GetOnboardingCompleted",
            "InFullScreen",
            "InStudioMode",
            "SetCameraYInvertVisible",
            "SetGamepadCameraSensitivityVisible",
            "SetOnboardingCompleted",
        ],
    ),
    ("UserSettings", &["IsUserFeatureEnabled"]),
    // (Player methods newer than the dump, data/reflection-security.json's, that lua/services.luau answers as recorded)
    ("Player", &["ClearCachedAvatarAppearance", "PromptAgeCheck"]),
    ("GlobalSettings", &["GetFFlag", "GetFVariable"]),
    ("RenderSettings", &["GetMaxQualityLevel"]),
    ("Studio", &["GetAvailableThemes"]),
    (
        "ScriptEditorService",
        &[
            "ClearUriScript",
            "DeregisterAutocompleteCallback",
            "DeregisterScriptAnalysisCallback",
            "EditSourceAsyncWithRanges",
            "FindScriptDocument",
            "ForceReloadSource",
            "GetActiveScriptDocument",
            "GetEditorSource",
            "GetScriptDocuments",
            "IsAutocompleteCallbackRegistered",
            "IsScriptAnalysisCallbackRegistered",
            "OpenScriptDocumentAsync",
            "OpenStringValueDocumentAsync",
            "OpenTemporaryDocumentAsync",
            "OpenTextDocumentAsync",
            "RegisterAutocompleteCallback",
            "RegisterScriptAnalysisCallback",
            "SetUriScript",
            "StripComments",
            "UpdateSourceAsync",
        ],
    ),
];

// Properties the dump leaves out: (class, name, script type, engine type or enum, scriptable, serialized). Path2D keeps its
// control points in PropertiesSerialize, a BinaryString only files see, and a Transparency that only the engine's own
// scripts reach, like its selection (path2d.rs; measured in Studio 0.747 and a playing client, Studio 0.744).
// The streaming and player settings below are properties place files hold and the engine reads (world/gravity.rs):
// Studio 0.740's ReflectionService listed them with no permits, 0.747's lists them no more, and they are still there
// (0.747 reads Workspace.StreamingMinRadius 64 and Players.BanningEnabled true at plugin identity). They are stored, and
// refused to code that lacks their permits' capabilities ([`CAPABILITY_PROPERTIES`]): a playing client's and a server's game script
// (script identity 2, Studio 0.746) raise "The current thread cannot read 'StreamingMinRadius' (lacking capability
// PluginOrOpenCloud)", and "cannot write" for an assignment (tools/parity/probes/api_747.luau; StarterGui.VirtualCursorMode:
// RUI-PLAY's docs_input_play_5, recorded with our own automation tool; Model.LevelOfDetail: tools/parity/probes/instances.luau,
// loopback/replicated_properties.luau). A plugin's code reads and writes them.
const PROPERTY_SUPPLEMENT: &[(&str, &str, &str, &str, bool, bool)] = &[
    ("Path2D", "PropertiesSerialize", "any", "BinaryString", false, true),
    ("Path2D", "Transparency", "number", "float", true, true),
    ("Path2D", "SelectedControlPoint", "number", "int", true, false),
    ("Path2D", "SelectedControlPointData", "any", "", true, false),
    // (a StyleQuery's conditions, as a model file holds them: a BinaryString only the engine reads, styles/codec.rs; measured in
    // Studio 0.747's model file of style instances, data/reflection-security.json's type)
    ("StyleQuery", "ConditionsSerialize", "any", "BinaryString", false, true),
    // (its cells as a file holds them, which only the engine reads, once: world/terrain_saved.rs)
    ("Terrain", "SmoothGrid", "any", "BinaryString", false, true),
    ("Workspace", "StreamingMinRadius", "number", "int", true, true),
    ("Workspace", "StreamingTargetRadius", "number", "int", true, true),
    ("Workspace", "StreamOutBehavior", "EnumItem", "StreamOutBehavior", true, true),
    ("Workspace", "StreamingIntegrityMode", "EnumItem", "StreamingIntegrityMode", true, true),
    ("Workspace", "PredictiveStreamingMode", "EnumItem", "PredictiveStreamingMode", true, true),
    ("Workspace", "PlayerScriptsUseInputActionSystem", "EnumItem", "RolloutState", true, true),
    ("Players", "BanningEnabled", "boolean", "bool", true, true),
    ("Players", "UseStrafingAnimations", "boolean", "bool", true, true),
    ("StarterPlayer", "CreateDefaultPlayerModule", "boolean", "bool", true, true),
    // (the 0.747 dump listed it with no permits, 0.751's not at all)
    ("StarterGui", "VirtualCursorMode", "EnumItem", "VirtualCursorMode", true, true),
    ("Model", "LevelOfDetail", "EnumItem", "ModelLevelOfDetail", true, true),
    // (SoundService.yaml, its serialization can_load and can_save: what a place file holds of it decides the client's listener,
    // world/default_listener.rs; a game script's read and write stay refused, [`CAPABILITY_PROPERTIES`])
    ("SoundService", "DefaultListenerLocation", "EnumItem", "ListenerLocation", false, true),
    // (the reference's "Internal-only" VideoFrame.MaximumResolution, tagged Hidden; two sim sessions alike, a server's game script: "The
    // current thread cannot read 'MaximumResolution' (lacking capability InternalTest)", and "cannot write" for each VideoSampleSize;
    // r-interface's recording rui-gui-2/video-values/20261219T173650)
    ("VideoFrame", "MaximumResolution", "EnumItem", "VideoSampleSize", true, false),
    // Player members rbx-dom lacks that a game script reads (data/reflection-security.json's types and permits; values and writes
    // measured in Roblox 0.747, a client's and a server's player: tools/parity/probes/player_members.luau), GuiService's
    // CoreGuiNavigationEnabled and VoiceChatInternal's VoiceChatState, which the dump leaves out of a game script's view (their
    // behaviours: services/mod.rs install_gui_and_input)
    ("Player", "User", "User", "User", true, false),
    ("GuiService", "CoreGuiNavigationEnabled", "boolean", "bool", true, false),
    ("VoiceChatInternal", "VoiceChatState", "EnumItem", "VoiceChatState", true, false),
];

/// Of [`PROPERTY_SUPPLEMENT`], the read-only ones (no Write permit: "Unable to assign property VoiceChatState. Property is read
/// only", after the value's cast)
const READ_ONLY_SUPPLEMENT: &[(&str, &str)] = &[
    ("VoiceChatInternal", "VoiceChatState"),
];

/// The classes the Instance properties of a class only rbx-dom describes take ([`PropertyInfo::instance_type`]: rbx-dom names
/// none), as data/reflection-security.json lists them, for properties a game script or plugin can write.
#[doc(hidden)]
pub const INSTANCE_TYPE_SUPPLEMENT: &[(&str, &str, &str)] = &[
    ("Player", "Character", "Model"),
    ("Player", "RespawnLocation", "SpawnLocation"),
    ("Player", "Team", "Team"),
    ("Studio", "Theme", "StudioTheme"),
];

/// Properties a game script may read but not write: (class, name, the capability it lacks). A write raises "The current thread
/// cannot write 'RunContext' (lacking capability PluginOrOpenCloud)" on a playing client and a server (Studio 0.747,
/// tools/parity/probes/loopback/replicated_properties.luau); a plugin's code, r-engine's edit run context, writes it.
/// services::install_refused_writes gives each its setter.
pub const CAPABILITY_WRITES: &[(&str, &str, &str)] = &[("BaseScript", "RunContext", "PluginOrOpenCloud")];

/// Events a game script may read but not connect to: (the declaring class, the event, the capability it lacks). Connect, Once and
/// ConnectParallel raise "The current thread cannot connect 'ErrorDetailed' (lacking capability RobloxScript)" (measured, 0.747, a
/// playing client and a server: tools/parity/probes/events_fired.luau). Some permits in the dump are empty. For a supplemented
/// event like Studio.ThemeChanged, keep the Listen permit from reflection-security.json here too.
pub const CAPABILITY_EVENTS: &[(&str, &str, &str)] = &[
    ("InputContext", "InputActionsChanged", "RobloxScript"),
    ("InputAction", "InputBindingsChanged", "RobloxScript"),
    // (a client's settings menu's: tools/parity/probes/player_scripts_modes.luau)
    ("PlayerScripts", "ComputerCameraMovementModeRegistered", "RobloxScript"),
    ("PlayerScripts", "ComputerMovementModeRegistered", "RobloxScript"),
    ("PlayerScripts", "TouchCameraMovementModeRegistered", "RobloxScript"),
    ("PlayerScripts", "TouchMovementModeRegistered", "RobloxScript"),
    // (a client and a server alike: tools/parity/probes/studio_close_run_service.luau, where Rollback connects)
    ("RunService", "Misprediction", "PluginOrOpenCloud"),
    ("ScriptContext", "ErrorDetailed", "RobloxScript"),
    ("Studio", "ThemeChanged", "Plugin"),
];

// Callbacks the dump leaves out (it lists none for any class): every callback Roblox's API dump lets
// a game script assign (Security None; MaximumADHD's Roblox-Client-Tracker API-Dump.json, read
// 2026-10-24). A script assigns them, the engine keeps the function (`Instance::callbacks`) and
// BindableFunction:Invoke runs it (lua/services.luau); nothing calls the others offline (no server
// invokes a remote, no purchase or chat message arrives).
const CALLBACK_SUPPLEMENT: &[(&str, &[&str])] = &[
    ("BindableFunction", &["OnInvoke"]),
    ("RemoteFunction", &["OnClientInvoke", "OnServerInvoke"]),
    ("MarketplaceService", &["ProcessReceipt"]),
    ("SocialService", &["OnCallInviteInvoked"]),
    ("TextChatService", &["OnBubbleAdded", "OnChatWindowAdded", "OnIncomingMessage"]),
    ("TextChannel", &["OnIncomingMessage", "ShouldDeliverCallback"]),
    ("AdGui", &["OnAdEvent"]),
    ("DataModel", &["OnClose"]),
];

/// The dump as written by the Studio plugin: empty tables may be `[]` or `{}` anywhere.
#[doc(hidden)]
pub fn list(value: Option<&serde_json::Value>) -> &[serde_json::Value] {
    match value {
        Some(serde_json::Value::Array(items)) => items,
        _ => &[],
    }
}

#[doc(hidden)]
pub fn text<'a>(value: Option<&'a serde_json::Value>) -> Option<&'a str> {
    value.and_then(|v| v.as_str())
}

#[doc(hidden)]
pub struct DumpEnumItem {
    #[doc(hidden)]
    pub name: String,
    #[doc(hidden)]
    pub value: f64,
}

#[derive(Deserialize)]
struct FontEnums {
    #[serde(rename = "fromEnum")]
    from_enum: FxHashMap<String, (String, String, String)>,
}

fn engine_type(name: &str) -> EngineType {
    match name {
        "int" | "int32" | "Int32" => EngineType::Integer,
        "int64" | "Int64" => EngineType::Int64,
        "float" => EngineType::Float,
        "ContentId" => EngineType::ContentId,
        _ => EngineType::Other,
    }
}

/// rbx-dom datatype names as Lune reports them (`Datatype`).
fn lune_datatype_name(data_type: &rbx_reflection::DataType) -> Option<String> {
    use rbx_dom_weak::types::VariantType as T;
    Some(match data_type {
        rbx_reflection::DataType::Enum(name) => format!("Enum.{name}"),
        rbx_reflection::DataType::Value(value) => match value {
            T::Attributes => "Attributes",
            T::Axes => "Axes",
            T::BinaryString => "BinaryString",
            T::Bool => "Bool",
            T::BrickColor => "BrickColor",
            T::CFrame => "CFrame",
            T::Color3 => "Color3",
            T::Color3uint8 => "Color3uint8",
            T::ColorSequence => "ColorSequence",
            T::Content => "Content",
            T::ContentId => "ContentId",
            T::Enum => "Enum",
            T::EnumItem => "EnumItem",
            T::Faces => "Faces",
            T::Float32 => "Float32",
            T::Float64 => "Float64",
            T::Font => "Font",
            T::Int32 => "Int32",
            T::Int64 => "Int64",
            T::MaterialColors => "MaterialColors",
            T::NumberRange => "NumberRange",
            T::NumberSequence => "NumberSequence",
            T::PhysicalProperties => "PhysicalProperties",
            T::Ray => "Ray",
            T::Rect => "Rect",
            T::Ref => "Ref",
            T::Region3 => "Region3",
            T::Region3int16 => "Region3int16",
            T::SharedString => "SharedString",
            T::String => "String",
            T::Tags => "Tags",
            T::UDim => "UDim",
            T::UDim2 => "UDim2",
            T::UniqueId => "UniqueId",
            T::Vector2 => "Vector2",
            T::Vector2int16 => "Vector2int16",
            T::Vector3 => "Vector3",
            T::Vector3int16 => "Vector3int16",
            T::OptionalCFrame => "OptionalCFrame",
            T::SecurityCapabilities => "SecurityCapabilities",
            T::NetAssetRef => "NetAssetRef",
            _ => return None,
        }
        .to_string(),
        _ => return None,
    })
}

fn lune_script_type(datatype: &str) -> &str {
    match datatype {
        "Bool" => "boolean",
        "String" | "Content" | "ContentId" | "BinaryString" | "SharedString" => "string",
        "Float32" | "Float64" | "Int32" | "Int64" => "number",
        "Ref" => "Instance",
        "Enum" => "EnumItem",
        other => other,
    }
}

/// Properties the engine stores that the dump gives no class and no script reaches: a MeshPart's
/// hidden InitialSize, which a model file holds (project::plan stores it as any value, so a Clone and
/// a loopback client's copy keep it), an EditableMesh's parts and ApplyMesh set (crate::meshes) and
/// r-object scales a mesh by (the recorder tracks it like a class property); and MaterialService's saved override of
/// each built-in material (`GrassName`: the MaterialVariant every Grass part draws as), which a client draws by.
pub const ENGINE_ONLY: &[&str] = &[
    "InitialSize",
    "AsphaltName",
    "BasaltName",
    "BrickName",
    "CardboardName",
    "CarpetName",
    "CeramicTilesName",
    "ClayRoofTilesName",
    "CobblestoneName",
    "ConcreteName",
    "CorrodedMetalName",
    "CrackedLavaName",
    "DiamondPlateName",
    "FabricName",
    "FoilName",
    "GlacierName",
    "GraniteName",
    "GrassName",
    "GroundName",
    "IceName",
    "LeafyGrassName",
    "LeatherName",
    "LimestoneName",
    "MarbleName",
    "MetalName",
    "MudName",
    "PavementName",
    "PebbleName",
    "PlasterName",
    "PlasticName",
    "RockName",
    "RoofShinglesName",
    "RubberName",
    "SaltName",
    "SandName",
    "SandstoneName",
    "SlateName",
    "SmoothPlasticName",
    "SnowName",
    "WoodName",
    "WoodPlanksName",
];

/// The classes of value objects that keep their Value within limits (services/mod.rs install_constrained_values)
pub fn is_constrained_value(class: &str) -> bool {
    matches!(class, "IntConstrainedValue" | "DoubleConstrainedValue")
}


thread_local! {
    /// How many `Reflection::class_id` lookups this thread ran (for regression tests).
    pub static CLASS_ID_LOOKUPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// A runtime that can materialize a value from a recorded default.
#[doc(hidden)]
pub trait Defaults: Sized {
    type Value;
    fn default_value(database: &Database<Self>, class: ClassId, name: NameId) -> Option<Self::Value>;
    fn parameter_default(database: &Database<Self>, parameter: &ParameterInfo) -> Option<Self::Value>;
}

impl<D: Defaults> Database<D> {
    /// The value a new instance of `class` reads for property `name`.
    #[inline]
    pub fn default_value(&self, class: ClassId, name: NameId) -> Option<D::Value> {
        D::default_value(self, class, name)
    }

    /// The parameter's default when the runtime supports its datatype.
    #[inline]
    pub fn parameter_default(&self, parameter: &ParameterInfo) -> Option<D::Value> {
        D::parameter_default(self, parameter)
    }
}

impl<D> Database<D> {
    /// A number that names this reflection among all the process ever made: what a cache of things derived from a
    /// reflection (class ids, defaults, which directories are services) is keyed by. Its address does not do: a
    /// reflection made after another was dropped may lie where that one lay, and class 12 of one is not class 12 of
    /// the other.
    pub fn unique(&self) -> u64 {
        self.unique.0
    }

    // SAFETY for both views below: repr(C) fixes the order of every field, and the only
    // occurrence of D is a zero-sized, alignment-one PhantomData. No data or drop logic
    // depends on D. Keep the metadata itself independent of the runtime.
    #[doc(hidden)]
    #[inline]
    pub fn metadata(&self) -> &Reflection {
        unsafe { &*std::ptr::from_ref(self).cast::<Reflection>() }
    }

    /// The compiled-in database (crate::data), loaded once per process.
    pub fn shared() -> Result<Arc<Self>, String> {
        static SHARED: OnceLock<Result<Arc<Reflection>, String>> = OnceLock::new();
        let data = SHARED.get_or_init(|| Reflection::load().map(Arc::new)).clone()?;
        // SAFETY: identical layout as above. Transfer exactly the reference into_raw produced.
        Ok(unsafe { Arc::from_raw(Arc::into_raw(data).cast::<Self>()) })
    }

    fn from_metadata(data: Reflection) -> Self {
        let Reflection {
            version, classes, properties, class_ids, names, name_ids, enums, enum_items, enum_ids, font_enum_faces,
            child_added_alias, changed_alias, members, member_source, known_names, restrictions, well_known, primary_part, unique,
            defaults: _,
        } = data;
        Self {
            version, classes, properties, class_ids, names, name_ids, enums, enum_items, enum_ids, font_enum_faces,
            child_added_alias, changed_alias, members, member_source, known_names, restrictions, well_known, primary_part, unique,
            defaults: std::marker::PhantomData,
        }
    }

    /// The compiled-in database: Studio's dump and the Enum.Font faces of `data/`.
    pub fn load() -> Result<Self, String> {
        Reflection::load_compiled().map(Self::from_metadata)
    }

    /// Read a ReflectionService dump and build the member index immediately.
    #[inline(never)]
    pub fn from_dump(bytes: &[u8], font_enums: Option<&[u8]>) -> Result<Self, String> {
        let reflection = Reflection::read_dump(bytes, font_enums)?;
        let _ = reflection.members.set(members::Members::build(&reflection, bytes));
        Ok(Self::from_metadata(reflection))
    }
}

impl Reflection {
    /// The compiled-in database: Studio's dump and the Enum.Font faces of `data/`.
    fn load_compiled() -> Result<Reflection, String> {
        let mut reflection = Self::read_dump(crate::data::REFLECTION, Some(crate::data::FONT_ENUMS))?;
        // (its methods', events' and callbacks' info is built from the dump on first use: the engine reads none of it)
        reflection.member_source = DumpSource(Some(crate::data::REFLECTION));
        // Names the engine stores that no script reaches (interned last, so every other id stays)
        for &name in ENGINE_ONLY {
            if reflection.name_id(name).is_none() {
                reflection.intern(name);
            }
        }
        // (the capability-gated properties' names, interned after those too: every other id stays)
        reflection.load_restrictions();
        Ok(reflection)
    }

    /// [`CAPABILITY_PROPERTIES`] by declaring class, for the classes the database has.
    #[inline(never)]
    fn load_restrictions(&mut self) {
        use crate::services::reflection_data::caps_of;
        self.restrictions.reserve(CAPABILITY_PROPERTIES.len());
        for &(class, name, read, write, named) in CAPABILITY_PROPERTIES {
            let Some(class) = self.class_id(class) else { continue };
            let name = match self.name_id(name) {
                Some(id) => id,
                None => self.intern(name),
            };
            self.restrictions.insert((class, name), Restriction { read: read.map(caps_of), write: write.map(caps_of), named });
        }
    }
}

impl<D> Database<D> {
    /// What property `name` of `class` (or of a class it derives from) needs to be read and written ([`CAPABILITY_PROPERTIES`]); None
    /// for a property whose permits need nothing a game script lacks, and for any other name.
    pub fn restriction(&self, class: ClassId, name: NameId) -> Option<Restriction> {
        if self.restrictions.is_empty() {
            return None;
        }
        let mut current = Some(class);
        while let Some(id) = current {
            if let Some(restriction) = self.restrictions.get(&(id, name)) {
                return Some(*restriction);
            }
            current = self.classes[id as usize].superclass;
        }
        None
    }
}

impl Reflection {
    #[inline(never)]
    fn read_dump(bytes: &[u8], font_enums: Option<&[u8]>) -> Result<Reflection, String> {
        // Parse the JSON dump and decode rbx-dom's bundled MessagePack database concurrently on a
        // scoped OS thread rather than rayon: `Reflection::shared()` runs inside a `OnceLock`,
        // where a rayon work-stealing wait could re-enter `Reflection::shared()` and deadlock.
        // The dump's names, enums and classes are built on this thread meanwhile too: the database
        // is first read by the supplement, after them, so its decode (the longer of the two) is
        // waited for only then.
        let (built, rbx_db) = std::thread::scope(|scope| {
            let rbx_thread = std::thread::Builder::new()
                .name("r-engine-rbx-db".into())
                .spawn_scoped(scope, rbx_reflection_database::get)
                .ok();
            let built = (|| {
                let timer = crate::timing::start("reflection: parse the dump");
                let dump = serde_json::from_slice::<members::DumpLoad>(bytes)
                    .map_err(|error| format!("parsing reflection.json: {error}"))?;
                timer.stop();
                let timer = crate::timing::start("reflection: names, enums, classes");
                let mut reflection = Reflection {
                    names: Vec::with_capacity(6144),
                    name_ids: FxHashMap::with_capacity_and_hasher(6144, Default::default()),
                    classes: Vec::with_capacity(1024),
                    class_ids: FxHashMap::with_capacity_and_hasher(1024, Default::default()),
                    properties: Vec::with_capacity(8192),
                    enums: Vec::with_capacity(700),
                    enum_ids: FxHashMap::with_capacity_and_hasher(700, Default::default()),
                    enum_items: Vec::with_capacity(16384),
                    ..Reflection::default()
                };
                for name in KNOWN_NAMES {
                    reflection.intern(name);
                }
                // (services port) Behaviour members the dump does not list: the Luau runtime finds
                // behaviours by string, so they need a name id to be registered and found here
                for name in BEHAVIOR_METHODS.iter().flat_map(|(_, names)| names.iter()) {
                    reflection.intern(name);
                }
                reflection.version = dump.version.unwrap_or_default();

                reflection.load_dump_enums(dump.enums);
                let superclass_names = reflection.load_dump_classes(dump.classes);
                timer.stop();
                Ok::<_, String>((reflection, superclass_names))
            })();
            let timer = crate::timing::start("reflection: rbx-dom's database (the wait for its decode)");
            let rbx_db = match rbx_thread {
                Some(handle) => handle.join().unwrap_or_else(|_| rbx_reflection_database::get()),
                None => rbx_reflection_database::get(),
            };
            timer.stop();
            (built, rbx_db)
        });
        let (mut reflection, mut superclass_names) = built?;

        let timer = crate::timing::start("reflection: rbx-dom supplement, aliases");
        // (before rbx-dom's defaults join the dump's, which some of these replace)
        let defaults = reflection.supplemented_defaults();
        // rbx-dom supplement (LoadLuneSupplement)
        if let Ok(database) = rbx_db {
            reflection.load_lune_supplement(database, &mut superclass_names);
        }
        reflection.apply_supplements(&superclass_names, defaults);
        reflection.link_aliases();
        timer.stop();
        reflection.well_known = KClass::ALL.iter().map(|class| reflection.class_id(class.name())).collect();
        reflection.primary_part = reflection.name_id("PrimaryPart");
        reflection.compute_hot_flags();

        if let Some(bytes) = font_enums {
            let fonts = serde_json::from_slice::<FontEnums>(bytes).map_err(|error| format!("parsing font-enums.json: {error}"))?;
            reflection.font_enum_faces = fonts
                .from_enum
                .into_iter()
                .map(|(name, (family, weight, style))| {
                    (name.into(), (family.into(), weight.into(), style.into()))
                })
                .collect();
        }
        Ok(reflection)
    }

    #[inline(never)]
    fn load_dump_enums(&mut self, enums: Vec<members::DumpEnum>) {
        for entry in enums {
            self.define_enum(&entry.name, &entry.items);
        }
        for (enum_name, aliases) in ITEM_ALIASES {
            if let Some(&id) = self.enum_ids.get(*enum_name) {
                let info = &mut self.enums[id as usize];
                for (alias, target) in *aliases {
                    if !info.by_name.contains_key(*alias) {
                        if let Some(&item) = info.by_name.get(*target) {
                            info.by_name.insert((*alias).into(), item);
                        }
                    }
                }
            }
        }
    }

    #[inline(never)]
    fn load_dump_classes(&mut self, classes: Vec<members::DumpClass>) -> Vec<Option<String>> {
        use rbx_dom_weak::types as dom;
        let font_weight = |name: &str| match name {
            "Thin" => Some(dom::FontWeight::Thin),
            "ExtraLight" => Some(dom::FontWeight::ExtraLight),
            "Light" => Some(dom::FontWeight::Light),
            "Regular" => Some(dom::FontWeight::Regular),
            "Medium" => Some(dom::FontWeight::Medium),
            "SemiBold" => Some(dom::FontWeight::SemiBold),
            "Bold" => Some(dom::FontWeight::Bold),
            "ExtraBold" => Some(dom::FontWeight::ExtraBold),
            "Heavy" => Some(dom::FontWeight::Heavy),
            _ => None,
        };
        let font_style = |name: &str| match name {
            "Normal" => Some(dom::FontStyle::Normal),
            "Italic" => Some(dom::FontStyle::Italic),
            _ => None,
        };
        // Studio dump classes
        let mut superclass_names: Vec<Option<String>> = Vec::with_capacity(classes.len() + 64);
        for entry in classes {
            let Some(class_name) = entry.name else { continue };
            let id = self.new_class(&class_name);
            superclass_names.push(entry.superclass.filter(|name| !name.is_empty()));
            let mut own_properties = Vec::with_capacity(entry.properties.len());
            for property in entry.properties {
                let script_name = property.script.as_deref().unwrap_or("any");
                let engine_name = property.engine.as_deref().unwrap_or("");
                let index = self.add_property(
                    &property.name,
                    script_name,
                    engine_name,
                    property.enum_name.as_deref(),
                    property.read_only,
                    property.scriptable,
                    property.serialized,
                    id,
                    MemberOrigin::Dump,
                );
                let info = &mut self.properties[index as usize];
                info.instance_type = property.instance_type.map(String::into_boxed_str);
                info.display = property.display;
                info.permits = property.permits;
                own_properties.push(index);
            }
            let own_events: Vec<NameId> = entry.events.iter().map(|name| self.intern(name)).collect();
            let own_methods: Vec<NameId> = entry.methods.iter().map(|name| self.intern(name)).collect();
            let own_callbacks: Vec<NameId> = entry.callbacks.iter().map(|name| self.intern(name)).collect();
            let raw_defaults = entry.defaults.map(|entries| {
                let mut map = FxHashMap::with_capacity_and_hasher(entries.len(), Default::default());
                for (name, value) in entries {
                    let key = self.intern(&name);
                    match value {
                        members::ParsedDefault::Dom(variant) => {
                            map.insert(key, RawDefault::Dom(variant));
                        }
                        members::ParsedDefault::EnumItem(enum_name, item_name) => {
                            if let Some(item) = self.enum_item(&enum_name, &item_name) {
                                map.insert(key, RawDefault::EnumItem(item));
                            } else {
                                map.insert(
                                    key,
                                    RawDefault::Json(serde_json::json!({ "$t": "EnumItem", "e": enum_name, "n": item_name })),
                                );
                            }
                        }
                        members::ParsedDefault::Font(family, weight, style) => {
                            if self.enum_item("FontWeight", &weight).is_some()
                                && self.enum_item("FontStyle", &style).is_some()
                                && let (Some(w), Some(s)) = (font_weight(&weight), font_style(&style))
                            {
                                map.insert(key, RawDefault::Dom(Variant::Font(dom::Font::new(&family, w, s))));
                            } else {
                                map.insert(
                                    key,
                                    RawDefault::Json(serde_json::json!({ "$t": "Font", "v": [family, weight, style] })),
                                );
                            }
                        }
                        members::ParsedDefault::None => {
                            map.insert(key, RawDefault::None);
                        }
                    }
                }
                map
            });
            let class = &mut self.classes[id as usize];
            class.reflected = true;
            class.serialized = entry.serialized;
            class.display = entry.display;
            class.permits = entry.permits.permits;
            class.creatable = entry.permits.has_new;
            class.service = entry.permits.has_get_service;
            class.own_properties = own_properties;
            class.own_events = own_events;
            class.own_methods = own_methods;
            class.own_callbacks = own_callbacks;
            class.raw_defaults = raw_defaults;
        }
        superclass_names
    }

    /// The rows of [`default_supplement`] and [`ENUM_DEFAULT_SUPPLEMENT`] the classes loaded so far, the dump's, give no default for.
    fn supplemented_defaults(&self) -> SupplementedDefaults {
        let given = |class: &str, name: &str| {
            let defaults = self.class_ids.get(class).and_then(|&id| self.classes[id as usize].raw_defaults.as_ref());
            defaults.zip(self.name_id(name)).is_some_and(|(defaults, name)| defaults.contains_key(&name))
        };
        SupplementedDefaults {
            values: default_supplement().into_iter().filter(|(class, name, _)| !given(class, name)).collect(),
            enums: ENUM_DEFAULT_SUPPLEMENT.iter().filter(|(class, name, ..)| !given(class, name)).collect(),
        }
    }

    #[inline(never)]
    fn apply_supplements(&mut self, superclass_names: &[Option<String>], defaults: SupplementedDefaults) {
        for (class, name, script_type, engine_type, scriptable, serialized) in PROPERTY_SUPPLEMENT {
            if let Some(&id) = self.class_ids.get(*class) {
                let known = self.classes[id as usize].own_properties.iter().any(|&index| self.names[self.properties[index as usize].name as usize].as_ref() == *name);
                if !known {
                    // an enum property names its enum where the others name their engine type
                    let (engine_type, enum_name) = if *script_type == "EnumItem" { ("Enum", Some(*engine_type)) } else { (*engine_type, None) };
                    let read_only = READ_ONLY_SUPPLEMENT.contains(&(*class, *name));
                    let index = self.add_property(name, script_type, engine_type, enum_name, read_only, *scriptable, *serialized, id, MemberOrigin::Engine);
                    self.classes[id as usize].own_properties.push(index);
                }
            }
        }
        for (class, events) in EVENT_SUPPLEMENT {
            if let Some(&id) = self.class_ids.get(*class) {
                for event in *events {
                    let name = self.intern(event);
                    let own = &mut self.classes[id as usize].own_events;
                    if !own.contains(&name) {
                        own.push(name);
                    }
                }
            }
        }
        for (class, methods) in METHOD_SUPPLEMENT {
            if let Some(&id) = self.class_ids.get(*class) {
                for method in *methods {
                    let name = self.intern(method);
                    let own = &mut self.classes[id as usize].own_methods;
                    if !own.contains(&name) {
                        own.push(name);
                    }
                }
            }
        }

        for (class, callbacks) in CALLBACK_SUPPLEMENT {
            if let Some(&id) = self.class_ids.get(*class) {
                for callback in *callbacks {
                    let name = self.intern(callback);
                    let own = &mut self.classes[id as usize].own_callbacks;
                    if !own.contains(&name) {
                        own.push(name);
                    }
                }
            }
        }
        for (class, name, value) in defaults.values {
            if let Some(&id) = self.class_ids.get(class) {
                let name = self.intern(name);
                self.classes[id as usize].raw_defaults.get_or_insert_with(FxHashMap::default).insert(name, RawDefault::Dom(value));
            }
        }
        // (Roblox's documentation beats the dump here: [`DOCUMENTED_DEFAULTS`])
        for &(class, name, enum_name, item_name) in defaults.enums.into_iter().chain(DOCUMENTED_DEFAULTS) {
            let Some(&id) = self.class_ids.get(class) else {
                continue;
            };
            let Some(item) = self.enum_item(enum_name, item_name) else { continue };
            let name = self.intern(name);
            self.classes[id as usize].raw_defaults.get_or_insert_with(FxHashMap::default).insert(name, RawDefault::EnumItem(item));
        }
        for &(class, name, instance_type) in INSTANCE_TYPE_SUPPLEMENT {
            let own = self.class_ids.get(class).map_or(&[][..], |&id| &self.classes[id as usize].own_properties);
            if let Some(&index) = own.iter().find(|&&index| &*self.names[self.properties[index as usize].name as usize] == name) {
                self.properties[index as usize].instance_type.get_or_insert_with(|| instance_type.into());
            }
        }
        for property in &mut self.properties {
            property.instance_class = property.instance_type.as_deref().filter(|&class| class != "Instance").and_then(|class| self.class_ids.get(class).copied());
        }

        for (index, superclass) in superclass_names.iter().enumerate() {
            self.classes[index].superclass =
                superclass.as_ref().and_then(|name| self.class_ids.get(name.as_str()).copied());
        }
        let count = self.classes.len();
        let mut resolved = vec![false; count];
        for id in 0..count {
            self.resolve(id as ClassId, &mut resolved);
        }
        // ReflectedClass.Subclasses names every class whose superclass it is, the ones a script cannot get included (measured in
        // a playing client, Studio 0.744: BasePlayerGui's are CoreGui, PlayerGui and StarterGui, and GetClass("CoreGui") is nil)
        let mut subclasses: Vec<Vec<ClassId>> = vec![Vec::new(); count];
        for class in &self.classes {
            if let Some(superclass) = class.superclass {
                subclasses[superclass as usize].push(class.id);
            }
        }
        for (id, mut list) in subclasses.into_iter().enumerate() {
            crate::sort::by(&mut list, |&a, &b| self.classes[a as usize].name.cmp(&self.classes[b as usize].name));
            self.classes[id].subclasses = list.into_boxed_slice();
        }
        let unsaved: Vec<(ClassId, Vec<NameId>)> = crate::instance::UNSAVED
            .iter()
            .filter_map(|(owner, names)| Some((self.class_id(owner)?, names.iter().filter_map(|name| self.name_id(name)).collect())))
            .collect();
        for class in &mut self.classes {
            class.uncopied = crate::instance::UNCOPIED.contains(&&*class.name);
            class.unsaved = unsaved.iter().filter(|(owner, _)| class.is_a(*owner)).flat_map(|(_, names)| names).copied().collect();
            class.parent_lock = if CLASS_LOCKED.contains(&&*class.name) {
                ParentLock::Class
            } else if class.service && !INSTANCE_LOCKED_SERVICES.contains(&&*class.name) {
                ParentLock::Service
            } else {
                ParentLock::Instance
            };
        }
    }

    #[inline(never)]
    fn define_enum(&mut self, name: &str, items: &[DumpEnumItem]) {
        let id = match self.enum_ids.get(name) {
            Some(&id) => id,
            None => {
                let id = self.enums.len() as EnumId;
                self.enums.push(EnumInfo {
                    id,
                    name: name.into(),
                    items: Vec::with_capacity(items.len()),
                    by_name: FxHashMap::with_capacity_and_hasher(items.len(), Default::default()),
                    by_value: FxHashMap::with_capacity_and_hasher(items.len(), Default::default()),
                });
                self.enum_ids.insert(name.into(), id);
                id
            }
        };
        for item in items {
            if self.enums[id as usize].by_name.contains_key(item.name.as_str()) {
                continue;
            }
            let item_id = self.enum_items.len() as EnumItemId;
            self.enum_items.push(EnumItemInfo {
                id: item_id,
                name: item.name.as_str().into(),
                value: item.value,
                enum_type: id,
            });
            let info = &mut self.enums[id as usize];
            info.items.push(item_id);
            info.by_name.insert(item.name.as_str().into(), item_id);
            if item.value.fract() == 0.0 {
                info.by_value.entry(item.value as i64).or_insert(item_id);
            }
        }
    }

    #[inline(never)]
    fn new_class(&mut self, name: &str) -> ClassId {
        let id = self.classes.len() as ClassId;
        self.classes.push(ClassInfo {
            id,
            name: name.into(),
            superclass: None,
            creatable: false,
            service: false,
            not_replicated: false,
            parent_lock: ParentLock::Instance,
            uncopied: false,
            unsaved: Box::new([]),
            flags: 0,
            parent_rule: 0,
            ancestors: Box::new([]),
            properties: FxHashMap::default(),
            events: FxHashSet::default(),
            methods: FxHashSet::default(),
            callbacks: FxHashSet::default(),
            raw_defaults: None,
            reflected: false,
            serialized: false,
            display: Box::new([]),
            permits: Permits::default(),
            subclasses: Box::new([]),
            property_aliases: FxHashMap::default(),
            method_aliases: FxHashMap::default(),
            own_properties: Vec::new(),
            own_events: Vec::new(),
            own_methods: Vec::new(),
            own_callbacks: Vec::new(),
        });
        self.class_ids.insert(name.into(), id);
        id
    }

    /// Links the dump's own deprecated lower-case members to the members they stand for: a lower-case-first property a
    /// script can read whose name with the first letter upper-cased is a property of the class too (brickColor, maxHealth,
    /// archivable, workspace), and such a method (getService, getChildren, takeDamage), plus the methods named otherwise:
    /// Instance's `children` and two of Players' (the dump's DeprecationMessage names each one's twin). A client treats
    /// each as the member itself: an alias property reads and writes the other's value and its Changed names the other; an
    /// alias method does the other's work through a function of its own (measured in a playing client,
    /// tools/parity/probes/aliases.luau), the work of the member its own class declares ([`Self::alias_lookup_class`]). Events keep signals of their own (lua/instance.rs fires them).
    #[inline(never)]
    fn link_aliases(&mut self) {
        const NAMED_OTHERWISE: &[(&str, &str, &str)] =
            &[("Instance", "children", "GetChildren"), ("Players", "players", "GetPlayers"), ("Players", "playerFromCharacter", "GetPlayerFromCharacter")];
        // Precompute the upper-first twin of every interned member name once (avoids per-class format! allocations).
        let upper_twin: Vec<Option<NameId>> = self
            .names
            .iter()
            .map(|text| self.upper_first_id(text.as_bytes()))
            .collect();
        let named_otherwise: Vec<(ClassId, NameId, NameId)> = NAMED_OTHERWISE
            .iter()
            .filter_map(|&(class_name, alias, twin)| {
                Some((*self.class_ids.get(class_name)?, *self.name_ids.get(alias)?, *self.name_ids.get(twin)?))
            })
            .collect();
        for id in 0..self.classes.len() {
            let class = &self.classes[id];
            let mut properties = FxHashMap::default();
            for (&name, &index) in &class.properties {
                if let Some(twin) = upper_twin[name as usize]
                    && self.properties[index as usize].scriptable
                    && class.properties.get(&twin).is_some_and(|&other| self.properties[other as usize].scriptable)
                {
                    properties.insert(name, twin);
                }
            }
            let mut methods = FxHashMap::default();
            for &name in &class.methods {
                if let Some(twin) = upper_twin[name as usize].filter(|twin| class.methods.contains(twin)) {
                    methods.insert(name, (twin, self.alias_lookup_class(id as ClassId, name, twin)));
                }
            }
            for &(owner, alias, twin) in &named_otherwise {
                if class.is_a(owner) && class.methods.contains(&alias) {
                    methods.insert(alias, (twin, self.alias_lookup_class(id as ClassId, alias, twin)));
                }
            }
            // (the Value of an IntConstrainedValue and a DoubleConstrainedValue has a second name, ConstrainedValue: one value,
            // whose Changed names Value: tools/parity/probes/constrained_values.luau)
            if is_constrained_value(&class.name)
                && let (Some(&constrained), Some(&value)) = (self.name_ids.get("ConstrainedValue"), self.name_ids.get("Value"))
            {
                properties.insert(constrained, value);
            }
            let class = &mut self.classes[id];
            class.property_aliases = properties;
            class.method_aliases = methods;
        }
        self.child_added_alias = self.name_ids.get("childAdded").copied();
        self.changed_alias = self.name_ids.get("changed").copied();
    }
}

impl<D> Database<D> {
    /// The property a deprecated lower-case property of `class` is ([`Self::link_aliases`]): `brickColor` -> BrickColor; a constrained
    /// value's `ConstrainedValue` -> Value.
    #[inline]
    pub fn property_alias(&self, class: ClassId, name: NameId) -> Option<NameId> {
        let aliases = &self.classes[class as usize].property_aliases;
        if aliases.is_empty() { None } else { aliases.get(&name).copied() }
    }

    /// The method whose work a deprecated lower-case method of `class` does ([`Self::link_aliases`]): `getService` -> GetService,
    /// with the class its behaviour is looked up from ([`Self::alias_lookup_class`]).
    #[inline]
    pub fn method_alias(&self, class: ClassId, name: NameId) -> Option<(NameId, ClassId)> {
        let aliases = &self.classes[class as usize].method_aliases;
        if aliases.is_empty() { None } else { aliases.get(&name).copied() }
    }
}

impl Reflection {
    /// The class a deprecated lower-case method `alias` of `class` finds the behaviour of its `twin` from: `class` itself, but
    /// where a class below the one that declares the alias declares a member of the twin's name of its own, the declaring
    /// class, whose member the alias stands for. The Workspace's `breakJoints` and `makeJoints` are Model's: a playing client
    /// and its server (Studio 0.748) read the same function on the Workspace as on a Model and run it with no capability
    /// check (`workspace:breakJoints()` returns, a Model's welds break), where the Workspace's own BreakJoints and MakeJoints,
    /// which take a part list, lack Plugin. Selection's `remove` is Instance's in the same way (the Parent lock's error where
    /// its own Remove lacks Plugin).
    fn alias_lookup_class(&self, class: ClassId, alias: NameId, twin: NameId) -> ClassId {
        let owner = self.declaring_class(class, alias);
        if self.declaring_class(class, twin) == self.declaring_class(owner, twin) { class } else { owner }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn add_property(
        &mut self,
        name: &str,
        script_type: &str,
        engine_type_name: &str,
        enum_name: Option<&str>,
        read_only: bool,
        scriptable: bool,
        serialized: bool,
        owner: ClassId,
        origin: MemberOrigin,
    ) -> u32 {
        let owner_name = &self.classes[owner as usize].name;
        let limits = Limits::of(owner_name, name);
        let refuses = match engine_type_name {
            "float" | "double" | "NumberRange" | "Vector3" => Refuses::of(owner_name, name),
            // (up to 10 is taken, and any below 0)
            "int" if (&**owner_name, name) == ("HandleAdornment", "ZIndex") => Refuses::MoreThan(10.0),
            _ => Refuses::Nothing,
        };
        let name = self.intern(name);
        let index = self.properties.len() as u32;
        self.properties.push(PropertyInfo {
            limits,
            refuses,
            name,
            script_type: ScriptType::parse(script_type),
            script_type_name: script_type.into(),
            engine_type: engine_type(engine_type_name),
            engine_type_name: engine_type_name.into(),
            enum_name: enum_name.map(Into::into),
            enum_type: enum_name.and_then(|name| self.enum_ids.get(name).copied()),
            read_only,
            scriptable,
            serialized,
            owner,
            instance_type: None,
            instance_class: None,
            display: Box::new([]),
            permits: Permits::default(),
            origin,
        });
        index
    }

    #[inline(never)]
    fn load_lune_supplement(&mut self, database: &rbx_reflection::ReflectionDatabase, superclass_names: &mut Vec<Option<String>>) {
        // (not those database 700 did not describe, NEWER_CLASSES)
        let mut names: Vec<&str> = database.classes.keys().map(|name| name.as_ref()).filter(|&name| takes_dom_class(name)).collect();
        // rbx-dom's map order is arbitrary; sort so class ids are stable across processes
        crate::sort::ord(&mut names);
        for name in names {
            let descriptor = &database.classes[name];
            let (id, is_new) = match self.class_ids.get(name) {
                Some(&id) => (id, false),
                None => {
                    let id = self.new_class(name);
                    superclass_names.push(descriptor.superclass.as_ref().map(|s| s.to_string()));
                    let tags = &descriptor.tags;
                    let service = tags.contains(&rbx_reflection::ClassTag::Service);
                    let class = &mut self.classes[id as usize];
                    class.service = service;
                    class.creatable =
                        !tags.contains(&rbx_reflection::ClassTag::NotCreatable) && !service;
                    (id, true)
                }
            };
            self.classes[id as usize].not_replicated = descriptor.tags.contains(&rbx_reflection::ClassTag::NotReplicated);

            if is_new {
                let mut properties: Vec<_> = descriptor.properties.iter().collect();
                crate::sort::by(&mut properties, |a, b| a.0.cmp(b.0));
                for (property_name, property) in properties {
                    let Some(datatype) = lune_datatype_name(&property.data_type) else {
                        continue;
                    };
                    let read_only = property.tags.contains(&rbx_reflection::PropertyTag::ReadOnly);
                    let scriptable = !matches!(property.scriptability, rbx_reflection::Scriptability::None);
                    // an enum property keeps its enum (its items coerce, and its zero default is
                    // the enum's first item, as the dump's classes have)
                    let enum_name = match &property.data_type {
                        rbx_reflection::DataType::Enum(name) => Some(*name),
                        _ => None,
                    };
                    let script_type = if enum_name.is_some() { "EnumItem" } else { lune_script_type(&datatype) };
                    let index = self.add_property(
                        property_name,
                        script_type,
                        &datatype,
                        enum_name,
                        read_only,
                        scriptable,
                        true,
                        id,
                        MemberOrigin::RbxDom,
                    );
                    self.classes[id as usize].own_properties.push(index);
                }
            }

            if is_new || self.classes[id as usize].raw_defaults.is_none() {
                let mut defaults = FxHashMap::default();
                // (sorted, as the classes: a name the dump lacks gets its id here, and a cached plan keeps ids (project/plan))
                let mut given: Vec<_> = descriptor.default_properties.iter().collect();
                crate::sort::by(&mut given, |a, b| a.0.cmp(b.0));
                for (property_name, value) in given {
                    let raw = match value {
                        Variant::Enum(item) => {
                            // Lune: the enum named by the class's own property descriptor
                            let enum_name = descriptor
                                .properties
                                .get(property_name)
                                .and_then(|property| match &property.data_type {
                                    rbx_reflection::DataType::Enum(name) => Some(*name),
                                    _ => None,
                                });
                            let Some(item) = enum_name.and_then(|enum_name| {
                                let descriptor = database.enums.get(enum_name)?;
                                let (item_name, _) = descriptor
                                    .items
                                    .iter()
                                    .find(|(_, value)| **value == item.to_u32())?;
                                self.enum_item(enum_name, item_name)
                            }) else {
                                continue;
                            };
                            RawDefault::EnumItem(item)
                        }
                        other => RawDefault::Dom(other.clone()),
                    };
                    defaults.insert(self.intern(property_name), raw);
                }
                self.classes[id as usize].raw_defaults = Some(defaults);
            }
        }
        for &name in TOOL_SERVICES {
            if !self.class_ids.contains_key(name) {
                let id = self.new_class(name);
                superclass_names.push(Some("Instance".to_string()));
                self.classes[id as usize].service = true;
            }
        }
    }

    #[inline(never)]
    fn resolve(&mut self, id: ClassId, resolved: &mut Vec<bool>) {
        if resolved[id as usize] {
            return;
        }
        resolved[id as usize] = true;
        let words = self.classes.len().div_ceil(64);
        let mut ancestors = vec![0u64; words];
        let mut properties = FxHashMap::default();
        let mut events = FxHashSet::default();
        let mut methods = FxHashSet::default();
        let mut callbacks = FxHashSet::default();
        if let Some(superclass) = self.classes[id as usize].superclass {
            self.resolve(superclass, resolved);
            let parent = &self.classes[superclass as usize];
            let own = &self.classes[id as usize];
            ancestors.copy_from_slice(&parent.ancestors);
            if own.own_properties.is_empty() {
                properties = parent.properties.clone();
            } else {
                properties.reserve(parent.properties.len() + own.own_properties.len());
                properties.extend(parent.properties.iter().map(|(&k, &v)| (k, v)));
            }
            if own.own_events.is_empty() {
                events = parent.events.clone();
            } else {
                events.reserve(parent.events.len() + own.own_events.len());
                events.extend(parent.events.iter().copied());
            }
            if own.own_methods.is_empty() {
                methods = parent.methods.clone();
            } else {
                methods.reserve(parent.methods.len() + own.own_methods.len());
                methods.extend(parent.methods.iter().copied());
            }
            if own.own_callbacks.is_empty() {
                callbacks = parent.callbacks.clone();
            } else {
                callbacks.reserve(parent.callbacks.len() + own.own_callbacks.len());
                callbacks.extend(parent.callbacks.iter().copied());
            }
        }
        ancestors[(id / 64) as usize] |= 1u64 << (id % 64);
        let class = &mut self.classes[id as usize];
        for &index in &class.own_properties {
            properties.insert(self.properties[index as usize].name, index);
        }
        events.extend(class.own_events.iter().copied());
        methods.extend(class.own_methods.iter().copied());
        callbacks.extend(class.own_callbacks.iter().copied());
        class.ancestors = ancestors.into_boxed_slice();
        class.properties = properties;
        class.events = events;
        class.methods = methods;
        class.callbacks = callbacks;
    }

    fn compute_hot_flags(&mut self) {
        let cid = |name: &str| self.class_id(name);
        let base_part = cid("BasePart");
        let attachment = cid("Attachment");
        let gui_object = cid("GuiObject");
        let layer_collector = cid("LayerCollector");
        let ui_component = cid("UIComponent");
        let joint = cid("JointInstance");
        let motor6d = cid("Motor6D");
        let bone = cid("Bone");
        let value_base = cid("ValueBase");
        let generic_settings = cid("GenericSettings");
        let model = cid("Model");
        let world_model = cid("WorldModel");
        let truss_part = cid("TrussPart");
        let tool = cid("Tool");
        let effects: [Option<ClassId>; 8] = [
            cid("ParticleEmitter"), cid("Beam"), cid("Trail"), cid("Light"),
            cid("Highlight"), cid("Fire"), cid("Smoke"), cid("Sparkles"),
        ];
        let toggles: [Option<ClassId>; 3] = [cid("ParticleEmitter"), cid("Beam"), cid("Trail")];
        let text_channel_children: [Option<ClassId>; 6] = [
            cid("Script"), cid("LocalScript"), cid("ModuleScript"),
            cid("UICorner"), cid("UIAspectRatioConstraint"), cid("UISizeConstraint"),
        ];
        for class in &mut self.classes {
            let is = |target: Option<ClassId>| target.is_some_and(|id| class.is_a(id));
            let mut flags = 0u32;
            if is(base_part) { flags |= class_flags::BASE_PART; }
            if &*class.name == "Camera" { flags |= class_flags::CAMERA; }
            if &*class.name == "ControllerManager" { flags |= class_flags::CONTROLLER_MANAGER; }
            if is(attachment) { flags |= class_flags::ATTACHMENT; }
            if is(gui_object) { flags |= class_flags::GUI_OBJECT; }
            if matches!(&*class.name, "TextLabel" | "TextButton" | "TextBox") { flags |= class_flags::TEXT_OBJECT; }
            if is(ui_component) { flags |= class_flags::UI_COMPONENT; }
            if effects.iter().any(|&t| is(t)) { flags |= class_flags::EFFECT; }
            if toggles.iter().any(|&t| is(t)) { flags |= class_flags::TOGGLE_EFFECT; }
            if is(joint) { flags |= class_flags::JOINT; }
            if is(motor6d) || is(bone) { flags |= class_flags::TRANSFORM; }
            if &*class.name == "AnimationTrack" { flags |= class_flags::ANIMATION_TRACK; }
            if &*class.name == "FloatCurve" { flags |= class_flags::FLOAT_CURVE; }
            if is(value_base) { flags |= class_flags::VALUE_BASE; }
            if is(generic_settings) { flags |= class_flags::SETTINGS_ROOT; }
            if is(model) && !is(world_model) { flags |= class_flags::MODEL_NOT_WORLD; }
            if is(truss_part) { flags |= class_flags::TRUSS_PART; }
            if is(layer_collector) { flags |= class_flags::LAYER_COLLECTOR; }
            if is(tool) { flags |= class_flags::TOOL; }
            if matches!(&*class.name, "PlayerGui" | "Workspace") { flags |= class_flags::TEXT_ROOT; }

            let mut rule = match &*class.name {
                "AdPortal" => parent_rules::AD_PORTAL,
                "Animator" => parent_rules::ANIMATOR,
                "Bone" => parent_rules::BONE,
                "WrapLayer" | "WrapTarget" => parent_rules::BASE_WRAP,
                "SurfaceAppearance" => parent_rules::SURFACE_APPEARANCE,
                _ => 0,
            };
            if &*class.name == "TextChannelWindow" {
                rule |= parent_rules::TEXT_CHANNEL_WINDOW;
            }
            if text_channel_children.iter().any(|&t| is(t)) {
                rule |= parent_rules::TEXT_CHANNEL_CHILD;
            }
            class.flags = flags;
            class.parent_rule = rule;
        }
    }

    /// Interns a member name (only during load; lookups use [`Self::name_id`]).
    fn intern(&mut self, name: &str) -> NameId {
        if let Some(&id) = self.name_ids.get(name) {
            return id;
        }
        let id = self.names.len() as NameId;
        self.names.push(name.into());
        self.name_ids.insert(name.into(), id);
        id
    }
}

impl<D> Database<D> {
    /// The id of a member name, if any class knows it.
    #[inline]
    pub fn name_id(&self, name: &str) -> Option<NameId> {
        self.name_ids.get(name).copied()
    }

    #[inline]
    pub fn name_id_bytes(&self, name: &[u8]) -> Option<NameId> {
        std::str::from_utf8(name).ok().and_then(|name| self.name_id(name))
    }

    /// The id of the member name `key` spells with its first letter upper-cased, when that letter is a lower-case ASCII
    /// one (`getPropertyChangedSignal` -> GetPropertyChangedSignal): the member an instance's read or method call
    /// reaches by a key that names no member of the class itself (lua/instance.rs `get`, docs/engine.md "Member names").
    pub fn upper_first_id(&self, key: &[u8]) -> Option<NameId> {
        let (&first, rest) = key.split_first()?;
        if !first.is_ascii_lowercase() {
            return None;
        }
        let mut buffer = [0u8; 64];
        if key.len() <= buffer.len() {
            buffer[0] = first.to_ascii_uppercase();
            buffer[1..key.len()].copy_from_slice(rest);
            self.name_id_bytes(&buffer[..key.len()])
        } else {
            let mut upper = key.to_vec();
            upper[0] = first.to_ascii_uppercase();
            self.name_id_bytes(&upper)
        }
    }

    #[inline]
    pub fn name(&self, id: NameId) -> &str {
        &self.names[id as usize]
    }

    #[inline]
    pub fn class_id(&self, name: &str) -> Option<ClassId> {
        let _ = CLASS_ID_LOOKUPS.try_with(|count| count.set(count.get() + 1));
        self.class_ids.get(name).copied()
    }

    /// A well-known class's id ([`KClass`]): read from a table, no name hashed. None when this reflection has no such
    /// class (a dump of a host's own).
    #[inline]
    pub fn k(&self, class: KClass) -> Option<ClassId> {
        self.well_known.get(class as usize).copied().flatten()
    }

    /// Whether `class` is the well-known class `ancestor` or inherits it ([`ClassInfo::is_a`], without the name's lookup)
    #[inline]
    pub fn is_k(&self, class: ClassId, ancestor: KClass) -> bool {
        self.k(ancestor).is_some_and(|id| self.class(class).is_a(id))
    }

    #[inline]
    pub fn class(&self, id: ClassId) -> &ClassInfo {
        &self.classes[id as usize]
    }

    pub fn class_by_name(&self, name: &str) -> Option<&ClassInfo> {
        self.class_id(name).map(|id| self.class(id))
    }

    /// Whether a client knows `name` as a name: a class's, a member's of any class (rbx-dom's hidden ones too), an enum's or an
    /// enum item's, or one of [`TYPE_NAMES`]; not a script's own string
    /// (an instance's name, an attribute or a tag a script gave: none counts). GetService and FindService answer nil for a
    /// name it knows that no service has and raise for any other (measured with every name of the dump and of rbx-dom's
    /// database, 0.747, a playing client and a server alike: services::install_data_model). Built on first use.
    pub fn knows_name(&self, name: &str) -> bool {
        self.known_names
            .get_or_init(|| {
                let mut known: FxHashSet<Box<str>> = FxHashSet::default();
                for class in &self.classes {
                    known.insert(class.name.clone());
                    let members = class.own_events.iter().chain(&class.own_methods).chain(&class.own_callbacks);
                    known.extend(members.map(|&name| self.names[name as usize].clone()));
                    known.extend(class.own_properties.iter().map(|&index| self.names[self.properties[index as usize].name as usize].clone()));
                }
                // (the properties rbx-dom lists for a class the dump has too, which the engine does not load: hidden ones)
                if let Ok(database) = rbx_reflection_database::get() {
                    for descriptor in database.classes.values().filter(|descriptor| !NEWER_CLASSES.contains(&descriptor.name)) {
                        known.extend(descriptor.properties.keys().map(|name| Box::<str>::from(*name)));
                    }
                }
                for info in &self.enums {
                    known.insert(info.name.clone());
                    known.extend(info.by_name.keys().cloned());
                }
                // (the members a class has only through the engine's behaviours: Player's Kick, LoadCharacter, ...)
                for &(_, methods) in BEHAVIOR_METHODS {
                    known.extend(methods.iter().map(|&name| Box::<str>::from(name)));
                }
                known.extend(BEHAVIOR_PROPERTIES.iter().map(|&(_, name, ..)| Box::<str>::from(name)));
                known.extend(TYPE_NAMES.iter().map(|&name| Box::<str>::from(name)));
                known
            })
            .contains(name)
    }

    /// `Class.Ancestors[Name]` by name (false for unknown class names).
    #[inline]
    pub fn is_a(&self, class: ClassId, ancestor: &str) -> bool {
        self.class_id(ancestor).is_some_and(|id| self.class(class).is_a(id))
    }

    #[inline]
    pub fn property(&self, index: u32) -> &PropertyInfo {
        &self.properties[index as usize]
    }

    /// The class that declares member `name` of `class`: a property's owner, else the nearest ancestor with the method, event or
    /// callback (`class` itself when it has none), so `Part.CFrame` and `MeshPart.CFrame` are both `BasePart.CFrame`.
    pub fn declaring_class(&self, class: ClassId, name: NameId) -> ClassId {
        if let Some(info) = self.class_property(class, name) {
            return info.owner;
        }
        let mut current = Some(class);
        while let Some(id) = current {
            let info = &self.classes[id as usize];
            if info.own_methods.contains(&name) || info.own_events.contains(&name) || info.own_callbacks.contains(&name) {
                return id;
            }
            current = info.superclass;
        }
        class
    }

    /// The property `name` of `class` (inherited ones included).
    #[inline]
    pub fn class_property(&self, class: ClassId, name: NameId) -> Option<&PropertyInfo> {
        self.classes[class as usize]
            .properties
            .get(&name)
            .map(|&index| &self.properties[index as usize])
    }

    /// The string asset id property a Content property is a view of (Studio keeps the two as one
    /// value, each settable and readable through the other): a measured rename (RENAMED_CONTENT),
    /// else `<base>`, `<base>Id` or `<base>ID` of the same class (Decal.TextureContent: Texture,
    /// Animation.AnimationContent: AnimationId, MeshPart.TextureContent: TextureID).
    pub fn content_sibling(&self, class: ClassId, content: NameId) -> Option<NameId> {
        let info = self.class_property(class, content)?;
        if info.script_type != ScriptType::Content {
            return None;
        }
        let name = self.name(content);
        let owner = &*self.class(info.owner).name;
        let string = |candidate: &str| self.name_id(candidate).filter(|&id| self.class_property(class, id).is_some_and(|p| p.script_type == ScriptType::String));
        if let Some(&(_, _, renamed)) = RENAMED_CONTENT.iter().find(|&&(c, n, _)| c == owner && n == name) {
            return string(renamed);
        }
        let base = name.strip_suffix("Content").filter(|base| !base.is_empty())?;
        string(base).or_else(|| string(&format!("{base}Id"))).or_else(|| string(&format!("{base}ID")))
    }

    /// Every (string asset id, Content view) pair of `class`, inherited ones included.
    pub fn content_siblings(&self, class: ClassId) -> Vec<(NameId, NameId)> {
        let mut pairs: Vec<(NameId, NameId)> = self.classes[class as usize]
            .properties
            .iter()
            .filter(|&(_, &index)| self.properties[index as usize].script_type == ScriptType::Content)
            .filter_map(|(&content, _)| self.content_sibling(class, content).map(|string| (string, content)))
            .collect();
        crate::sort::ord(&mut pairs);
        pairs
    }

    pub fn enum_id(&self, name: &str) -> Option<EnumId> {
        self.enum_ids.get(name).copied()
    }

    /// `Enums.Get(EnumName, ItemName)`
    pub fn enum_item(&self, enum_name: &str, item_name: &str) -> Option<EnumItemId> {
        let id = self.enum_id(enum_name)?;
        self.enums[id as usize].by_name.get(item_name).copied()
    }

    pub fn enum_item_info(&self, item: EnumItemId) -> &EnumItemInfo {
        &self.enum_items[item as usize]
    }

    /// `Enum.<Type>.<Item>` of an item.
    pub fn enum_item_path(&self, item: EnumItemId) -> String {
        let info = &self.enum_items[item as usize];
        format!("Enum.{}.{}", self.enums[info.enum_type as usize].name, info.name)
    }

    pub fn enum_item_type_name(&self, item: EnumItemId) -> &str {
        &self.enums[self.enum_items[item as usize].enum_type as usize].name
    }

    /// Number of classes (ids are `0..count`).
    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    /// Number of names (ids are `0..count`).
    pub fn name_count(&self) -> usize {
        self.names.len()
    }
}
