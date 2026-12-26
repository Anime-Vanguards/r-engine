-- Where a joint leaves its second part (B) when the joint goes after its first (A) was moved, with nothing reading B's place in between:
-- a joint that was just put in, and one that has held its parts for some frames (weld_places_late, weld_places_late_after and
-- weld_places_late_moves have only the first kind). The joint holds B 3 studs from A; B stood 13 off before it. No line counts frames.
P.sync()
workspace.Gravity = 0
local RunService = game:GetService("RunService")
local At = 0
local function Pair(Kind, Anchored)
	At += 40
	local M = Instance.new("Model")
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Name, B.Name = "A", "B"
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.Anchored = Anchored == true
	A.CanCollide, B.CanCollide = false, false
	A.Position, B.Position = Vector3.new(At, 50, 0), Vector3.new(At, 50, 13)
	A.Parent, B.Parent = M, M
	M.PrimaryPart = A
	M.Parent = workspace
	local Joint
	if Kind == "WeldConstraint" then
		B.Position = Vector3.new(At, 50, 3)
		Joint = Instance.new(Kind)
		Joint.Part0, Joint.Part1 = A, B
	elseif Kind == "RigidConstraint" then
		Joint = Instance.new(Kind)
		local From, To = Instance.new("Attachment"), Instance.new("Attachment")
		From.Position = Vector3.new(0, 0, 3)
		From.Parent, To.Parent = A, B
		Joint.Attachment0, Joint.Attachment1 = From, To
	else
		Joint = Instance.new(Kind or "Weld")
		Joint.Part0, Joint.Part1, Joint.C0 = A, B, CFrame.new(0, 0, 3)
	end
	Joint.Parent = A
	return { A = A, B = B, M = M, J = Joint, X = At }
end
local function Show(Label, Set)
	print(`{Label}: A {string.format("%.0f", Set.A.Position.Z)} B {string.format("%.0f", Set.B.Position.Z)}`)
end
local Far = Vector3.new(0, 0, 100)
local function Settle()
	for _ = 1, 4 do
		task.wait()
	end
end
local function Off(Set)
	Set.J.Enabled = false
end
local function Loose(Set, Z)
	local D = Instance.new("Part")
	D.Name, D.Size, D.CanCollide, D.Position, D.Parent = "D", Vector3.one, false, Vector3.new(Set.X, 50, Z), Set.M
	return D
end
local function Join(X, Y)
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = X, Y, CFrame.new(0, 5, 0), X
	return Joint
end
-- 1: what makes a joint just put in one that has held its parts: A moved after it, then the joint switched off
local Betweens = {
	{ "nothing", function() end },
	{ "B's place read", function(Set) return Set.B.CFrame end },
	{ "both places read", function(Set) return Set.A.CFrame, Set.B.CFrame end },
	{ "the assembly's root read", function(Set) return Set.B.AssemblyRootPart end },
	{ "a ray elsewhere", function() return workspace:Raycast(Vector3.yAxis * 900, Vector3.yAxis) end },
	{ "a box elsewhere", function() return workspace:GetPartBoundsInBox(CFrame.new(0, 900, 0), Vector3.one) end },
	{ "touching parts", function(Set) return Set.B:GetTouchingParts() end },
	{ "a deferred thread", function()
		local Thread = coroutine.running()
		task.defer(task.spawn, Thread)
		coroutine.yield()
	end },
	{ "a wait", function() task.wait() end },
	{ "a Heartbeat", function() RunService.Heartbeat:Wait() end },
	{ "a Stepped", function() RunService.Stepped:Wait() end },
	{ "a Stepped and a Heartbeat", function() RunService.Stepped:Wait() RunService.Heartbeat:Wait() end },
	{ "four waits", Settle },
}
for _, Between in Betweens do
	local Set = Pair()
	Between[2](Set)
	Set.A.CFrame += Far
	Off(Set)
	Show(`joined, {Between[1]}, A moved, off`, Set)
	Set.M:Destroy()
