-- parity: loopback
-- Where a part stands on the server and on its client after a server script moved the part it hangs from and took the joint away in the
-- same frame, with and without a read of the part's place in between (weld_places_told: the same for a joint that was put in, or whose
-- C0 was written). A second part hangs from the first.
local Ways = {
	{ "moved", function(_, A) A.CFrame += Vector3.yAxis * 7 end },
	{ "moved and out", function(Joint, A) A.CFrame += Vector3.yAxis * 7 Joint.Parent = nil end },
	{ "moved and destroyed", function(Joint, A) A.CFrame += Vector3.yAxis * 7 Joint:Destroy() end },
	{ "moved, read and out", function(Joint, A, B) A.CFrame += Vector3.yAxis * 7 local _ = B.CFrame Joint.Parent = nil end },
	{ "moved, read and destroyed", function(Joint, A, B) A.CFrame += Vector3.yAxis * 7 local _ = B.CFrame Joint:Destroy() end },
	{ "moved, read and switched off", function(Joint, A, B) A.CFrame += Vector3.yAxis * 7 local _ = B.CFrame Joint.Enabled = false end },
	{ "moved, the far part read and out", function(Joint, A, _, C) A.CFrame += Vector3.yAxis * 7 local _ = C.CFrame Joint.Parent = nil end },
	{ "moved, read, moved and out", function(Joint, A, B) A.CFrame += Vector3.yAxis * 7 local _ = B.CFrame A.CFrame += Vector3.yAxis * 5 Joint.Parent = nil end },
	{ "out and moved", function(Joint, A) Joint.Parent = nil A.CFrame += Vector3.yAxis * 7 end },
	{ "Position written, read and out", function(Joint, A, B) A.Position += Vector3.yAxis * 7 local _ = B.CFrame Joint.Parent = nil end },
	{ "Position written and out", function(Joint, A) A.Position += Vector3.yAxis * 7 Joint.Parent = nil end },
	{ "model pivoted and out", function(Joint, A) A.Parent:PivotTo(A.Parent:GetPivot() + Vector3.yAxis * 7) Joint.Parent = nil end },
	{ "model pivoted, read and out", function(Joint, A, B) A.Parent:PivotTo(A.Parent:GetPivot() + Vector3.yAxis * 7) local _ = B.CFrame Joint.Parent = nil end },
	{ "moved in bulk, read and out", function(Joint, A, B) workspace:BulkMoveTo({ A }, { A.CFrame + Vector3.yAxis * 7 }) local _ = B.CFrame Joint.Parent = nil end },
	{ "moved in bulk and out", function(Joint, A) workspace:BulkMoveTo({ A }, { A.CFrame + Vector3.yAxis * 7 }) Joint.Parent = nil end },
}
local Kinds = { "Weld", "Motor6D", "WeldConstraint" }
local function Name(Kind, Index)
	return `{Kind}{Index}`
end
local function Where(Set)
	return string.format("%.3f %.3f %.3f", Set.A.Position.Y - 50, Set.B.Position.Y - 50, Set.C.Position.Y - 50)
end
--- server
workspace.Gravity = 0
local Sets = {}
for KindIndex, Kind in Kinds do
	for Index, Way in Ways do
		local M = Instance.new("Model")
		M.Name = Name(Kind, Index)
		local Z = KindIndex * 80
		local Set = { Z = Z, Way = Way, Label = `{Kind}, {Way[1]}:` }
		for At, Part in { "A", "B", "C" } do
			local Made = Instance.new("Part")
			Made.Name, Made.Anchored, Made.Size = Part, Part == "A", Vector3.one * 2
			Made.Position = Vector3.new(Index * 30, 50, Z + (At - 1) * 6)
			Made.Parent = M
			Set[Part] = Made
		end
		local Second = Instance.new("Weld")
		Second.Name, Second.Part0, Second.Part1, Second.C0 = "Second", Set.B, Set.C, CFrame.new(0, 0, 6)
		Second.Parent = Set.B
		local Joint = Instance.new(Kind)
		Joint.Name, Joint.Part0, Joint.Part1 = "Joint", Set.A, Set.B
		if Kind ~= "WeldConstraint" then
			Joint.C0 = CFrame.new(0, 0, 6)
		end
		Joint.Parent = Set.A
		Set.Joint = Joint
		M.Parent = workspace
		table.insert(Sets, Set)
	end
end
P.meet("made")
P.meet("listening")
for _, Set in Sets do
	Set.Way[2](Set.Joint, Set.A, Set.B, Set.C)
end
for _ = 1, 20 do
	task.wait()
end
for _, Set in Sets do
	print(Set.Label, Where(Set))
end
P.meet("done")
P.meet("over")
--- client
P.meet("made")
local Sets = {}
for KindIndex, Kind in Kinds do
	for Index, Way in Ways do
		local M = workspace:WaitForChild(Name(Kind, Index), 30)
		local Set = { Z = KindIndex * 80, Label = `{Kind}, {Way[1]}:`, Heard = {} }
		for _, Part in { "A", "B", "C" } do
			Set[Part] = M:WaitForChild(Part, 30)
		end
		Set.A:WaitForChild("Joint", 30)
		table.insert(Sets, Set)
	end
end
for _ = 1, 10 do
	task.wait()
end
for _, Set in Sets do
	for _, Part in { "A", "B", "C" } do
		Set[Part].Changed:Connect(function(Key)
			table.insert(Set.Heard, `{Part}.{Key}`)
		end)
	end
end
P.meet("listening")
P.meet("done")
for _ = 1, 20 do
	task.wait()
end
for _, Set in Sets do
	print(Set.Label, Where(Set), `joint there: {Set.A:FindFirstChild("Joint") ~= nil}`, "heard:", table.concat(Set.Heard, " "))
end
P.meet("over")
