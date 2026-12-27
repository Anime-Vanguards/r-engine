-- The ends a number property keeps a written value between: each line is one property, with what it reads after a write of -1e9, -1, 0,
-- 0.75, 1e9, infinity, minus infinity and not-a-number, each into a new instance: "=" where it reads as written, "left" where one that
-- held another value goes on holding it. A Vector3 is written with the number on every axis. Then an InputBinding's two thresholds
-- after each of a row of writes, with what fired Changed.
-- members: Humanoid.WalkSpeed, Humanoid.JumpPower, Humanoid.JumpHeight, Humanoid.HipHeight, Humanoid.MaxSlopeAngle
-- members: AlignPosition.MaxForce, AlignPosition.MaxAxesForce, AlignPosition.MaxVelocity, AlignOrientation.MaxTorque
-- members: AlignOrientation.MaxAngularVelocity, AngularVelocity.MaxTorque, SpringConstraint.Stiffness, SpringConstraint.Damping
-- members: SpringConstraint.FreeLength, RopeConstraint.Length, RodConstraint.Length, HingeConstraint.MotorMaxTorque
-- members: HingeConstraint.AngularSpeed, HingeConstraint.MotorMaxAcceleration, HingeConstraint.AngularResponsiveness
-- members: BallSocketConstraint.MaxFrictionTorque, ParticleEmitter.Brightness, Beam.Width0, Beam.Segments, Beam.TextureLength
-- members: Trail.MinLength, Trail.TextureLength, PointLight.Range, SpotLight.Range, SurfaceLight.Range, Atmosphere.Density
-- members: Atmosphere.Haze, Atmosphere.Glare, Atmosphere.Offset, DepthOfFieldEffect.FocusDistance, DepthOfFieldEffect.InFocusRadius
-- members: DepthOfFieldEffect.NearIntensity, Sky.MoonAngularSize
-- members: SurfaceAppearance.EmissiveStrength
-- members: GroundController.Friction
local Lists = {
	{ "Humanoid", "WalkSpeed JumpPower JumpHeight HipHeight MaxSlopeAngle NameDisplayDistance HealthDisplayDistance" },
	{ "Part", "Elasticity Friction LocalTransparencyModifier" },
	{ "Decal", "LocalTransparencyModifier" },
	{ "AlignPosition", "MaxForce MaxAxesForce MaxVelocity Responsiveness" },
	{ "AlignOrientation", "MaxTorque MaxAngularVelocity" },
	{ "AngularVelocity", "MaxTorque" },
	{ "LineForce", "MaxForce" },
	{ "SpringConstraint", "Stiffness Damping FreeLength MinLength MaxLength MaxForce" },
	{ "RopeConstraint", "Length WinchSpeed WinchResponsiveness" },
	{ "RodConstraint", "Length" },
	{ "HingeConstraint", "MotorMaxTorque AngularSpeed MotorMaxAcceleration AngularResponsiveness ServoMaxTorque" },
	{ "BallSocketConstraint", "MaxFrictionTorque Radius" },
	{ "TorsionSpringConstraint", "Coils Stiffness" },
	{ "ParticleEmitter", "Brightness FlipbookSizeX FlipbookSizeY LocalTransparencyModifier" },
	{ "Beam", "Width0 Width1 Segments TextureLength LocalTransparencyModifier" },
	{ "Trail", "MinLength MaxLength TextureLength LocalTransparencyModifier" },
	{ "PointLight", "Range" },
	{ "SpotLight", "Range" },
	{ "SurfaceLight", "Range" },
	{ "Atmosphere", "Density Offset Haze Glare StartDistance" },
	{ "Clouds", "Density" },
	{ "DepthOfFieldEffect", "FocusDistance InFocusRadius NearIntensity FarIntensity" },
	{ "Sky", "MoonAngularSize" },
	{ "SurfaceAppearance", "EmissiveStrength" },
	{ "BillboardGui", "Brightness DistanceLowerLimit" },
	{ "SurfaceGui", "Brightness PixelsPerStud MaxDistance" },
	{ "Texture", "Rotation" },
	{ "FaceControls", "JawDrop LeftEyeClosed MouthRight" },
	{ "Sound", "RollOffMinDistance RollOffMaxDistance" },
	{ "AudioPitchShifter", "Pitch" },
	{ "AudioCompressor", "Threshold Ratio" },
	{ "AudioEcho", "DelayTime Feedback" },
	{ "AudioFilter", "Frequency Gain" },
	{ "AudioEqualizer", "HighGain" },
	{ "GroundController", "Friction FrictionWeight MoveSpeedFactor StandForce" },
	{ "ControllerManager", "BaseMoveSpeed" },
	{ "ControllerPartSensor", "SearchDistance" },
	{ "InputBinding", "PressedThreshold ReleasedThreshold ResponseCurve" },
	{ "WrapLayer", "TargetShaping" },
	{ "VideoFrame", "Volume" },
	{ "TextGenerator", "Temperature" },
	{ "UIStroke", "ZIndex Thickness" },
	{ "Path2D", "Thickness" },
}
local Numbers = { -1e9, -1, 0, 0.75, 1e9, math.huge, -math.huge, 0 / 0 }
local function Show(Value)
	return if typeof(Value) == "Vector3" then P.f32s(Value.X, Value.Y, Value.Z) else P.f32(Value)
end
local function Written(Object, Name, Number)
	local Value = if typeof(Object[Name]) == "Vector3" then Vector3.one * Number else Number
	local Ok, Problem = pcall(function()
		Object[Name] = Value
	end)
	return if Ok then Show(Object[Name]) else P.err(Problem), Show(Value)
end
for _, List in Lists do
	local Class, Names = List[1], List[2]
	for Name in string.gmatch(Names, "%w+") do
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
for _, Writes in {
	{ "P 0.1", "P 0.8", "R 0.7", "R 0.9", "P 0.3", "P -1", "P 2" },
	{ "R 0.7", "P 0.6", "P 1", "R -1", "R 2" },
	{ "P nan", "R 0.7", "P 0.5" },
	{ "R nan", "P 0.1" },
} do
	local Binding, Fired, Out = Instance.new("InputBinding"), {}, {}
	for _, Name in { "PressedThreshold", "ReleasedThreshold" } do
		(Binding :: any):GetPropertyChangedSignal(Name):Connect(function()
			table.insert(Fired, string.sub(Name, 1, 1))
		end)
	end
	for _, Write in Writes do
		local Which, Number = string.match(Write, "(%a) (.+)")
		local Name = if Which == "P" then "PressedThreshold" else "ReleasedThreshold"
		(Binding :: any)[Name] = if Number == "nan" then 0 / 0 else tonumber(Number)
		table.insert(Out, `{Write}: {P.f32(Binding.PressedThreshold)} {P.f32(Binding.ReleasedThreshold)}`)
	end
	task.wait()
	print("thresholds", table.concat(Out, " | "), "fired", table.concat(Fired, ""))
end
