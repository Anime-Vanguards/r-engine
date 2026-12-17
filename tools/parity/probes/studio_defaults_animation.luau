-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	Animation = "AnimationContent AnimationId",
	AnimationClip = "Length Loop Priority",
	AnimationNodeDefinition = "NodeId NodeType",
	AnimationPlayer = "AnimationContent AutoPlay Enabled IsPlaying Loop Speed TimePosition",
	AnimationValueNodeDefinition = "NodeId NodeType",
	Animator = "EvaluationThrottled PreferLodEnabled",
	AvatarAnimationRules = "AnimationPacksMode ClimbAnimationOverride FallAnimationOverride IdleAltAnimationOverride IdleAnimationOverride"
		.. " JumpAnimationOverride MoodAnimationOverride RunAnimationOverride SwimAnimationOverride SwimIdleAnimationOverride"
		.. " WalkAnimationOverride",
	CompositeValueCurve = "CurveType",
	EulerRotationCurve = "RotationOrder",
	FaceControls = "ChinRaiser ChinRaiserUpperLip Corrugator EyesLookDown EyesLookLeft EyesLookRight EyesLookUp FlatPucker Funneler"
		.. " JawDrop JawLeft JawRight LeftBrowLowerer LeftCheekPuff LeftCheekRaiser LeftDimpler LeftEyeClosed"
		.. " LeftEyeUpperLidRaiser LeftInnerBrowRaiser LeftLipCornerDown LeftLipCornerPuller LeftLipStretcher"
		.. " LeftLowerLipDepressor LeftNoseWrinkler LeftOuterBrowRaiser LeftUpperLipRaiser LipPresser LipsTogether LowerLipSuck"
		.. " MouthLeft MouthRight Pucker RightBrowLowerer RightCheekPuff RightCheekRaiser RightDimpler RightEyeClosed"
		.. " RightEyeUpperLidRaiser RightInnerBrowRaiser RightLipCornerDown RightLipCornerPuller RightLipStretcher"
		.. " RightLowerLipDepressor RightNoseWrinkler RightOuterBrowRaiser RightUpperLipRaiser TongueDown TongueOut TongueUp"
		.. " UpperLipSuck",
	FloatCurve = "Length",
	IKControl = "ChainRoot Enabled EndEffector EndEffectorOffset Offset Pole Priority SmoothTime Target Type Weight",
	Keyframe = "Time",
	KeyframeMarker = "Value",
	MarkerCurve = "Length",
	NumberPose = "Value",
	Pose = "CFrame MaskWeight",
	PoseBase = "EasingDirection EasingStyle Weight",
	RotationCurve = "Length",
	ValueCurve = "Length ValueType",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "Animation", "Animation" },
	{ "AnimationNodeDefinition", "AnimationNodeDefinition" },
	{ "AnimationPlayer", "AnimationPlayer" },
	{ "AnimationValueNodeDefinition", "AnimationValueNodeDefinition" },
	{ "Animator", "Animator" },
	{ "AvatarAnimationRules", "AvatarAnimationRules" },
	{ "CompositeValueCurve", "CompositeValueCurve" },
	{ "CurveAnimation", "AnimationClip" },
	{ "EulerRotationCurve", "EulerRotationCurve" },
	{ "FaceControls", "FaceControls" },
	{ "FloatCurve", "FloatCurve" },
	{ "IKControl", "IKControl" },
	{ "Keyframe", "Keyframe" },
	{ "KeyframeMarker", "KeyframeMarker" },
	{ "KeyframeSequence", "AnimationClip" },
	{ "MarkerCurve", "MarkerCurve" },
	{ "NumberPose", "NumberPose PoseBase" },
	{ "Pose", "Pose PoseBase" },
	{ "RotationCurve", "RotationCurve" },
	{ "ValueCurve", "ValueCurve" },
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
