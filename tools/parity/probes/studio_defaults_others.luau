-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	AdPortal = "Status",
	Attachment = "Axis CFrame SecondaryAxis Visible WorldAxis WorldCFrame WorldSecondaryAxis",
	AvatarBodyRules = "AvatarType BuildMode CustomBuildBodyType CustomBuildHead CustomBuildHeight CustomBuildProportions CustomBuildWidth"
		.. " CustomWorldHeight HeadOverride LeftArmOverride LeftLegOverride RightArmOverride RightLegOverride ScaleMode"
		.. " TorsoOverride",
	AvatarClothingRules = "ClassicPantsOverride ClassicShirtOverride ClassicTShirtOverride ClothingMode DressSkirtAccessoryOverride"
		.. " JacketAccessoryOverride LeftShoeAccessoryOverride LimitBounds PantsAccessoryOverride RightShoeAccessoryOverride"
		.. " ShirtAccessoryOverride ShortsAccessoryOverride SweaterAccessoryOverride TShirtAccessoryOverride",
	AvatarCollisionRules = "BodyPartsCollidableOnDeath CollisionMode HitboxSize SingleColliderSize TouchAndQueryDetectionMode",
	BackpackItem = "TextureContent TextureId",
	BodyPartDescription = "AssetId BodyPart Color HeadShape Instance",
	Bone = "Transform TransformedWorldCFrame",
	CustomEventReceiver = "Source",
	DataStoreGetOptions = "UseCache",
	DataStoreOptions = "AllScopes",
	DigitsRigDescription = "Index1 Index1TposeAdjustment Index2 Index2TposeAdjustment Index3 Index3TposeAdjustment IndexRange IndexSize Middle1"
		.. " Middle1TposeAdjustment Middle2 Middle2TposeAdjustment Middle3 Middle3TposeAdjustment MiddleRange MiddleSize Pinky1"
		.. " Pinky1TposeAdjustment Pinky2 Pinky2TposeAdjustment Pinky3 Pinky3TposeAdjustment PinkyRange PinkySize Ring1"
		.. " Ring1TposeAdjustment Ring2 Ring2TposeAdjustment Ring3 Ring3TposeAdjustment RingRange RingSize Side Thumb1"
		.. " Thumb1TposeAdjustment Thumb2 Thumb2TposeAdjustment Thumb3 Thumb3TposeAdjustment ThumbRange ThumbSize",
	ExperienceInviteOptions = "InviteMessageId InviteUser LaunchData PromptMessage",
	Feature = "FaceId InOut LeftRight TopBottom",
	Flag = "TeamColor",
	ForceField = "Visible",
	FunctionalTest = "Description",
	GetTextBoundsParams = "Font RichText Size Text Width",
	HapticEffect = "Looped Position Radius Type",
	HopperBin = "Active BinType",
	LocalizationTable = "SourceLocaleId",
	MakeupDescription = "AssetId Instance MakeupType Order",
	Message = "Text",
	Model = "LevelOfDetail ModelStreamingMode PrimaryPart WorldPivot",
	NoCollisionConstraint = "Enabled Part0 Part1",
	Path2D = "Closed Color3 Thickness Visible ZIndex",
	PathfindingLink = "Attachment0 Attachment1 IsBidirectional Label",
	PathfindingModifier = "Label PassThrough",
	PluginAction = "ActionId AllowBinding StatusTip Text",
	ProceduralModel = "GenerationError Generator Size",
	ReflectionMetadataClass = "ExplorerImageIndex ExplorerOrder Insertable PreferredParent",
	ReflectionMetadataItem = "Browsable ClassCategory ClientOnly Constraint Deprecated EditingDisabled EditorType FFlag IsBackend PropertyOrder"
		.. " ScriptContext ServerOnly SliderScaling UIMaximum UIMinimum UINumTicks",
	StyleDerive = "Priority StyleSheet",
	StyleLink = "StyleSheet",
	StyleQuery = "IsActive",
	StyleRule = "Priority Selector SelectorError",
	TeleportOptions = "ForcePublicServer ReservedServerAccessCode ReservedServerId ServerInstanceId ShouldReserveServer VipServerId",
	Tool = "CanBeDropped Enabled Grip ManualActivationOnly RequiresHandle ToolTip",
	Tween = "Instance TweenInfo",
	TweenBase = "PlaybackState",
	WeldConstraint = "Active Enabled Part0 Part1",
	Wire = "Connected SourceInstance SourceName TargetInstance TargetName",
	WorldModel = "UseWorkspaceCollisionGroups",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "Actor", "Model" },
	{ "AdPortal", "AdPortal" },
	{ "Attachment", "Attachment" },
	{ "AvatarBodyRules", "AvatarBodyRules" },
	{ "AvatarClothingRules", "AvatarClothingRules" },
	{ "AvatarCollisionRules", "AvatarCollisionRules" },
	{ "BodyPartDescription", "BodyPartDescription" },
	{ "Bone", "Bone Attachment" },
	{ "CustomEventReceiver", "CustomEventReceiver" },
	{ "DataStoreGetOptions", "DataStoreGetOptions" },
	{ "DataStoreOptions", "DataStoreOptions" },
	{ "DigitsRigDescription", "DigitsRigDescription" },
	{ "ExperienceInviteOptions", "ExperienceInviteOptions" },
	{ "Flag", "Flag Tool BackpackItem Model" },
	{ "ForceField", "ForceField" },
	{ "FunctionalTest", "FunctionalTest" },
	{ "GetTextBoundsParams", "GetTextBoundsParams" },
	{ "HapticEffect", "HapticEffect" },
	{ "Hint", "Message" },
	{ "Hole", "Feature" },
	{ "HopperBin", "HopperBin BackpackItem Model" },
	{ "LocalizationTable", "LocalizationTable" },
	{ "MakeupDescription", "MakeupDescription" },
	{ "Message", "Message" },
	{ "Model", "Model" },
	{ "MotorFeature", "Feature" },
	{ "NoCollisionConstraint", "NoCollisionConstraint" },
	{ "Path2D", "Path2D" },
	{ "PathfindingLink", "PathfindingLink" },
	{ "PathfindingModifier", "PathfindingModifier" },
	{ "PluginAction", "PluginAction" },
	{ "ProceduralModel", "ProceduralModel Model" },
	{ "ReflectionMetadataClass", "ReflectionMetadataClass ReflectionMetadataItem" },
	{ "ReflectionMetadataEnum", "ReflectionMetadataItem" },
	{ "ReflectionMetadataEnumItem", "ReflectionMetadataItem" },
	{ "ReflectionMetadataMember", "ReflectionMetadataItem" },
	{ "StyleDerive", "StyleDerive" },
	{ "StyleLink", "StyleLink" },
	{ "StyleQuery", "StyleQuery" },
	{ "StyleRule", "StyleRule" },
	{ "TeleportOptions", "TeleportOptions" },
	{ "Tween", "Tween TweenBase" },
	{ "WeldConstraint", "WeldConstraint" },
	{ "Wire", "Wire" },
	{ "WorldModel", "WorldModel Model" },
}
local function Show(Value)
	local Type = typeof(Value)
	if Type == "number" then
		return string.format("%.6g", Value)
	elseif Type == "string" then
		return string.format("%q", Value)
	elseif Type == "Instance" then
		return Value.ClassName
	elseif Type == "Content" then
		return "Content " .. Value.SourceType.Name .. " " .. tostring(Value.Uri)
	elseif Type == "table" then
		return "table of " .. #Value
	end
	return Type .. " " .. tostring(Value)
end
for _, Class in Classes do
	local Made, Object = pcall(Instance.new, Class[1])
	if not Made then
		print(Class[1] .. " not creatable")
		continue
	end
	for Declaring in string.gmatch(Class[2], "%S+") do
		for Property in string.gmatch(Properties[Declaring], "%S+") do
			local Read, Value = pcall(function()
				return (Object :: any)[Property]
			end)
			print(Class[1] .. "." .. Property .. " " .. (if Read then Show(Value) else "not readable"))
		end
	end
	Object:Destroy()
end
