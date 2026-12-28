-- The number properties studio_property_limits.luau leaves out, in the same form: what each reads after a write of -1e9, -1, 0, 0.75,
-- 1e9, infinity, minus infinity, not-a-number and 1e300 (past a float32's range), each into a new instance: "=" where it reads as
-- written, "left" where one that held another value goes on holding it. The controllers' speeds and the sensor's distance are here
-- once more for 1e300, and so is one that takes an infinity. A NumberRange is written with the number at both ends; the sliding
-- constraints' own are on a PrismaticConstraint.
-- members: MaterialVariant.EmissiveStrength
local Lists = {
	{ "VideoPlayer", "PlaybackSpeed Volume" },
	{ "AnimationConstraint", "AngularDamping AngularStrength LinearDamping LinearStrength MaxForce MaxTorque" },
	{ "BillboardGui", "DistanceStep" },
	{ "ControllerPartSensor", "LadderSearchHeight LadderSearchOffset SearchDistance" },
	{ "CylindricalConstraint", "AngularSpeed MotorMaxTorque ServoMaxTorque AngularResponsiveness MotorMaxAngularAcceleration" },
	{ "DragDetector", "MaxForce MaxTorque TrackballRadialPullFactor TrackballRollFactor MaxDragAngle MinDragAngle" },
	{ "HingeConstraint", "Radius AngularSpeed" },
	{ "RodConstraint", "Thickness" },
	{ "RopeConstraint", "Thickness WinchForce WinchTarget" },
	{ "PrismaticConstraint", "MotorMaxAcceleration MotorMaxForce ServoMaxForce Size Speed" },
	{ "SpringConstraint", "Radius Thickness" },
	{ "TorsionSpringConstraint", "Damping MaxTorque Radius" },
	{ "UIDragDetector", "SelectionModeRotateSpeed" },
	{ "UniversalConstraint", "Radius" },
	{ "HapticEffect", "Radius" },
	{ "SkateboardPlatform", "Steer Throttle" },
	{ "Part", "CollisionGroupId" },
	{ "PyramidHandleAdornment", "Sides" },
	{ "Explosion", "LocalTransparencyModifier" },
	{ "Fire", "LocalTransparencyModifier" },
	{ "Smoke", "LocalTransparencyModifier" },
	{ "Sparkles", "LocalTransparencyModifier" },
	{ "ColorCorrectionEffect", "ColorLutIntensity" },
	{ "InputActionLabel", "ImageTransparency TextTransparency TextSize" },
	{ "VideoDisplay", "VideoTransparency" },
	{ "AirController", "BalanceMaxTorque BalanceSpeed MoveMaxForce TurnMaxTorque TurnSpeedFactor" },
	{ "ClimbController", "AccelerationTime BalanceMaxTorque BalanceSpeed MoveMaxForce" },
	{ "ControllerManager", "BaseMoveSpeed BaseTurnSpeed" },
	{ "GroundController", "AccelerationTime BalanceMaxTorque BalanceSpeed DecelerationTime GroundOffset StandSpeed TurnSpeedFactor AccelerationLean MoveSpeedFactor" },
	{ "SwimController", "AccelerationTime PitchMaxTorque PitchSpeedFactor RollMaxTorque RollSpeedFactor" },
	{ "WireframeHandleAdornment", "Thickness" },
	{ "AudioChorus", "Depth Mix Rate" },
	{ "AudioDistortion", "Level" },
	{ "AudioFlanger", "Mix Rate Depth" },
	{ "AudioTremolo", "Depth Duty Shape Square Frequency Skew" },
	{ "Sound", "EmitterSize MaxDistance MinDistance" },
	{ "VideoFrame", "RollOffMaxDistance RollOffMinDistance" },
	{ "AudioEcho", "DryLevel WetLevel RampTime" },
	{ "AudioDeviceInput", "Volume" },
	{ "AudioTextToSpeech", "Volume PlaybackSpeed Speed Pitch" },
	{ "AudioWindSynthesizer", "Volume" },
	{ "MaterialVariant", "EmissiveStrength" },
	{ "TerrainDetail", "EmissiveStrength" },
	{ "AudioGate", "Attack Release Threshold" },
	{ "AudioCompressor", "MakeupGain Attack Release" },
	{ "WrapLayer", "Puffiness" },
	{ "CylinderHandleAdornment", "Angle" },
	{ "AudioLimiter", "MaxLevel Release" },
	{ "AudioFilter", "Q" },
	{ "TextGenerator", "TopP" },
	{ "FaceControls", "ChinRaiser ChinRaiserUpperLip Corrugator EyesLookDown EyesLookLeft" },
	{ "FaceControls", "EyesLookRight EyesLookUp FlatPucker Funneler JawLeft" },
	{ "FaceControls", "JawRight LeftBrowLowerer LeftCheekPuff LeftCheekRaiser LeftDimpler" },
	{ "FaceControls", "LeftEyeUpperLidRaiser LeftInnerBrowRaiser LeftLipCornerDown LeftLipCornerPuller LeftLipStretcher" },
	{ "FaceControls", "LeftLowerLipDepressor LeftNoseWrinkler LeftOuterBrowRaiser LeftUpperLipRaiser LipPresser" },
	{ "FaceControls", "LipsTogether LowerLipSuck MouthLeft Pucker RightBrowLowerer" },
	{ "FaceControls", "RightCheekPuff RightCheekRaiser RightDimpler RightEyeClosed RightEyeUpperLidRaiser" },
	{ "FaceControls", "RightInnerBrowRaiser RightLipCornerDown RightLipCornerPuller RightLipStretcher RightLowerLipDepressor" },
	{ "FaceControls", "RightNoseWrinkler RightOuterBrowRaiser RightUpperLipRaiser TongueDown TongueOut" },
	{ "FaceControls", "TongueUp UpperLipSuck" },
}
local Numbers = { -1e9, -1, 0, 0.75, 1e9, math.huge, -math.huge, 0 / 0, 1e300 }
local function Show(Value)
	return if typeof(Value) == "NumberRange" then P.f32s(Value.Min, Value.Max) else P.f32(Value)
end
local function Written(Object, Name, Number)
	local Value = Number
	local Ok, Problem = pcall(function()
		if typeof(Object[Name]) == "NumberRange" then
			Value = NumberRange.new(Number)
		end
		Object[Name] = Value
	end)
	return if Ok then Show(Object[Name]) else P.err(Problem), Show(Value)
end
for _, List in Lists do
	local Class, Names = List[1], List[2]
	for Name in string.gmatch(Names, "%w+") do
		local Made, Why = pcall(function()
			return (Instance.new(Class) :: any)[Name]
		end)
		if not Made then
			print(`{Class}.{Name}`, P.err(Why))
			continue
		end
		local Out = {}
		for Index, Number in Numbers do
			local Object, Holder = Instance.new(Class) :: any, Instance.new(Class) :: any
			local First, Held = Show(Object[Name]), nil
			for _, Prior in { 1, 0.5, 2 } do
				Held = Written(Holder, Name, Prior)
				if Held ~= First then
					break
				end
			end
			local Read, Given = Written(Object, Name, Number)
			local Left = Read == First and Held ~= First and Written(Holder, Name, Number) == Held
			table.insert(Out, if Left then "left" elseif Read == Given then "=" else Read)
		end
		print(`{Class}.{Name}`, table.concat(Out, " | "))
	end
end