end
-- 2: what a joint that has held its parts for some frames is made new by: a change, then A moved, then the joint switched off
local Changes = {
	{ "nothing", function() end },
	{ "A moved before", function(Set) Set.A.CFrame += Far end },
	{ "C0 written", function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end },
	{ "C0 written, B's place read", function(Set) Set.J.C0 = CFrame.new(0, 0, 5) return Set.B.CFrame end },
	{ "C0 written as it is", function(Set) Set.J.C0 = CFrame.new(0, 0, 3) end },
	{ "switched off and on", function(Set) Set.J.Enabled = false Set.J.Enabled = true end },
	{ "switched off and on, B's place read", function(Set) Set.J.Enabled = false Set.J.Enabled = true return Set.B.CFrame end },
	{ "another part joined to A", function(Set) Join(Set.A, Loose(Set, 60)) end },
	{ "another part joined to A, B's place read", function(Set) Join(Set.A, Loose(Set, 60)) return Set.B.CFrame end },
	{ "another part joined to B", function(Set) Join(Set.B, Loose(Set, 60)) end },
	{ "another part joined to A and freed", function(Set) Join(Set.A, Loose(Set, 60)):Destroy() end },
	{ "a loose part put in", function(Set) Loose(Set, 60) end },
	{ "another pair joined", function() Pair() end },
	{ "a ray elsewhere", function() return workspace:Raycast(Vector3.yAxis * 900, Vector3.yAxis) end },
	{ "A anchored", function(Set) Set.A.Anchored = true end },
	{ "A anchored and freed", function(Set) Set.A.Anchored = true Set.A.Anchored = false end },
	{ "A's RootPriority written", function(Set) Set.A.RootPriority = 5 end },
	{ "B Massless", function(Set) Set.B.Massless = true end },
	{ "B's Size written", function(Set) Set.B.Size = Vector3.one * 3 end },
	{ "A's Size written", function(Set) Set.A.Size = Vector3.one * 5 end },
	{ "B's Position written", function(Set) Set.B.Position += Vector3.zAxis * 2 end },
	{ "B's velocity written", function(Set) Set.B.AssemblyLinearVelocity = Vector3.yAxis end },
	{ "the model out and in", function(Set) Set.M.Parent = nil Set.M.Parent = workspace end },
}
local Sets = {}
for Index in Changes do
	Sets[Index] = Pair()
end
Settle()
for Index, Change in Changes do
	local Set = Sets[Index]
	Change[2](Set)
	Set.A.CFrame += Far
	Off(Set)
	Show(`held, {Change[1]}, A moved, off`, Set)
end
-- 3: how a held pair is moved, and how its joint goes
local Moves = {
	{ "not moved", function() end },
	{ "A.CFrame", function(Set) Set.A.CFrame += Far end },
	{ "B.CFrame", function(Set) Set.B.CFrame += Far end },
	{ "A:PivotTo", function(Set) Set.A:PivotTo(Set.A.CFrame + Far) end },
	{ "Model:PivotTo", function(Set) Set.M:PivotTo(Set.M:GetPivot() + Far) end },
	{ "A in bulk", function(Set) workspace:BulkMoveTo({ Set.A }, { Set.A.CFrame + Far }) end },
	{ "B in bulk", function(Set) workspace:BulkMoveTo({ Set.B }, { Set.B.CFrame + Far }) end },
	{ "TranslateBy", function(Set) Set.M:TranslateBy(Far) end },
	{ "SetPrimaryPartCFrame", function(Set) Set.M:SetPrimaryPartCFrame(Set.A.CFrame + Far) end },
	{ "A.Position", function(Set) Set.A.Position += Far end },
	{ "C0", function(Set) Set.J.C0 = CFrame.new(0, 0, 50) end },
}
local Ends = {
	{ "off", Off },
	{ "destroyed", function(Set) Set.J:Destroy() end },
	{ "Part1 cleared", function(Set) Set.J.Part1 = nil end },
	{ "B anchored", function(Set) Set.B.Anchored = true end },
	{ "B first by RootPriority", function(Set) Set.B.RootPriority = 5 end },
	{ "B out of the world", function(Set) Set.B.Parent = nil end },
	{ "A destroyed", function(Set) Set.A:Destroy() end },
}
Sets = {}
for Index in Moves do
	Sets[Index] = {}
	for Last in Ends do
		Sets[Index][Last] = Pair()
	end
end
Settle()
for Index, Move in Moves do
	for Last, End in Ends do
		local Set = Sets[Index][Last]
		Move[2](Set)
		End[2](Set)
		Show(`held, {Move[1]}, {End[1]}`, Set)
	end
end
-- 4: the other joints, and an anchored A
Sets = {}
for _, Kind in { "Weld", "Motor6D", "Motor", "Snap", "WeldConstraint", "RigidConstraint" } do
	for _, Anchored in { false, true } do
		table.insert(Sets, { Kind, Anchored, Pair(Kind, Anchored) })
	end
end
Settle()
for _, Entry in Sets do
	local Set = Entry[3]
	Set.A.CFrame += Far
	Off(Set)
	Show(`held by a {Entry[1]}, A {if Entry[2] then "anchored" else "free"}, moved, off`, Set)
end
-- 5: a chain A, B, C, D of held parts, A the root: moved, then one joint off
Sets = {}
for Index = 1, 3 do
	local Set = Pair()
	local Chain = { Set.A, Set.B }
	local Joints = { Set.J }
	for Next = 3, 4 do
		local Last = Loose(Set, 100)
		Joints[Next - 1] = Join(Chain[Next - 1], Last)
		Chain[Next] = Last
	end
	Sets[Index] = { Chain, Joints }
end
Settle()
for Index, Entry in Sets do
	Entry[1][1].CFrame += Far
	Entry[2][Index].Enabled = false
	local Places = {}
	for _, Part in Entry[1] do
		table.insert(Places, string.format("%.0f", Part.Position.Z))
	end
	print(`a held chain of four, its joint {Index} off:`, table.concat(Places, " "))
end
