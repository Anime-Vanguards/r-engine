-- Model:ScaleTo beyond the parts: which properties of constraints, movers, forces, detectors, GUIs, sounds, effects, a Humanoid and a
-- Tool it scales and by which power of the ratio, and the scale as a float. Each class is made in a model and read after ScaleTo(2),
-- ScaleTo(0.5) and ScaleTo(1); a property that stays is printed as kept. Then the order in which Changed names what one ScaleTo
-- scaled ("order"), a Tool, a Flag and a ProceduralModel scaled themselves ("itself"), some values to the last bit at scales as far as a
-- float goes ("exact"), and when a model goes back to the value it scaled and when it starts from the one it reads ("back").
-- members: Model:ScaleTo, Model:GetScale, Humanoid.WalkSpeed, Humanoid.JumpPower, Humanoid.HipHeight, LinearVelocity.VectorVelocity
-- members: LinearVelocity.MaxForce, AlignPosition.MaxForce, VectorForce.Force, SpringConstraint.Stiffness, SpringConstraint.Damping
-- members: ProximityPrompt.MaxActivationDistance, Sound.RollOffMinDistance
-- members: Sound.RollOffMaxDistance, Tool.Grip, Fire.Size, Smoke.Size
local function G(Value)
	return string.format("%.5g", Value)
end
local function Show(Value)
	if typeof(Value) == "Vector3" then
		return `{G(Value.X)},{G(Value.Y)},{G(Value.Z)}`
	elseif typeof(Value) == "Vector2" then
		return `{G(Value.X)},{G(Value.Y)}`
	elseif typeof(Value) == "CFrame" then
		return `{G(Value.X)},{G(Value.Y)},{G(Value.Z)} turned {G(Value.RightVector.Y)}`
	end
	return G(Value)
end
local Vector, Turned = Vector3.new(2, 3, 4), CFrame.new(2, 3, 4) * CFrame.Angles(0, 0, 0.5)
local Model = Instance.new("Model")
local Holder = Instance.new("Part")
Holder.Anchored = true
Holder.CFrame = CFrame.new(0, 3000, 0)
Holder.Parent = Model
Model.PrimaryPart = Holder
Model.Parent = workspace
local function Member(ClassName, Values)
	local Object = Instance.new(ClassName)
	for _, Pair in Values do
		(Object :: any)[Pair[1]] = Pair[2]
	end
	Object.Parent = Holder
	local Lines = {}
	for _, Pair in Values do
		Lines[Pair[1]] = { Show((Object :: any)[Pair[1]]) }
	end
	P.sync()
	local Order = {}
	local Heard = Object.Changed:Connect(function(Name)
		if Lines[Name] and not table.find(Order, Name) then
			table.insert(Order, Name)
		end
	end)
	for _, Scale in { 2, 0.5, 1 } do
		Model:ScaleTo(Scale)
		for _, Pair in Values do
			table.insert(Lines[Pair[1]], Show((Object :: any)[Pair[1]]))
		end
	end
	P.sync()
	Heard:Disconnect()
	if #Order > 1 then
		print(ClassName, "order", table.concat(Order, " "))
	end
	for _, Pair in Values do
		local Line = Lines[Pair[1]]
		print(ClassName, Pair[1], if Line[1] == Line[2] and Line[1] == Line[3] and Line[1] == Line[4] then "kept" else table.concat(Line, " | "))
	end
	Object:Destroy()
end

