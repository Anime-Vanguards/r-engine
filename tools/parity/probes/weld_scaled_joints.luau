-- Which joints a model's ScaleTo rescales (lua/services.luau ScaleTo), by which of the two parts are in the model, where the joint is and
-- where the model is: each joint's C0 and C1 after ScaleTo(2), and where Part1 stands from Part0 once Part0 is moved. Then constraints
-- whose attachments are not both in the model.
workspace.Gravity = 0
local At = 0
local function Part(Name, Z, Parent)
	local Made = Instance.new("Part")
	Made.Name, Made.CanCollide, Made.Size = Name, false, Vector3.one * (if Name == "A" then 4 else 2)
	Made.Position, Made.Parent = Vector3.new(At, 50, Z), Parent
	return Made
end
-- (A at 0 and B 5 ahead of it, where C0 and C1 hold it; Far is the model's pivot, 20 behind A)
local function Build(Kind, AIn, BIn, JointIn, World)
	At += 40
	local M = Instance.new("Model")
	M.Parent = World
	local Set = { M = M, A = Part("A", 0, if AIn then M else World), B = Part("B", 5, if BIn then M else World) }
	M.PrimaryPart = Part("Far", -20, M)
	local Joint = Instance.new(Kind)
	Joint.Part0, Joint.Part1 = Set.A, Set.B
	if Kind ~= "WeldConstraint" then
		Joint.C0, Joint.C1 = CFrame.new(0, 0, 3), CFrame.new(0, 0, -2)
	end
	Joint.Parent = if JointIn then M else World
	Set.J = Joint
	return Set
end
local function Show(Label, Set)
	local Joint = Set.J
	local Offsets = if Joint:IsA("WeldConstraint") then "" else string.format(" C0 %.1f C1 %.1f", Joint.C0.Z, Joint.C1.Z)
	Set.A.CFrame += Vector3.new(0, 0, 100)
	print(`{Label}:{Offsets} B {string.format("%.1f", Set.B.Position.Z - Set.A.Position.Z)} from A`)
end
for _, Kind in { "Weld", "Motor6D", "Snap", "ManualWeld", "Motor", "WeldConstraint" } do
	for _, Case in {
		{ "both in", true, true, true },
		{ "B outside", true, false, true },
		{ "A outside", false, true, true },
		{ "both outside", false, false, true },
		{ "both in, joint outside", true, true, false },
		{ "B and joint outside", true, false, false },
	} do
		local Set = Build(Kind, Case[2], Case[3], Case[4], workspace)
		Set.M:ScaleTo(2)
		Show(`{Kind}, {Case[1]}`, Set)
	end
end
-- a Weld and its other states
local function Case(Label, AIn, BIn, Before, World)
	local Set = Build("Weld", AIn, BIn, true, World or workspace)
	Before(Set)
	Set.M:ScaleTo(2)
	local Joint = Set.J
	print(`{Label}: C0 {string.format("%.1f", Joint.C0.Z)} C1 {string.format("%.1f", Joint.C1.Z)}`)
end
Case("no Part1", true, true, function(Set) Set.J.Part1 = nil end)
Case("no Part0", true, true, function(Set) Set.J.Part0 = nil end)
Case("no parts", true, true, function(Set) Set.J.Part0, Set.J.Part1 = nil, nil end)
Case("switched off, both in", true, true, function(Set) Set.J.Enabled = false end)
Case("switched off, B outside", true, false, function(Set) Set.J.Enabled = false end)
Case("B with no parent", true, false, function(Set) Set.B.Parent = nil end)
Case("to itself", true, true, function(Set) Set.J.Part1 = Set.A end)
Case("B in a model in it", true, false, function(Set)
	local Inner = Instance.new("Model")
	Inner.Parent = Set.M
	Set.B.Parent = Inner
end)
Case("B below A", true, false, function(Set) Set.B.Parent = Set.A end)
Case("joint under B in it", true, true, function(Set) Set.J.Parent = Set.B end)
Case("in Storage, both in", true, true, function() end, game:GetService("ReplicatedStorage"))
Case("in Storage, B outside", true, false, function() end, game:GetService("ReplicatedStorage"))
Case("both anchored, both in", true, true, function(Set) Set.A.Anchored, Set.B.Anchored = true, true end)
Case("both anchored, B outside", true, false, function(Set) Set.A.Anchored, Set.B.Anchored = true, true end)
-- the model in a model, scaled by itself
local Set = Build("Weld", true, true, true, workspace)
local Inner = Instance.new("Model")
Inner.Parent = Set.M
Set.A.Parent, Set.J.Parent = Inner, Inner
Inner:ScaleTo(2)
print("an inner model of A, scaled:", Set.J.C0.Z, Set.J.C1.Z)
Set.M:ScaleTo(2)
print("then the outer one of both:", Set.J.C0.Z, Set.J.C1.Z)
-- outside at first, then in; in at first, then out
Set = Build("Weld", true, false, true, workspace)
Set.M:ScaleTo(2)
Set.B.Parent = Set.M
Set.M:ScaleTo(4)
print("B outside to 2, in to 4:", Set.J.C0.Z, Set.J.C1.Z)
Set.M:ScaleTo(1)
print("then to 1:", Set.J.C0.Z, Set.J.C1.Z)
Set = Build("Weld", true, true, true, workspace)
Set.M:ScaleTo(2)
Set.B.Parent = workspace
Set.M:ScaleTo(4)
print("B in to 2, outside to 4:", Set.J.C0.Z, Set.J.C1.Z)
Set.B.Parent = Set.M
Set.M:ScaleTo(1)
print("then in, to 1:", Set.J.C0.Z, Set.J.C1.Z)
-- constraints between attachments
for _, Kind in { { "RopeConstraint", "Length" }, { "SpringConstraint", "FreeLength" }, { "RodConstraint", "Length" }, { "PrismaticConstraint", "UpperLimit" } } do
	for _, Where in { { "both in", true, true }, { "B outside", true, false }, { "A outside", false, true }, { "both outside", false, false } } do
		At += 40
		local M = Instance.new("Model")
		M.Parent = workspace
		local A, B = Part("A", 0, if Where[2] then M else workspace), Part("B", 5, if Where[3] then M else workspace)
		M.PrimaryPart = Part("Far", -20, M)
		local First, Second = Instance.new("Attachment"), Instance.new("Attachment")
		First.Position, First.Parent = Vector3.new(0, 0, 1), A
		Second.Position, Second.Parent = Vector3.new(0, 0, -1), B
		local Link: any = Instance.new(Kind[1])
		Link.Attachment0, Link.Attachment1 = First, Second
		Link[Kind[2]] = 6
		Link.Parent = M
		M:ScaleTo(2)
		print(`{Kind[1]}, {Where[1]}: {Kind[2]} {Link[Kind[2]]}, attachments {First.Position.Z} {Second.Position.Z}`)
	end
end
