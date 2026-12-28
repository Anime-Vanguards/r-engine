//! What a client checks of a reflected method's arguments before the method does anything, for the methods r-engine has no behaviour
//! of its own for (lua/instance.rs unimplemented_function) and the stand-ins that take whatever they are given
//! ([`CHECKED_STAND_INS`]), and before the emulated methods whose behaviours cast less than a client does ([`CHECKED_EMULATED`]).
//! The other methods r-engine emulates cast their own.
//!
//! Measured in a 0.747 playing client and its server (Roblox, script identity 2), alike on the two: every method
//! data/reflection.json lists that takes arguments and could be reached (969 of 1,022), called with nothing, and parameter by
//! parameter with nil and with a value its type refuses, and every parameter type given sixty kinds of value (two captures of each;
//! tools/parity/probes/argument_checks.luau holds what a probe can keep).
//!
//! - The parameters are cast from the last to the first (a Tuple's values in their order), and the first that fails raises, without a
//!   position; arguments past the last parameter are not looked at.
//! - nil or no argument, where the parameter is not optional: `Argument <n> missing or nil`. A parameter is optional when the dump
//!   gives it a default, its type ends with "?", or a client takes the call without it (tools/method-arguments.mjs lists those).
//!   A method that does not yield takes nil itself for an Instance or an Object, required or not (no argument at all raises).
//! - Any other value of another type: `Unable to cast <value> to <type>`, both named as the engine names
//!   them ("CoordinateFrame", "Function", "Array", "Dictionary", an enum's name, "User"); an Instance or an Object
//!   `Unable to cast value to Object`.
//! - A table is copied as a bindable's is (lua/bindable.rs), whatever the parameter takes: a boolean or thread key raises `Invalid
//!   table key type used`, a table that holds itself `tables cannot be cyclic`, one nested too deep `Max lua stack size reached`.
//! - A float and a double take a string that starts with a number as C's strtod reads one ("5 5", "1_000", "0x"), an int one that is
//!   a number to its end ("0x1p4", "inf", not "0b1"), a yielding method's int, an int64 and a User a whole decimal number alone. A
//!   Vector2 takes one of two parts or more between commas and semicolons, a Vector3 and a Vector3int16 of three, a UDim2 of four (or
//!   two in each of two pairs of braces: services/mod.rs udim2_text), a Color3 of three or six characters after "#" or "0x", a
//!   NumberRange and a TweenInfo any but an empty one ([`Text`]).
//! - A yielding method's Instance or Object of another class (or null: an Enum, a thread, a newproxy) raises `Argument <n> is invalid:
//!   expected '<Class>' instance type` ("object type" for an Object); a method that does not yield takes it, as null.
//! - A string parameter takes any value but nil: a number as its text, and anything else as the text the engine writes for it, after
//!   `argument #<n> expects a string, but <typeof> was passed` is warned about, unless the method yields (convert.rs string_param).


use mlua::prelude::*;

use crate::ClassId;


/// Every method data/reflection.json lets a game script call: the class that declares it, its name, what its parameters take and what
/// it returns (lua/stand_ins.rs), sorted by the two names (tools/method-arguments.mjs).
#[doc(hidden)]
pub const METHOD_ARGUMENTS: &[(&str, &str, &str, &str)] = include!("method_arguments.rs");

