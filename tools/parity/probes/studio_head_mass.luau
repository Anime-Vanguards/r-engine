-- parity: physics=on
-- What the default R15 head weighs: its mass, centre of mass and inertia as a part on its own, at its own size and at others, beside
-- a few of the other parts and an R6 head. (Five digits: the last float32 digits of an inertia are not what this asks.)
-- members: BasePart.Mass, BasePart.CenterOfMass, BasePart:AngularAccelerationToTorque
local Players = game:GetService("Players")
local V = Vector3.new
local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
local function F(X) return string.format("%.9g %.9g %.9g", X.X, X.Y, X.Z) end
local function G(X) return string.format("%.5g %.5g %.5g", X.X, X.Y, X.Z) end
local function Say(Label, Part)
	Part.CFrame = CFrame.new(0, 500, 0)
	Part.Anchored = false
	Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0.5)
	Part.Parent = workspace
	local Centre = Part.CenterOfMass
	local Inertia = {}
	for _, Axis in { V(1, 0, 0), V(0, 1, 0), V(0, 0, 1) } do
		table.insert(Inertia, G(Part:AngularAccelerationToTorque(Axis)))
	end
	print(Label, "size", F(Part.Size), "mass", string.format("%.5g", Part.Mass), "centre", G(Centre), "inertia", table.concat(Inertia, " | "))
	Part:Destroy()
end
for _, Part in Model:GetChildren() do
	if Part:IsA("MeshPart") then
		for _, Joint in Part:GetDescendants() do
			if Joint:IsA("JointInstance") or Joint:IsA("Constraint") then Joint:Destroy() end
		end
	end
end
local Head = Model:FindFirstChild("Head")
print("head", Head.ClassName, Head.MeshId, tostring(Head.CollisionFidelity), F((Head :: any).MeshSize))
for _, Size in { false, V(1, 1, 1), V(2, 2, 2), V(1, 2, 3), V(3, 1, 0.5), V(0.02, 1, 1) } do
	local Copy = Head:Clone()
	if Size then Copy.Size = Size end
	Say(if Size then "head " .. tostring(Size) else "head", Copy)
end
for _, Name in { "UpperTorso", "LeftHand", "LeftUpperLeg" } do
	Say(Name, Model:FindFirstChild(Name):Clone())
end
for _, Rig in { "R6" } do
	local Other = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R6)
	local Its = Other:FindFirstChild("Head")
	print(Rig, "head", Its.ClassName, string.format("%.5g", Its.Mass), F(Its.Size))
end
