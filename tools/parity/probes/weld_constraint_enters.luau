-- When a WeldConstraint takes the offset it holds its parts at, after weld_cycle_enters.luau: made while the constraint or its parts are out
-- of the world, with a part moved between that and the Parent write that brings it in; taken out and put back; cloned; and carried in with
-- its parts. B was 3 studs from A when the constraint got its parts and is 8 away as it enters; then A moves by 10 and B's distance is read.
P.sync()
workspace.Gravity = 0
local Storage = game:GetService("ReplicatedStorage")
local At = 0
local function Part(Name, Z, Parent)
	local Made = Instance.new("Part")
	Made.Name, Made.CanCollide = Name, false
	Made.Size = Vector3.one * (if Name == "A" then 4 else 2)
	Made.Position = Vector3.new(At, 100, Z)
	Made.Parent = Parent
	return Made
end
local function Constraint(A, B, Parent)
	local Made = Instance.new("WeldConstraint")
	Made.Part0, Made.Part1, Made.Parent = A, B, Parent
	return Made
end
local function Show(Label, A, B)
	local Now = B.Position.Z - A.Position.Z
	A.CFrame += Vector3.xAxis * 10
	local Constraints = 0
	for _, Item in A:GetJoints() do
		Constraints += if Item:IsA("WeldConstraint") then 1 else 0
	end
	print(`{Label}: B {string.format("%.1f", Now)} away, with A {if math.abs(B.Position.X - A.Position.X) < 0.01 then "along" else "not along"} at {string.format("%.1f", B.Position.Z - A.Position.Z)}, constraints {Constraints}`)
end
local Homes = { { "nowhere", nil }, { "ReplicatedStorage", Storage }, { "the Workspace", workspace } }
-- 1: the parts in the Workspace, the constraint made elsewhere
for _, Home in { Homes[1], Homes[2] } do
	for _, Wait in { false, true } do
		At += 40
		local A, B = Part("A", 0, workspace), Part("B", 3, workspace)
		local Joint = Constraint(A, B, Home[2])
		B.Position += Vector3.zAxis * 5
		if Wait then
			task.wait()
			task.wait()
		end
		Joint.Parent = A
		Show(`made in {Home[1]}, B moved{if Wait then ", two waits" else ""}, put in`, A, B)
	end
end
-- 2: a model that holds all three, made elsewhere
for _, Home in { Homes[1], Homes[2] } do
	for _, How in { "B.Position", "B.CFrame", "A.CFrame", "the model's PivotTo" } do
		At += 40
		local M = Instance.new("Model")
		M.Parent = Home[2]
		local A, B = Part("A", 0, M), Part("B", 3, M)
		M.PrimaryPart = A
		Constraint(A, B, A)
		if How == "B.Position" then
			B.Position += Vector3.zAxis * 5
		elseif How == "B.CFrame" then
			B.CFrame += Vector3.zAxis * 5
		elseif How == "A.CFrame" then
			A.CFrame -= Vector3.zAxis * 5
		else
			M:PivotTo(M:GetPivot() + Vector3.zAxis * 5)
		end
		M.Parent = workspace
		Show(`a model in {Home[1]}, {How} written, put in`, A, B)
	end
end
-- 3: a constraint that held its parts, taken out of the world and put back
for _, Case in {
	{ "the constraint out, B moved, in", function(A, B, J) J.Parent = nil B.Position += Vector3.zAxis * 5 J.Parent = A end },
	{ "the constraint out, B not moved, in", function(A, _, J) J.Parent = nil J.Parent = A end },
	{ "the model out, B moved, in", function(_, B, _, M) M.Parent = nil B.Position += Vector3.zAxis * 5 M.Parent = workspace end },
	{ "the model to ReplicatedStorage, B moved, in", function(_, B, _, M) M.Parent = Storage B.Position += Vector3.zAxis * 5 M.Parent = workspace end },
	{ "the model out, B.CFrame written, in", function(_, B, _, M) M.Parent = nil B.CFrame += Vector3.zAxis * 5 M.Parent = workspace end },
	{ "B out, moved, in", function(_, B, _, M) B.Parent = nil B.Position += Vector3.zAxis * 5 B.Parent = M end },
} do
	At += 40
	local M = Instance.new("Model")
	M.Parent = workspace
	local A, B = Part("A", 0, M), Part("B", 3, M)
	local Joint = Constraint(A, B, A)
	task.wait()
	Case[2](A, B, Joint, M)
	Show(`held, {Case[1]}`, A, B)
end
-- 4: clones
for _, Home in Homes do
	At += 40
	local M = Instance.new("Model")
	M.Parent = Home[2]
	local A, B = Part("A", 0, M), Part("B", 3, M)
	Constraint(A, B, A)
	if Home[1] ~= "the Workspace" then
		B.Position += Vector3.zAxis * 5
	end
	local Copy = M:Clone()
	Copy.Parent = workspace
	Show(`a clone of a model in {Home[1]}{if Home[1] ~= "the Workspace" then ", B moved before" else ""}`, Copy.A, Copy.B)
	Copy = M:Clone()
	Copy.B.Position += Vector3.zAxis * 5
	Copy.Parent = workspace
	Show(`a clone of a model in {Home[1]}, its B moved before it is put in`, Copy.A, Copy.B)
end
-- 5: switched off as it enters, and a part given in the world
At += 40
local A, B = Part("A", 0, workspace), Part("B", 3, workspace)
local Joint = Instance.new("WeldConstraint")
Joint.Enabled = false
Joint.Part0, Joint.Part1, Joint.Parent = A, B, A
B.Position += Vector3.zAxis * 5
Joint.Enabled = true
Show("off as it got its parts and entered, B moved, on", A, B)