/// The stand-ins of the engine's own Rust and Luau, which answer without looking at what they are given, or at less of it than a client
/// does: their calls are checked as an unemulated method's are. A host's layer that replaces one takes its calls as they come
/// (services::Behaviors). The emulated methods are [`CHECKED_EMULATED`].
#[doc(hidden)]
pub const CHECKED_STAND_INS: &[(&str, &str)] = &[
    ("AssetService", "CreateAssetAsync"),
    ("AssetService", "CreateAssetVersionAsync"),
    ("AssetService", "CreatePlaceAsync"),
    ("AssetService", "GetAssetIdsForPackageAsync"),
    ("AssetService", "SavePlaceAsync"),
    ("AssetService", "LoadAssetAsync"),
    ("BadgeService", "GetBadgeInfoAsync"), ("BadgeService", "UserHasBadgeAsync"),
    ("Chat", "FilterStringAsync"), ("Chat", "FilterStringForBroadcast"), ("Chat", "FilterStringForPlayerAsync"),
    ("GroupService", "GetGroupInfoAsync"), ("GroupService", "GetGroupsAsync"), ("GroupService", "GetRolesInGroupAsync"),
    ("GuiService", "AddSelectionParent"), ("GuiService", "Select"), ("GuiService", "SetEmotesMenuOpen"),
    ("Humanoid", "EquipTool"),
    ("InsertService", "LoadAsset"), ("InsertService", "LoadAssetVersion"),
    ("MarketplaceService", "GetPassOwnershipAsync"),
    ("MarketplaceService", "GetProductInfo"), ("MarketplaceService", "GetProductInfoAsync"), ("MarketplaceService", "PlayerOwnsAsset"),
    ("MarketplaceService", "PlayerOwnsBundle"), ("MarketplaceService", "PromptBundlePurchase"), ("MarketplaceService", "PromptGamePassPurchase"),
    ("MarketplaceService", "PromptPremiumPurchase"), ("MarketplaceService", "PromptProductPurchase"), ("MarketplaceService", "PromptPurchase"),
    ("MarketplaceService", "UserOwnsGamePassAsync"),
    ("MarketplaceService", "GetSubscriptionProductInfoAsync"),
    ("MarketplaceService", "GetUserSubscriptionDetailsAsync"),
    ("MarketplaceService", "GetUserSubscriptionPaymentHistoryAsync"),
    ("MarketplaceService", "GetUsersPriceLevelsAsync"),
    ("MarketplaceService", "RankProductsAsync"),
    ("MarketplaceService", "RecommendTopProductsAsync"),
    ("Players", "BanAsync"), ("Players", "GetBanHistoryAsync"), ("Players", "UnbanAsync"),
    ("Players", "CreateHumanoidModelFromDescription"), ("Players", "CreateHumanoidModelFromDescriptionAsync"),
    ("Players", "CreateHumanoidModelFromUserId"), ("Players", "CreateHumanoidModelFromUserIdAsync"), ("Players", "GetFriendsAsync"),
    ("Players", "GetHumanoidDescriptionFromOutfitId"), ("Players", "GetHumanoidDescriptionFromOutfitIdAsync"),
    ("Players", "GetHumanoidDescriptionFromUserId"), ("Players", "GetHumanoidDescriptionFromUserIdAsync"), ("Players", "GetNameFromUserIdAsync"),
    ("Players", "GetUserThumbnailAsync"),
    ("PolicyService", "GetPolicyInfoForPlayerAsync"),
    ("SocialService", "CanSendCallInviteAsync"), ("SocialService", "CanSendGameInviteAsync"), ("SocialService", "GetPartyAsync"),
    ("TeleportService", "Teleport"), ("TeleportService", "TeleportToPlaceInstance"), ("TeleportService", "TeleportToSpawnByName"),
    ("TextChatService", "CanUserChatAsync"), ("TextChatService", "CanUsersChatAsync"), ("TextChatService", "CanUsersDirectChatAsync"),
    ("TextFilterResult", "GetChatForUserAsync"), ("TextFilterResult", "GetNonChatStringForUserAsync"),
    ("TextService", "FilterAndTranslateStringAsync"), ("TextService", "FilterStringAsync"),
    ("UserInputService", "GamepadSupports"), ("UserInputService", "GetGamepadConnected"), ("UserInputService", "GetGamepadState"),
    ("UserInputService", "GetImageForKeyCode"), ("UserInputService", "GetStringForKeyCode"), ("UserInputService", "GetSupportedGamepadKeyCodes"),
    ("UserInputService", "IsGamepadButtonDown"), ("UserInputService", "IsKeyDown"), ("UserInputService", "IsMouseButtonPressed"),
    ("UserService", "GetUserInfosByUserIdsAsync"),
];