-- constraints
Member("AlignPosition", { { "MaxForce", 3 }, { "MaxVelocity", 3 }, { "MaxAxesForce", Vector }, { "Responsiveness", 10 }, { "Position", Vector } })
Member("AlignOrientation", { { "MaxTorque", 3 }, { "MaxAngularVelocity", 3 }, { "Responsiveness", 10 } })
Member("LinearVelocity", { { "MaxForce", 3 }, { "VectorVelocity", Vector }, { "LineVelocity", 3 }, { "PlaneVelocity", Vector2.new(2, 3) }, { "MaxAxesForce", Vector }, { "MaxPlanarAxesForce", Vector2.new(2, 3) } })
Member("AngularVelocity", { { "AngularVelocity", Vector }, { "MaxTorque", 3 } })
Member("VectorForce", { { "Force", Vector } })
Member("Torque", { { "Torque", Vector } })
Member("LineForce", { { "Magnitude", 3 }, { "MaxForce", 3 } })
Member("SpringConstraint", { { "FreeLength", 3 }, { "MinLength", 1 }, { "MaxLength", 5 }, { "Radius", 0.5 }, { "Thickness", 0.25 }, { "Stiffness", 100 }, { "Damping", 10 }, { "MaxForce", 1000 }, { "Coils", 3 } })
Member("TorsionSpringConstraint", { { "Radius", 0.5 }, { "Stiffness", 100 }, { "Damping", 10 }, { "MaxTorque", 1000 } })
Member("RopeConstraint", { { "Length", 5 }, { "Thickness", 0.25 }, { "WinchForce", 100 }, { "WinchSpeed", 2 }, { "WinchTarget", 5 }, { "Restitution", 0.5 } })
Member("RodConstraint", { { "Length", 5 }, { "Thickness", 0.25 } })
Member("BallSocketConstraint", { { "Radius", 0.5 }, { "MaxFrictionTorque", 10 }, { "UpperAngle", 45 } })
Member("HingeConstraint", { { "Radius", 0.5 }, { "MotorMaxTorque", 10 }, { "ServoMaxTorque", 10 }, { "AngularVelocity", 3 }, { "AngularSpeed", 3 } })
Member("UniversalConstraint", { { "Radius", 0.5 } })
Member("PrismaticConstraint", { { "LowerLimit", 1 }, { "UpperLimit", 6 }, { "Size", 0.5 }, { "Speed", 2 }, { "Velocity", 2 }, { "TargetPosition", 3 }, { "MotorMaxForce", 10 }, { "ServoMaxForce", 10 }, { "MotorMaxAcceleration", 50 } })
Member("CylindricalConstraint", { { "LowerLimit", 1 }, { "UpperLimit", 6 }, { "Size", 0.5 }, { "Speed", 2 }, { "Velocity", 2 }, { "TargetPosition", 3 }, { "MotorMaxForce", 10 }, { "ServoMaxForce", 10 }, { "MotorMaxTorque", 10 }, { "ServoMaxTorque", 10 } })
Member("AnimationConstraint", { { "MaxForce", 10 }, { "MaxTorque", 10 }, { "Transform", Turned } })
Member("Motor6D", { { "C0", Turned }, { "C1", Turned }, { "Transform", Turned } })
-- the old movers
Member("BodyVelocity", { { "Velocity", Vector }, { "MaxForce", Vector }, { "P", 100 } })
Member("BodyPosition", { { "Position", Vector }, { "MaxForce", Vector }, { "P", 100 }, { "D", 10 } })
Member("BodyGyro", { { "MaxTorque", Vector }, { "P", 100 }, { "D", 10 } })
Member("BodyAngularVelocity", { { "AngularVelocity", Vector }, { "MaxTorque", Vector }, { "P", 100 } })
Member("BodyForce", { { "Force", Vector } })
Member("BodyThrust", { { "Force", Vector }, { "Location", Vector } })
Member("RocketPropulsion", { { "MaxSpeed", 30 }, { "MaxThrust", 40 }, { "MaxTorque", Vector }, { "ThrustP", 5 }, { "ThrustD", 10 }, { "TurnP", 30 }, { "TurnD", 50 }, { "CartoonFactor", 0.5 }, { "TargetOffset", Vector }, { "TargetRadius", 4 } })
-- reach
Member("ClickDetector", { { "MaxActivationDistance", 32 } })
Member("ProximityPrompt", { { "MaxActivationDistance", 10 }, { "HoldDuration", 1 }, { "MaxIndicatorDistance", 20 } })
Member("DragDetector", { { "MaxActivationDistance", 32 }, { "MaxDragTranslation", Vector }, { "MinDragTranslation", Vector3.new(-1, -1, -1) }, { "DragFrame", Turned }, { "MaxForce", 100 } })
Member("BillboardGui", { { "MaxDistance", 100 }, { "DistanceLowerLimit", 3 }, { "DistanceUpperLimit", 50 }, { "DistanceStep", 2 }, { "StudsOffset", Vector }, { "ExtentsOffset", Vector }, { "SizeOffset", Vector2.new(2, 3) }, { "StudsOffsetWorldSpace", Vector }, { "ExtentsOffsetWorldSpace", Vector } })
Member("SurfaceGui", { { "PixelsPerStud", 50 }, { "ZOffset", 1 }, { "MaxDistance", 100 }, { "ToolPunchThroughDistance", 5 } })
Member("SurfaceGui", { { "PixelsPerStud", 1.5 } })
Member("Sound", { { "RollOffMinDistance", 10 }, { "RollOffMaxDistance", 100 }, { "Volume", 0.5 } })
Member("VideoFrame", { { "RollOffMinDistance", 10 }, { "RollOffMaxDistance", 100 } })
Member("Dialog", { { "TriggerOffset", Vector }, { "ConversationDistance", 25 } })
-- effects, past the range a write is held in and back
Member("Fire", { { "Size", 20 }, { "Heat", -20 } })
Member("Smoke", { { "Size", 60 }, { "RiseVelocity", 20 } })
Member("Smoke", { { "Size", 0.125 } })
Member("Explosion", { { "BlastRadius", 80 }, { "BlastPressure", 1000 } })
for _, Name in { "PointLight", "SpotLight", "SurfaceLight" } do
	Member(Name, { { "Range", 20 } })
