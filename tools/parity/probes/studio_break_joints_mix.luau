-- BreakJoints and a WeldConstraint beside another joint, for a recording: a Studio 0.751 play test's server kept a part's
-- WeldConstraint through BreakJoints, disabled (studio_break_joints_welds.luau, part_methods.luau), but took one out where the part
-- also had AnimationConstraints, a RigidConstraint, Welds and a Motor6D (rigid_constraints.luau). Each case joins P to Q by a
-- WeldConstraint under Q and P to R by one joint of a kind, then breaks P's joints. What becomes of the WeldConstraint prints on
-- lines of its own (studio_break_joints_welds.luau).
-- members: BasePart:GetJoints
local Gravity = workspace.Gravity
workspace.Gravity = 0
local Spot = 0
local function Part(Name, Parent)
	Spot += 1
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Vector3.new(1, 1, 1)
	Made.CanCollide = false
	Made.CFrame = CFrame.new(400 + 2 * Spot, 70, 50)
	Made.Parent = Parent
	return Made
end
local function Link(Kind, P0, P1, Name)
	local X = Instance.new(if Kind == "dynamic" then "AnimationConstraint" else Kind)
	X.Name = Name
	if X:IsA("JointInstance") then
		X.Part0, X.Part1 = P0, P1
		X.C0 = P0.CFrame:ToObjectSpace(P1.CFrame)
	elseif X:IsA("WeldConstraint") then
		X.Part0, X.Part1 = P0, P1
	else
		local A0 = Instance.new("Attachment")
		A0.CFrame = P0.CFrame:ToObjectSpace(P1.CFrame)
		A0.Parent = P0
		local A1 = Instance.new("Attachment")
		A1.Parent = P1
		X.Attachment0, X.Attachment1 = A0, A1
		if X:IsA("AnimationConstraint") then
			X.IsKinematic = Kind ~= "dynamic"
		end
	end
	X.Parent = P1
	return X
end
local function Names(List)
	local Out = {}
	for _, Each in List do
		table.insert(Out, Each.Name)
	end
	table.sort(Out)
	return "{" .. table.concat(Out, ",") .. "}"
end
local function Case(Label, Kinds, Watch)
	local Folder = Instance.new("Folder")
	Folder.Parent = workspace
	local P = Part("P", Folder)
	local Weld = Link("WeldConstraint", P, Part("Q", Folder), "WC")
	local Others = {}
	for I, Kind in Kinds do
		table.insert(Others, Link(Kind, P, Part("R" .. I, Folder), Kind .. I))
	end
	if Watch then
		Weld.AncestryChanged:Connect(function() end)
	end
	local Before = Names(P:GetJoints())
	P:BreakJoints()
	local Kept = {}
	for _, X in Others do
		table.insert(Kept, X.Name .. "=" .. tostring(X.Parent ~= nil))
	end
	print(Label .. " before " .. Before .. " others " .. table.concat(Kept, " ") .. " after " .. Names(P:GetJoints()))
	print("WeldConstraint: " .. Label .. " kept " .. tostring(Weld.Parent ~= nil) .. " enabled " .. tostring(Weld.Enabled))
	Folder:Destroy()
end
Case("alone", {})
Case("watched", {}, true)
Case("weld", { "Weld" })
Case("motor6d", { "Motor6D" })
Case("hinge", { "HingeConstraint" })
Case("anim-kinematic", { "AnimationConstraint" })
Case("anim-dynamic", { "dynamic" })
Case("rigid", { "RigidConstraint" })
Case("anim-and-rigid", { "AnimationConstraint", "RigidConstraint" })
Case("all", { "Weld", "AnimationConstraint", "RigidConstraint", "dynamic", "Motor6D" })
workspace.Gravity = Gravity