/// The emulated methods whose behaviours cast less of their arguments than a client does: their calls are checked as an unemulated
/// method's are, then the behaviour runs with them (measured in a 0.747 playing client and a server, alike, two captures of each:
/// tools/parity/probes/argument_checks_emulated.luau). Sorted by the two names. A host's layer that replaces one takes its calls as
/// they come.
#[doc(hidden)]
pub const CHECKED_EMULATED: &[(&str, &str)] = &[
    ("AnimationController", "LoadAnimation"),
    ("AnimationTrack", "AdjustSpeed"), ("AnimationTrack", "AdjustWeight"), ("AnimationTrack", "GetTargetInstance"), ("AnimationTrack", "Play"),
    ("AnimationTrack", "SetTargetInstance"), ("AnimationTrack", "Stop"),
    ("Animator", "LoadAnimation"),
    ("AssetService", "ComposeDecalAsync"),
    ("AssetService", "CreateDataModelContentAsync"),
    ("AssetService", "CreateDecalAsync"),
    ("AssetService", "CreateEditableImage"), ("AssetService", "CreateEditableImageAsync"),
    ("AssetService", "CreateEditableMesh"), ("AssetService", "CreateMeshPartAsync"), ("AssetService", "CreateSurfaceAppearanceAsync"),
    ("AssetService", "PromptImportAnimationClipFromVideoAsync"),
    ("AudioPlayer", "Cancel"), ("AudioPlayer", "GetWaveformAsync"), ("AudioPlayer", "Play"), ("AudioPlayer", "Stop"),
    ("AvatarCreationService", "ValidateUGCAccessoryAsync"), ("AvatarCreationService", "ValidateUGCBodyPartAsync"),
    ("AvatarCreationService", "ValidateUGCFullBodyAsync"),
    ("AvatarEditorService", "GetBatchItemDetails"),
    ("AvatarEditorService", "GetBatchItemDetailsAsync"),
    ("BasePart", "ApplyAngularImpulse"), ("BasePart", "ApplyImpulse"), ("BasePart", "ApplyImpulseAtPosition"),
    ("BasePart", "BindToCollisionSummaries"),
    ("BasePart", "CanCollideWith"),
    ("BasePart", "IntersectAsync"),
    ("BasePart", "Resize"),
    ("BasePart", "SubtractAsync"),
    ("BasePart", "UnionAsync"),
    ("BasePart", "resize"),
    ("BasePlayerGui", "GetGuiObjectsAtPosition"),
    ("Chat", "InvokeChatCallback"),
    ("CollectionService", "GetCollections"),
    ("ContentProvider", "PreloadAsync"),
    ("DataModel", "BindToClose"),
    ("Debris", "AddItem"), ("Debris", "addItem"),
    ("EditableImage", "DrawCircle"), ("EditableImage", "DrawImage"), ("EditableImage", "DrawImageProjected"), ("EditableImage", "DrawImageTransformed"),
    ("EditableImage", "DrawLine"), ("EditableImage", "DrawRectangle"), ("EditableImage", "SampleImageProjected"),
    ("EditableMesh", "AddColor"), ("EditableMesh", "AddNormal"), ("EditableMesh", "AddTriangle"), ("EditableMesh", "AddUV"), ("EditableMesh", "AddVertex"),
    ("EditableMesh", "GetAdjacentFaces"), ("EditableMesh", "GetAdjacentVertices"), ("EditableMesh", "GetBoneCFrame"), ("EditableMesh", "GetBoneIsVirtual"),
    ("EditableMesh", "GetBoneName"), ("EditableMesh", "GetBoneParent"), ("EditableMesh", "GetColor"), ("EditableMesh", "GetColorAlpha"),
    ("EditableMesh", "GetFacesWithAttribute"), ("EditableMesh", "GetNormal"), ("EditableMesh", "GetPosition"), ("EditableMesh", "GetUV"),
    ("EditableMesh", "GetVertexBoneWeights"), ("EditableMesh", "GetVertexBones"), ("EditableMesh", "GetVertexFaceColor"),
    ("EditableMesh", "GetVertexFaceNormal"), ("EditableMesh", "GetVertexFaceUV"), ("EditableMesh", "GetVerticesWithAttribute"),
    ("EditableMesh", "RemoveBone"), ("EditableMesh", "RemoveFace"), ("EditableMesh", "ResetNormal"), ("EditableMesh", "SetBoneCFrame"),
    ("EditableMesh", "SetBoneIsVirtual"), ("EditableMesh", "SetBoneName"), ("EditableMesh", "SetBoneParent"), ("EditableMesh", "SetColor"),
    ("EditableMesh", "SetColorAlpha"), ("EditableMesh", "SetFacsBonePose"), ("EditableMesh", "SetNormal"), ("EditableMesh", "SetPosition"),
    ("EditableMesh", "SetUV"), ("EditableMesh", "SetVertexBoneWeights"), ("EditableMesh", "SetVertexBones"), ("EditableMesh", "SetVertexFaceColor"),
    ("EditableMesh", "SetVertexFaceNormal"), ("EditableMesh", "SetVertexFaceUV"),
    ("EncodingService", "CompressBuffer"), ("EncodingService", "DecompressBuffer"), ("EncodingService", "GetDecompressedBufferSize"),
    // (tools/parity/probes/argument_checks_members.luau)
    ("GamepadService", "EnableGamepadCursor"),
    ("GeneratedFolder", "SetPrimaryPart"),
    ("GeometryService", "IntersectAsync"),
    ("GeometryService", "SubtractAsync"),
    ("GeometryService", "UnionAsync"),
    ("GuiService", "DismissNotification"),
    ("GuiService", "InspectPlayerFromHumanoidDescription"),
    ("GuiService", "SendNotification"),
    ("GuiService", "SetGameplayPausedNotificationEnabled"),
    ("GuiService", "SetInspectMenuEnabled"),
    // (tools/parity/probes/studio_close_web_stream.luau)
    ("HttpService", "CreateWebStreamClient"),
    ("HttpService", "GenerateGUID"),
    // (GetSecret's checks measured on a live server, 0.750.0.7502040: nil, and a table cast after its warning)
    ("HttpService", "GetSecret"),
    // (tools/parity/probes/humanoid_accessories.luau, humanoid_descriptions.luau)
    ("Humanoid", "AddAccessory"),
    ("Humanoid", "ApplyDescription"),
    ("Humanoid", "ApplyDescriptionAsync"),
    ("Humanoid", "ApplyDescriptionReset"),
    ("Humanoid", "ApplyDescriptionResetAsync"),
    // (tools/parity/probes/argument_checks_members.luau)
    ("Humanoid", "GetBodyPartR15"), ("Humanoid", "GetLimb"),
    ("Humanoid", "LoadAnimation"), ("Humanoid", "Move"),
    ("InsertService", "CreateMeshPartAsync"),
    ("LayerCollector", "GetGuiObjectsAtPosition"),
    ("Lighting", "SetMinutesAfterMidnight"),
    ("MeshPart", "ApplyMesh"),
    ("Model", "MoveTo"), ("Model", "ScaleTo"), ("Model", "TranslateBy"), ("Model", "move"),
    ("ParticleEmitter", "Emit"),
    ("Path2D", "GetControlPoint"), ("Path2D", "GetPositionOnCurve"), ("Path2D", "GetPositionOnCurveArcLength"), ("Path2D", "GetTangentOnCurve"),
    ("Path2D", "GetTangentOnCurveArcLength"), ("Path2D", "InsertControlPoint"), ("Path2D", "RemoveControlPoint"), ("Path2D", "UpdateControlPoint"),
    ("PhysicsService", "CollisionGroupContainsPart"),
    ("Players", "GetPlayerFromCharacter"),
    ("RunService", "BindToAnimation"), ("RunService", "BindToAnimationParallel"), ("RunService", "BindToRenderStep"), ("RunService", "BindToSimulation"),
    ("RunService", "BindToSimulationParallel"),
    ("SoundService", "PlayLocalSound"),
    ("TeleportService", "PromptExperienceDetailsAsync"),
    // (CopyRegion, PasteRegion, the slot methods and ReplaceMaterial: checked as they were before world/terrain.rs emulated them)
    ("Terrain", "CopyRegion"),
    // (tools/parity/probes/terrain_material_colors.luau)
    ("Terrain", "GetMaterialColor"),
    ("Terrain", "GetMaterialSlot"),
    ("Terrain", "PasteRegion"),
    ("Terrain", "ReplaceMaterial"),
    ("Terrain", "ResetMaterialSlot"),
    // (tools/parity/probes/terrain_material_colors.luau)
    ("Terrain", "SetMaterialColor"),
    ("Terrain", "SetMaterialSlot"),
    ("TestService", "Check"), ("TestService", "Error"), ("TestService", "Message"), ("TestService", "Warn"),
    ("TextBox", "ReleaseFocus"),
    ("TextChannel", "AddUserAsync"),
    ("TextChannel", "SendAsync"),
    ("TextChannel", "SetDirectChatRequester"),
    ("TextChatService", "GetChatGroupsAsync"),
    ("TextService", "GetTextSize"),
    ("TweenService", "GetValue"), ("TweenService", "SmoothDamp"),
    ("UIPageLayout", "JumpTo"), ("UIPageLayout", "JumpToIndex"),
    ("UserInputService", "CreateVirtualInput"),
    ("WireframeHandleAdornment", "AddText"),
];