end
Member("FileMesh", { { "Scale", Vector }, { "Offset", Vector } })
Member("Bone", { { "CFrame", Turned }, { "Transform", Turned } })
-- adornments
Member("BoxHandleAdornment", { { "Size", Vector }, { "CFrame", Turned } })
Member("SphereHandleAdornment", { { "Radius", 3 } })
Member("CylinderHandleAdornment", { { "Radius", 3 }, { "InnerRadius", 1 }, { "Height", 4 } })
Member("ConeHandleAdornment", { { "Radius", 3 }, { "Height", 4 } })
Member("LineHandleAdornment", { { "Length", 5 }, { "Thickness", 2 } })
Member("ImageHandleAdornment", { { "Size", Vector2.new(2, 3) } })
Member("PyramidHandleAdornment", { { "Size", 3 }, { "Height", 4 } })
Member("WireframeHandleAdornment", { { "Scale", Vector }, { "Thickness", 2 } })
Member("SelectionBox", { { "LineThickness", 0.25 } })
-- characters
Member("Humanoid", { { "WalkSpeed", 16 }, { "HipHeight", 2 }, { "JumpHeight", 8 }, { "JumpPower", 50 }, { "CameraOffset", Vector }, { "NameDisplayDistance", 100 }, { "HealthDisplayDistance", 100 }, { "MaxHealth", 100 } })
for _, Name in { "Tool", "Flag" } do
	Member(Name, { { "Grip", Turned } })
end
for _, Name in { "Accessory", "Accoutrement", "Hat" } do
	Member(Name, { { "AttachmentPoint", Turned } })
