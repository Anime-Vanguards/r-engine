-- The last float32 digits of two anchored parts a joint holds, once one end is unanchored and once both are: the part the joint holds,
-- the assembly's centre of mass and what the torque methods give, near the origin and far from it, read in the frame of each write.
-- members: BasePart.Anchored, BasePart.CFrame, BasePart.AssemblyCenterOfMass
-- parity: physics=on
P.sync()
local Gravity = workspace.Gravity
workspace.Gravity = 0
local Unit = PhysicalProperties.new(1, 0.5, 0)
local Probe, Spin = Vector3.new(1, 2, -3), Vector3.new(0.25, -0.5, 0.75)
local function Three(Value)
	return P.f32s(Value.X, Value.Y, Value.Z)
end
local function Show(Name, Root, Tip)
	print(Name, "root", P.f32s(Root.CFrame:GetComponents()))
	print(Name, "tip", P.f32s(Tip.CFrame:GetComponents()))
	print(Name, "centre", Three(Root.AssemblyCenterOfMass), Three(Tip.AssemblyCenterOfMass))
	print(Name, "torque", Three(Root:AngularAccelerationToTorque(Probe, Spin)), Three(Root:TorqueToAngularAcceleration(Probe, Spin)))
end
local Turn = CFrame.Angles(0.27, -0.63, 0.18)
for _, Kind in { "WeldConstraint", "Weld", "Motor6D" } do
	for Index, At in { Vector3.zero, Vector3.new(310, 60, 40), Vector3.new(8192, 7563, -8954) } do
		for _, Free in { "root first", "tip first" } do
			local Root, Tip = Instance.new("Part"), Instance.new("Part")
			for _, Part in { Root, Tip } do
				Part.CustomPhysicalProperties, Part.CanCollide, Part.Anchored = Unit, false, true
			end
			Root.Size, Root.RootPriority, Root.CFrame = Vector3.one * 2, 100, CFrame.new(At) * Turn
			Tip.Size, Tip.RootPriority, Tip.CFrame = Vector3.new(1, 2, 3), -100, Root.CFrame * CFrame.new(3, 0, 0)
			Root.Parent, Tip.Parent = workspace, workspace
			local Name = `{Kind} {Index} {Free}`
			local Made = Instance.new(Kind)
			Made.Part0, Made.Part1 = Root, Tip
			if Kind ~= "WeldConstraint" then
				Made.C0 = Root.CFrame:ToObjectSpace(Tip.CFrame)
			end
			print(Name, "before the joint: tip", P.f32s(Tip.CFrame:GetComponents()))
			Made.Parent = Root
			Show(Name .. ", both anchored,", Root, Tip)
			local First, Second = Root, Tip
			if Free == "tip first" then
				First, Second = Tip, Root
			end
			First.Anchored = false
			Show(Name .. ", one freed,", Root, Tip)
			Second.Anchored = false
			Show(Name .. ", both freed,", Root, Tip)
			Root:Destroy()
			Tip:Destroy()
		end
	end
end
workspace.Gravity = Gravity