/// What one parameter takes
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Kind {
    Text,
    /// Any value (a Variant, one of a Tuple's)
    Any,
    /// An Instance, or (`object`) an Object: of any class, or of the class named for a method that yields
    Object { class: Option<ClassId>, object: bool },
    /// A list of Instances
    Objects,
    /// int64 and User: a whole number's text at most
    Whole(&'static str),
    Int,
    Number(&'static str),
    Bool,
    Enum(u32),
    /// An enum whose cast takes any text for an item's name
    LooseEnum(u32),
    Array,
    Dictionary,
    Function,
    ContentId,
    Content,
    Buffer,
    /// A datatype: its typeof, the engine's name for it and the text it is taken as
    Datatype(&'static str, &'static str, Text),
}

/// The text a datatype's parameter takes for one
#[derive(Clone, Copy, Debug, PartialEq)]
#[doc(hidden)]
pub enum Text {
    None,
    /// At least so many parts between commas and semicolons, whatever they hold
    Parts(usize),
    /// A Color3: three parts, or six characters after "#" or "0x"
    Color,
    /// A UDim2 (services/mod.rs udim2_text)
    UDim2,
    /// Any but an empty one
    Any,
}

#[derive(Debug)]
#[doc(hidden)]
pub struct Parameter {
    #[doc(hidden)]
    pub kind: Kind,
    #[doc(hidden)]
    pub optional: bool,
}

impl Text {
    #[doc(hidden)]
    pub fn takes(self, text: &[u8]) -> bool {
        let parts = |least| text.split(|byte| matches!(byte, b',' | b';')).count() >= least;
        match self {
            Self::None => false,
            Self::Parts(least) => parts(least),
            Self::UDim2 => crate::services::udim2_text(text).is_some(),
            Self::Color => parts(3) || (text.len() == 7 && text[0] == b'#') || (text.len() == 8 && text.starts_with(b"0x")),
            Self::Any => !text.is_empty(),
        }
    }
}

/// The datatypes: the dump's name, the typeof, the name in an error and the text taken for one
#[doc(hidden)]
pub const DATATYPES: &[(&str, &str, &str, Text)] = &[
    ("AdReward", "AdReward", "AdReward", Text::None),
    ("CatalogSearchParams", "CatalogSearchParams", "CatalogSearchParams", Text::None),
    ("Color3", "Color3", "Color3", Text::Color),
    ("CoordinateFrame", "CFrame", "CoordinateFrame", Text::None),
    ("FloatCurveKey", "FloatCurveKey", "FloatCurveKey", Text::None),
    ("Font", "Font", "Font", Text::None),
    ("NumberRange", "NumberRange", "NumberRange", Text::Any),
    ("OpenCloudModel", "OpenCloudModel", "OpenCloudModel", Text::None),
    ("OverlapParams", "OverlapParams", "OverlapParams", Text::None),
    ("Path2DControlPoint", "Path2DControlPoint", "Path2DControlPoint", Text::None),
    ("Ray", "Ray", "Ray", Text::None),
    ("RaycastParams", "RaycastParams", "RaycastParams", Text::None),
    ("Rect2D", "Rect", "Rect2D", Text::None),
    ("Region3", "Region3", "Region3", Text::None),
    ("Region3Int16", "Region3int16", "Region3int16", Text::None),
    ("RotationCurveKey", "RotationCurveKey", "RotationCurveKey", Text::None),
    ("SharedTable", "SharedTable", "SharedTable", Text::None),
    ("TweenInfo", "TweenInfo", "TweenInfo", Text::Any),
    ("UDim2", "UDim2", "UDim2", Text::UDim2),
    ("ValueCurveKey", "ValueCurveKey", "ValueCurveKey", Text::None),
    ("Vector2", "Vector2", "Vector2", Text::Parts(2)),
    ("Vector3", "Vector3", "Vector3", Text::Parts(3)),
    ("Vector3Int16", "Vector3int16", "Vector3int16", Text::Parts(3)),
];

/// The enums whose cast takes any text (measured: Humanoid's states and statuses and a controller's buttons)
#[doc(hidden)]
pub const LOOSE_ENUMS: &[&str] = &["Button", "HumanoidStateType", "Status"];

/// A table with an array part, or an empty one
#[doc(hidden)]
pub fn array(table: &LuaTable) -> bool {
    table.raw_len() > 0 || table.is_empty()
}

/// A number, a boolean, or text C's strtod reads a number from: up to the text's end (`whole`), or any at its start
#[doc(hidden)]
pub fn number(value: &LuaValue, whole: bool) -> bool {
    match value {
        LuaValue::Number(_) | LuaValue::Integer(_) | LuaValue::Boolean(_) => true,
        LuaValue::String(text) => {
            let bytes = text.as_bytes();
            // (a C string: what follows a NUL is not looked at)
            let text = bytes.split(|&byte| byte == 0).next().unwrap_or_default();
            match number_length(text) {
                0 => false,
                length => !whole || text[length..].iter().all(|&byte| space(byte)),
            }
        }
        _ => false,
    }
}

fn space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

/// How many bytes at `text`'s start C's strtod reads as a number, the space before it included; 0 for none
#[doc(hidden)]
pub fn number_length(text: &[u8]) -> usize {
    let mut at = text.iter().position(|&byte| !space(byte)).unwrap_or(text.len());
    if matches!(text.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let rest = &text[at..];
    for word in [&b"infinity"[..], b"inf", b"nan"] {
        if rest.len() >= word.len() && rest[..word.len()].eq_ignore_ascii_case(word) {
            let after = &rest[word.len()..];
            // (a NaN's payload, "nan(1)")
            let payload = match (word, after.iter().position(|&byte| byte == b')')) {
                (b"nan", Some(end)) if after[0] == b'(' && after[1..end].iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_') => end + 1,
                _ => 0,
            };
            return at + word.len() + payload;
        }
    }
    // (digits, a point, digits; an exponent with its digits)
    let read = |rest: &[u8], digit: fn(&u8) -> bool, exponent: u8| {
        let mut end = rest.iter().take_while(|byte| digit(byte)).count();
        let mut digits = end;
        if rest.get(end) == Some(&b'.') {
            let after = rest[end + 1..].iter().take_while(|byte| digit(byte)).count();
            digits += after;
            end += 1 + after;
        }
        if digits == 0 {
            return 0;
        }
        if rest.get(end).is_some_and(|byte| byte.eq_ignore_ascii_case(&exponent)) {
            let signed = end + 1 + usize::from(matches!(rest.get(end + 1), Some(b'+' | b'-')));
            let power = rest[signed.min(rest.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            if power > 0 {
                end = signed + power;
            }
        }
        end
    };
    let hex = match rest {
        [b'0', b'x' | b'X', digits @ ..] => read(digits, u8::is_ascii_hexdigit, b'p'),
        _ => 0,
    };
    if hex > 0 {
        return at + 2 + hex;
    }
    match read(rest, u8::is_ascii_digit, b'e') {
        0 => 0,
        length => at + length,
    }
}

/// Luau's own type name of a value
#[doc(hidden)]
pub fn lua_type(value: &LuaValue) -> &'static str {
    match value {
        LuaValue::Vector(_) => "vector",
        LuaValue::Integer(_) => "number",
        other => other.type_name(),
    }
}