end
Member("ControllerManager", { { "BaseMoveSpeed", 16 }, { "BaseTurnSpeed", 8 } })
Member("GroundController", { { "GroundOffset", 2 }, { "StandForce", 100 }, { "StandSpeed", 10 }, { "BalanceMaxTorque", 10 }, { "Friction", 2 } })
Member("AirController", { { "LinearImpulse", Vector }, { "MoveMaxForce", 10 }, { "TurnMaxTorque", 10 }, { "BalanceMaxTorque", 10 } })
Member("ClimbController", { { "MoveMaxForce", 10 }, { "BalanceMaxTorque", 10 } })
Member("SwimController", { { "PitchMaxTorque", 10 }, { "RollMaxTorque", 10 } })
Member("ControllerPartSensor", { { "SearchDistance", 2 }, { "LadderSearchHeight", 3 }, { "LadderSearchOffset", 2 } })
Member("IKControl", { { "Offset", Turned }, { "EndEffectorOffset", Turned }, { "Weight", 0.5 } })
Member("VehicleSeat", { { "MaxSpeed", 25 }, { "Torque", 10 }, { "TurnSpeed", 1 } })
Member("ProceduralModel", { { "Size", Vector } })
local Fingers, Joints = {}, {}
for _, Name in { "Index", "Middle", "Pinky", "Ring", "Thumb" } do
	table.insert(Fingers, { Name .. "Range", Vector })
	for Joint = 1, 3 do
		table.insert(Fingers, { `{Name}{Joint}TposeAdjustment`, Turned })
	end
end
for _, Name in { "Chest", "HeadBase", "Neck", "Root", "Spine", "Waist" } do
	table.insert(Joints, { Name .. "TposeAdjustment", Turned })
end
for _, Name in { "Ankle", "Clavicle", "Elbow", "Hip", "Knee", "Shoulder", "ToeBase", "Wrist" } do
	table.insert(Joints, { `Left{Name}TposeAdjustment`, Turned })
	table.insert(Joints, { `Right{Name}TposeAdjustment`, Turned })
end
Member("DigitsRigDescription", Fingers)
Member("HumanoidRigDescription", Joints)

-- the scaled model itself
for _, Name in { "Tool", "Flag", "ProceduralModel" } do
	local Itself: any = Instance.new(Name)
	local Property = if Name == "ProceduralModel" then "Size" else "Grip"
	Itself[Property] = if Name == "ProceduralModel" then Vector else Turned
	local Line = { Show(Itself[Property]) }
	for _, Scale in { 2, 0.5, 1 } do
		Itself:ScaleTo(Scale)
		table.insert(Line, Show(Itself[Property]))
	end
	print("itself", Name, Property, table.concat(Line, " | "))
	Itself:Destroy()
end

-- to the last bit
local Exact = {
	{ "SpringConstraint", "FreeLength", 3 },
	{ "SpringConstraint", "MaxLength", 5 },
	{ "SpringConstraint", "Radius", 0.7 },
	{ "SpringConstraint", "Damping", 3 },
	{ "SpringConstraint", "Stiffness", 3 },
	{ "SpringConstraint", "MaxForce", 3 },
	{ "RodConstraint", "Length", 5 },
	{ "LinearVelocity", "MaxForce", 3 },
	{ "LinearVelocity", "LineVelocity", 3 },
	{ "AngularVelocity", "MaxTorque", 3 },
	{ "TorsionSpringConstraint", "Stiffness", 3 },
	{ "Humanoid", "JumpPower", 50 },
	{ "Humanoid", "WalkSpeed", 3 },
	{ "SurfaceGui", "PixelsPerStud", 1.5 },
	{ "Explosion", "BlastRadius", 80 },
	{ "Fire", "Size", 20 },
}
local function Made(Case)
	local Object: any = Instance.new(Case[1])
	Object[Case[2]] = Case[3]
	return Object
end
for _, Scales in { { 0.01, 0.1, 1 }, { 1.7, 1, 1e-20, 1 }, { 30, 1 } } do
	for _, Case in Exact do
		local Object = Made(Case)
		Object.Parent = Holder
		local Line = {}
		for _, Scale in Scales do
			Model:ScaleTo(Scale)
			table.insert(Line, `{Scale}: {P.num(Object[Case[2]])}`)
		end
		print("exact", Case[1], Case[2], table.concat(Line, ", "))
		Object:Destroy()
	end
