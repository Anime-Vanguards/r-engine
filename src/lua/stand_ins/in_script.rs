//! What the crate `script` has of `lua::stand_ins`, which itself is in `engine`

use super::*;
use crate::luau::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use super::super::arguments::Signature;
use super::super::sides::Side;
use super::super::sides;

/// Methods that wait by the rule above and answer in the call (in a thread that cannot yield as well), on the side given or on every side
/// that takes their calls: measured likewise. Others answer at once for what they are given and wait for the rest (an empty list of
/// badges, a VideoPlayer without a video): they wait here.
#[doc(hidden)]
pub const AT_ONCE: &[(&str, &str, Option<Side>)] = &[
    ("AdService", "GetAdAvailabilityNowAsync", None),
    ("AnalyticsService", "GetPlayerSegmentsAsync", None),
    ("AvatarCreationService", "RequestAvatarGenerationSessionAsync", None),
    ("BadgeService", "GetUserBadgesAsync", None),
    ("BadgeService", "IsDisabled", None),
    ("BadgeService", "IsLegal", None),
    ("CaptureService", "ReadCapturesFromGalleryAsync", None),
    ("Chat", "CanUserChatAsync", None),
    ("Chat", "CanUsersChatAsync", None),
    ("ExperienceNotificationService", "CanPromptOptInAsync", None),
    ("FluidForceSensor", "EvaluateAsync", None),
    ("PointsService", "AwardPoints", None),
    ("PointsService", "GetGamePointBalance", None),
    ("PointsService", "GetPointBalance", None),
    ("SceneAnalysisService", "GetAnimationMemoryAsync", None),
    ("SceneAnalysisService", "GetAudioMemoryAsync", None),
    ("SceneAnalysisService", "GetCollisionGeometryMemoryAsync", None),
    ("SceneAnalysisService", "GetInstanceCompositionAsync", None),
    ("SceneAnalysisService", "GetTriangleCompositionAsync", None),
    ("SceneAnalysisService", "GetUnparentedInstancesAsync", None),
    ("TextService", "GetTextSizeOffsetAsync", None),
    ("VoiceChatService", "IsVoiceEnabledForUserIdAsync", Some(Side::Server)),
];

/// Methods that raise on a client and a server whatever they are given, as Roblox has them switched off or took them out ("AudioRecorder
/// is not enabled yet", "Querying applied forces is not currently supported."): no script gets a value from them, so they return nothing
/// and wait for nothing. Measured likewise.
#[doc(hidden)]
pub const SWITCHED_OFF: &[(&str, &str)] = &[
    ("AssetService", "CreateAssetAsync"),
    ("AssetService", "CreateAssetVersionAsync"),
    ("AssetService", "CreatePlaceInPlayerInventoryAsync"),
    ("AssetService", "CreateTextureAsync"),
    ("AssetService", "PromptImportAnimationClipFromVideoAsync"),
    ("AudioRecorder", "CanRecordAsync"),
    ("AudioRecorder", "GetUnrecordableInstancesAsync"),
    ("AudioRecorder", "RecordAsync"),
    ("AudioStreamReader", "Peek"),
    ("AudioStreamReader", "Read"),
    ("AudioStreamWriter", "Space"),
    ("AudioStreamWriter", "Write"),
    ("CommerceService", "UserEligibleForRealWorldCommerceAsync"),
    ("Constraint", "GetDebugAppliedForce"),
    ("Constraint", "GetDebugAppliedTorque"),
    ("ControlState", "HasField"),
    ("FeatureMatchingService", "CreateTable"),
    ("FeatureMatchingTable", "GetSchema"),
    ("HttpRbxApiService", "RequestLimitedAsync"),
    ("LayerCollector", "GetLayoutNodeTree"),
    ("MLService", "CreateSessionAsync"),
    ("MarketplaceService", "CanUsersTransferRobuxAsync"),
    ("MeshPart", "GetSurfaceSlotsAsync"),
    ("ModerationService", "BindViolationProcessor"),
    ("ModerationService", "MockViolationCallbackAsync"),
    ("OpenCloudService", "GetApiV1"),
    ("QueueService", "GetStandardQueue"),
    ("SocialService", "PromptRateExperienceAsync"),
    ("Terrain", "IterateVoxelsAsync_beta"),
    ("Terrain", "ModifyVoxelsAsync_beta"),
    ("Terrain", "ReadVoxelsAsync_beta"),
    ("Terrain", "WriteVoxelsAsync_beta"),
    ("TestService", "ScopeTime"),
    ("TextChatService", "GetChatGroupsAsync"),
    ("VoiceChatService", "GetChatGroupsAsync"),
];

/// A new RBXScriptConnection to a signal nothing fires, its handler nothing
#[doc(hidden)]
pub fn connection(lua: &Lua, engine: &Engine, signal: SignalId) -> LuaResult<LuaValue> {
    let connection = engine.state.borrow_mut().signals.connect_with(signal, lua.create_function(c"", |_, _| Ok(LuaMultiValue::new()))?, false, false);
    Ok(LuaValue::UserData(lua.create_userdata(crate::tags::CONNECTION, types::LConnection(connection))?))
}

/// Methods of `StandIn` that need what only this crate and those above it have
#[doc(hidden)]
pub trait StandInInScript: ::core::marker::Sized {
    /// The answer of method `name` of `class`, declared there or in a superclass; one no game script may call (`signature` is None)
    /// returns nothing.
    fn new(engine: &Engine, class: ClassId, name: NameId, signature: Option<&Signature>) -> Rc<Self>;
}

impl StandInInScript for StandIn {
    fn new(engine: &Engine, class: ClassId, name: NameId, signature: Option<&Signature>) -> Rc<Self> {
        let reflection = &engine.reflection;
        let (owner, method) = (&*reflection.class(reflection.declaring_class(class, name)).name, reflection.name(name));
        let (kind, waits) = match signature {
            Some(signature) if !SWITCHED_OFF.contains(&(owner, method)) => {
                let at_once = AT_ONCE.iter().any(|&(class, name, side)| (class, name) == (owner, method) && (side.is_none() || side == sides::side(engine)));
                (Kind::parse(engine, signature.returns), signature.yields && !at_once)
            }
            _ => (Kind::Nothing, false),
        };
        Rc::new(Self { name, kind, waits, signal: Cell::new(None) })
    }
}
