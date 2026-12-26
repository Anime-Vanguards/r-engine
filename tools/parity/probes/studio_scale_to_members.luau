-- Model:ScaleTo beyond the parts: which properties of constraints, movers, forces, detectors, GUIs, sounds, effects, a Humanoid and a
-- Tool it scales and by which power of the ratio, and the scale as a float. Each class is made in a model and read after ScaleTo(2),
-- ScaleTo(0.5) and ScaleTo(1); a property that stays is printed as kept.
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
	for _, Scale in { 2, 0.5, 1 } do
		Model:ScaleTo(Scale)
		for _, Pair in Values do
			table.insert(Lines[Pair[1]], Show((Object :: any)[Pair[1]]))
		end
	end
	for _, Pair in Values do
		local Line = Lines[Pair[1]]
		print(ClassName, Pair[1], if Line[1] == Line[2] and Line[1] == Line[3] and Line[1] == Line[4] then "kept" else table.concat(Line, " | "))
	end
	Object:Destroy()
end

-- constraints
Member("AlignPosition", { { "MaxForce", 3 }, { "MaxVelocity", 3 }, { "MaxAxesForce", Vector }, { "Responsiveness", 10 } })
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
Member("RocketPropulsion", { { "MaxSpeed", 30 }, { "MaxThrust", 40 }, { "MaxTorque", Vector }, { "ThrustP", 5 }, { "ThrustD", 10 }, { "TurnP", 30 }, { "TurnD", 50 }, { "CartoonFactor", 0.5 } })
-- reach
Member("ClickDetector", { { "MaxActivationDistance", 32 } })
Member("ProximityPrompt", { { "MaxActivationDistance", 10 }, { "HoldDuration", 1 } })
Member("DragDetector", { { "MaxActivationDistance", 32 }, { "MaxDragTranslation", Vector }, { "MinDragTranslation", Vector3.new(-1, -1, -1) }, { "DragFrame", Turned }, { "MaxForce", 100 } })
Member("BillboardGui", { { "MaxDistance", 100 }, { "DistanceLowerLimit", 3 }, { "DistanceUpperLimit", 50 }, { "DistanceStep", 2 }, { "StudsOffset", Vector }, { "ExtentsOffset", Vector }, { "SizeOffset", Vector2.new(2, 3) } })
Member("SurfaceGui", { { "PixelsPerStud", 50 }, { "ZOffset", 1 } })
Member("SurfaceGui", { { "PixelsPerStud", 1.5 } })
Member("Sound", { { "RollOffMinDistance", 10 }, { "RollOffMaxDistance", 100 }, { "Volume", 0.5 } })
Member("Dialog", { { "TriggerOffset", Vector }, { "ConversationDistance", 25 } })
-- effects, past the range a write is held in and back
Member("Fire", { { "Size", 20 }, { "Heat", -20 } })
Member("Smoke", { { "Size", 60 }, { "RiseVelocity", 20 } })
Member("Smoke", { { "Size", 0.125 } })
Member("Explosion", { { "BlastRadius", 80 }, { "BlastPressure", 1000 } })
Member("PointLight", { { "Range", 20 } })
Member("FileMesh", { { "Scale", Vector }, { "Offset", Vector } })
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
Member("ControllerPartSensor", { { "SearchDistance", 2 } })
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