end

-- back at 1 from 0.01 (from 1.7 for the last bits), once something came between
local Between = {
	{ "nothing", function() end },
	{ "the same value written", function(Object, Property)
		Object[Property] = Object[Property]
	end },
	{ "another value written", function(Object, Property)
		Object[Property] = 0.5
	end },
	{ "another property written", function(Object)
		Object.Name = "Other"
	end },
	{ "a clone", function(_, _, Outer)
		return Outer:Clone()
	end },
	{ "out of the model and in", function(Object)
		local Part = Object.Parent
		Object.Parent = nil
		P.sync()
		Object.Parent = Part
	end },
	{ "the model out of the Workspace and in", function(_, _, Outer)
		Outer.Parent = nil
		Outer.Parent = workspace
	end },
	{ "its inner model scaled to 1", function(_, _, Outer)
		return Outer.Inner
	end },
	{ "its inner model scaled to 2", function(_, _, Outer)
		Outer.Inner:ScaleTo(2)
	end },
}
for _, Case in { Exact[1], Exact[4], Exact[8], Exact[13], Exact[15], Exact[16] } do
	for _, Step in Between do
		local Line = {}
		for _, Scale in { 0.01, 1.7 } do
			local Outer, Inner, Part = Instance.new("Model"), Instance.new("Model"), Instance.new("Part")
			Part.Anchored, Inner.Name = true, "Inner"
			Made(Case).Parent = Part
			Part.Parent, Inner.Parent, Outer.Parent = Inner, Outer, workspace
			Outer:ScaleTo(Scale)
			local Scaled = Step[2](Part:FindFirstChildOfClass(Case[1]), Case[2], Outer) or Outer
			Scaled:ScaleTo(1)
			local Object: any = Scaled:FindFirstChildWhichIsA(Case[1], true)
			table.insert(Line, P.num(Object[Case[2]]))
			Scaled:Destroy()
			Outer:Destroy()
		end
		print("back", Case[1], Case[2], `{Step[1]}:`, table.concat(Line, " | "))
	end
end
-- a value put into a model that has a scale already
for _, Case in Exact do
	local Line = {}
	for _, Scale in { 1.7, 0.01, 30 } do
		local Outer, Part = Instance.new("Model"), Instance.new("Part")
		Part.Parent = Outer
		Outer:ScaleTo(Scale)
		local Object = Made(Case)
		Object.Parent = Part
		Outer:ScaleTo(1)
		table.insert(Line, P.num(Object[Case[2]]))
		Outer:ScaleTo(0.37)
		table.insert(Line, P.num(Object[Case[2]]))
		Outer:Destroy()
	end
	print("put in", Case[1], Case[2], table.concat(Line, " | "))
end

-- a character's scale values (its BodyTypeScale and BodyProportionScale stay)
local Rig = Instance.new("Model")
local Humanoid = Instance.new("Humanoid")
Humanoid.Parent = Rig
for _, Name in { "BodyWidthScale", "BodyHeightScale", "BodyDepthScale", "HeadScale", "BodyTypeScale", "BodyProportionScale", "Other" } do
	local Value = Instance.new("NumberValue")
	Value.Name, Value.Value, Value.Parent = Name, 0.75, Humanoid
end
local Loose = Instance.new("NumberValue")
Loose.Name, Loose.Value, Loose.Parent = "HeadScale", 0.75, Rig
Rig:ScaleTo(2)
for _, Value in Humanoid:GetChildren() do
	print("value", Value.Name, G((Value :: any).Value))
end
print("value beside the Humanoid", G(Loose.Value))
Rig:Destroy()

-- a scale is a float
Model:ScaleTo(0.1)
print("scale", P.num(Model:GetScale()))
for _, Scale in { 1e-46, 1e-50, 1e39, 1e300 } do
	print("scale", Scale, P.try(function()
		Model:ScaleTo(Scale)
	end), P.num(Model:GetScale()))
end
Model:Destroy()
