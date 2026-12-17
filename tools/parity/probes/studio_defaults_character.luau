-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	Accessory = "AccessoryType",
	AccessoryDescription = "AccessoryType AssetId Instance IsLayered Order Position Puffiness Rotation Scale",
	Accoutrement = "AttachmentPoint",
	AirController = "BalanceMaxTorque BalanceSpeed MaintainAngularMomentum MaintainLinearMomentum MoveMaxForce TurnMaxTorque"
		.. " TurnSpeedFactor",
	AtmosphereSensor = "AirDensity RelativeWindVelocity",
	AvatarAccessoryRules = "AccessoryMode BackAccessoryOverride EnableEmissives EnableSound EnableSpawnEffects EnableVFX FaceAccessoryOverride"
		.. " FrontAccessoryOverride HairAccessoryOverride HeadAccessoryOverride LimitBounds LimitMethod NeckAccessoryOverride"
		.. " ShoulderAccessoryOverride WaistAccessoryOverride",
	BackpackItem = "TextureContent TextureId",
	BodyColors = "HeadColor HeadColor3 LeftArmColor LeftArmColor3 LeftLegColor LeftLegColor3 RightArmColor RightArmColor3"
		.. " RightLegColor RightLegColor3 TorsoColor TorsoColor3",
	BuoyancySensor = "FullySubmerged TouchingSurface",
	Camera = "CFrame CameraSubject CameraType DiagonalFieldOfView FieldOfView FieldOfViewMode Focus HeadLocked HeadScale"
		.. " MaxAxisFieldOfView NearPlaneZ OrthographicMode OrthographicSize ProjectionType VRTiltAndRollEnabled ViewStretch"
		.. " ViewportSize focus",
	CharacterMesh = "BaseTextureContent BaseTextureId BodyPart MeshContent MeshId OverlayTextureContent OverlayTextureId",
	ClickDetector = "CursorIcon CursorIconContent MaxActivationDistance",
	ClimbController = "AccelerationTime BalanceMaxTorque BalanceSpeed MoveMaxForce",
	Clothing = "Color3",
	ControllerBase = "Active BalanceRigidityEnabled MoveSpeedFactor",
	ControllerManager = "ActiveController BaseMoveSpeed BaseTurnSpeed ClimbSensor FacingDirection GroundSensor MovingDirection RootPart"
		.. " UpDirection",
	ControllerPartSensor = "HitFrame HitNormal LadderSearchHeight LadderSearchOffset SearchDistance SensedMaterial SensedPart SensorMode",
	Dialog = "BehaviorType ConversationDistance GoodbyeChoiceActive GoodbyeDialog InUse InitialPrompt Purpose Tone TriggerDistance"
		.. " TriggerOffset",
	DialogChoice = "GoodbyeChoiceActive GoodbyeDialog ResponseDialog UserDialog",
	DragDetector = "ActivatedCursorIcon ActivatedCursorIconContent ApplyAtCenterOfMass Axis DragFrame DragStyle Enabled"
		.. " GamepadModeSwitchKeyCode KeyboardModeSwitchKeyCode MaxDragAngle MaxDragTranslation MaxForce MaxTorque MinDragAngle"
		.. " MinDragTranslation Orientation PermissionPolicy ReferenceInstance ResponseStyle Responsiveness RunLocally"
		.. " SecondaryAxis TrackballRadialPullFactor TrackballRollFactor VRSwitchKeyCode WorldAxis WorldSecondaryAxis",
	FluidForceSensor = "CenterOfPressure Force Torque",
	GroundController = "AccelerationTime BalanceMaxTorque BalanceSpeed DecelerationTime Friction FrictionWeight GroundOffset TurnSpeedFactor",
	Humanoid = "AutoJumpEnabled AutoRotate AutomaticScalingEnabled BreakJointsOnDeath CameraOffset CollisionType DisplayDistanceType"
		.. " DisplayName EvaluateStateMachine FloorMaterial Health HealthDisplayDistance HealthDisplayType HipHeight Jump"
		.. " JumpHeight JumpPower MaxHealth MaxSlopeAngle MoveDirection NameDisplayDistance NameOcclusion PlatformStand"
		.. " RequiresNeck RigType RootPart SeatPart Sit TargetPoint UseJumpPower WalkSpeed WalkToPart WalkToPoint maxHealth",
	HumanoidDescription = "BackAccessory BodyTypeScale ClimbAnimation DepthScale Face FaceAccessory FallAnimation FrontAccessory GraphicTShirt"
		.. " HairAccessory HatAccessory Head HeadColor HeadScale HeightScale IdleAnimation JumpAnimation LeftArm LeftArmColor"
		.. " LeftLeg LeftLegColor MoodAnimation NeckAccessory Pants ProportionScale RightArm RightArmColor RightLeg RightLegColor"
		.. " RunAnimation Shirt ShouldersAccessory StaticFacialAnimation SwimAnimation Torso TorsoColor UseAvatarSettings"
		.. " WaistAccessory WalkAnimation WidthScale",
	HumanoidRigDescription = "Chest ChestRangeMax ChestRangeMin ChestSize ChestTposeAdjustment HeadBase HeadBaseRangeMax HeadBaseRangeMin"
		.. " HeadBaseSize HeadBaseTposeAdjustment LeftAnkle LeftAnkleRangeMax LeftAnkleRangeMin LeftAnkleSize"
		.. " LeftAnkleTposeAdjustment LeftClavicle LeftClavicleRangeMax LeftClavicleRangeMin LeftClavicleSize"
		.. " LeftClavicleTposeAdjustment LeftElbow LeftElbowRangeMax LeftElbowRangeMin LeftElbowSize LeftElbowTposeAdjustment"
		.. " LeftHip LeftHipRangeMax LeftHipRangeMin LeftHipSize LeftHipTposeAdjustment LeftKnee LeftKneeRangeMax"
		.. " LeftKneeRangeMin LeftKneeSize LeftKneeTposeAdjustment LeftShoulder LeftShoulderRangeMax LeftShoulderRangeMin"
		.. " LeftShoulderSize LeftShoulderTposeAdjustment LeftToeBase LeftToeBaseRangeMax LeftToeBaseRangeMin LeftToeBaseSize"
		.. " LeftToeBaseTposeAdjustment LeftWrist LeftWristRangeMax LeftWristRangeMin LeftWristSize LeftWristTposeAdjustment Neck"
		.. " NeckRangeMax NeckRangeMin NeckSize NeckTposeAdjustment OriginOffset RightAnkle RightAnkleRangeMax RightAnkleRangeMin"
		.. " RightAnkleSize RightAnkleTposeAdjustment RightClavicle RightClavicleRangeMax RightClavicleRangeMin RightClavicleSize"
		.. " RightClavicleTposeAdjustment RightElbow RightElbowRangeMax RightElbowRangeMin RightElbowSize"
		.. " RightElbowTposeAdjustment RightHip RightHipRangeMax RightHipRangeMin RightHipSize RightHipTposeAdjustment RightKnee"
		.. " RightKneeRangeMax RightKneeRangeMin RightKneeSize RightKneeTposeAdjustment RightShoulder RightShoulderRangeMax"
		.. " RightShoulderRangeMin RightShoulderSize RightShoulderTposeAdjustment RightToeBase RightToeBaseRangeMax"
		.. " RightToeBaseRangeMin RightToeBaseSize RightToeBaseTposeAdjustment RightWrist RightWristRangeMax RightWristRangeMin"
		.. " RightWristSize RightWristTposeAdjustment Root RootRangeMax RootRangeMin RootSize RootTposeAdjustment Spine"
		.. " SpineRangeMax SpineRangeMin SpineSize SpineTposeAdjustment Waist WaistRangeMax WaistRangeMin WaistSize"
		.. " WaistTposeAdjustment",
	InputAction = "DisplayName Enabled PreferredBinding Type",
	InputBinding = "Backward ClampMagnitudeToOne DisplayImage DisplayName Down Forward KeyCode Left PointerIndex PressedThreshold"
		.. " PrimaryModifier ReleasedThreshold ResponseCurve Right Scale SecondaryModifier Type UIButton UIModifier Up"
		.. " Vector2Scale Vector3Scale",
	InputContext = "Enabled Priority Sink",
	Model = "LevelOfDetail ModelStreamingMode PrimaryPart WorldPivot",
	Pants = "PantsTemplate PantsTemplateContent",
	Player = "AccountAge AgeChecked AutoJumpEnabled CameraMaxZoomDistance CameraMinZoomDistance CameraMode"
		.. " CanLoadCharacterAppearance Character CharacterAppearance CharacterAppearanceId DevCameraOcclusionMode"
		.. " DevComputerCameraMode DevComputerMovementMode DevEnableMouseLock DevTouchCameraMode DevTouchMovementMode"
		.. " DeviceTrustLevel DisplayName FollowUserId FrustumStreaming HasRobloxSubscription HasVerifiedBadge"
		.. " HealthDisplayDistance MembershipType NameDisplayDistance Neutral Presence ReplicationFocus RespawnLocation Team"
		.. " TeamColor User UserId userId",
	ProximityPrompt = "ActionText AutoLocalize ClickablePrompt Enabled Exclusivity GamepadKeyCode HoldDuration KeyboardKeyCode"
		.. " MaxActivationDistance MaxIndicatorDistance ObjectText RequiresLineOfSight RootLocalizationTable Style UIOffset",
	SensorBase = "UpdateType",
	Shirt = "ShirtTemplate ShirtTemplateContent",
	ShirtGraphic = "Color3 Graphic TextureContent",
	SkateboardController = "Steer Throttle",
	Skin = "SkinColor",
	SwimController = "PitchMaxTorque PitchSpeedFactor RollMaxTorque RollSpeedFactor",
	Team = "AutoAssignable AutoColorCharacters Score TeamColor",
	Tool = "CanBeDropped Enabled Grip ManualActivationOnly RequiresHandle ToolTip",
	VideoPlayer = "IsLoaded IsPlaying Looping PlaybackSpeed Resolution TimeLength TimePosition VideoContent Volume",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "Accessory", "Accessory Accoutrement" },
	{ "AccessoryDescription", "AccessoryDescription" },
	{ "Accoutrement", "Accoutrement" },
	{ "AirController", "AirController ControllerBase" },
	{ "AtmosphereSensor", "AtmosphereSensor SensorBase" },
	{ "AvatarAccessoryRules", "AvatarAccessoryRules" },
	{ "BodyColors", "BodyColors" },
	{ "BuoyancySensor", "BuoyancySensor SensorBase" },
	{ "Camera", "Camera" },
	{ "CharacterMesh", "CharacterMesh" },
	{ "ClickDetector", "ClickDetector" },
	{ "ClimbController", "ClimbController ControllerBase" },
	{ "ControllerManager", "ControllerManager" },
	{ "ControllerPartSensor", "ControllerPartSensor SensorBase" },
	{ "Dialog", "Dialog" },
	{ "DialogChoice", "DialogChoice" },
	{ "DragDetector", "DragDetector ClickDetector" },
	{ "FluidForceSensor", "FluidForceSensor SensorBase" },
	{ "GroundController", "GroundController ControllerBase" },
	{ "Hat", "Accoutrement" },
	{ "Humanoid", "Humanoid" },
	{ "HumanoidDescription", "HumanoidDescription" },
	{ "HumanoidRigDescription", "HumanoidRigDescription" },
	{ "InputAction", "InputAction" },
	{ "InputBinding", "InputBinding" },
	{ "InputContext", "InputContext" },
	{ "Pants", "Pants Clothing" },
	{ "Player", "Player" },
	{ "ProximityPrompt", "ProximityPrompt" },
	{ "Shirt", "Shirt Clothing" },
	{ "ShirtGraphic", "ShirtGraphic" },
	{ "SkateboardController", "SkateboardController" },
	{ "Skin", "Skin" },
	{ "SwimController", "SwimController ControllerBase" },
	{ "Team", "Team" },
	{ "Tool", "Tool BackpackItem Model" },
	{ "VideoPlayer", "VideoPlayer" },
	{ "ViewportCamera", "Camera" },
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
