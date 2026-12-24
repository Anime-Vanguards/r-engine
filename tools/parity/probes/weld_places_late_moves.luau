-- When a joint moves its parts (src/world/joints/unread.rs), after weld_places_late.luau and weld_places_late_after.luau: a write to either
-- part, to the model or to the joint while nothing has read where the joint put the second part (B), then the joint switched off or B
-- anchored; and which points of a frame place it. No line of it counts frames.
P.sync()
workspace.Gravity = 0
local At = 0
local function Pair(Anchored, NoPrimary)
	At += 40
	local M = Instance.new("Model")
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Name, B.Name = "A", "B"
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.Anchored, B.Anchored = Anchored == true, false
	A.Position, B.Position = Vector3.new(At, 50, 0), Vector3.new(At, 50, 13)
	A.Parent, B.Parent = M, M
	if not NoPrimary then
		M.PrimaryPart = A
	end
	M.Parent = workspace
	return A, B, M
end
local function Weld(A, B, Kind)
	local Joint = Instance.new(Kind or "Weld")
	Joint.Part0, Joint.Part1 = A, B
	Joint.C0 = CFrame.new(0, 0, 3)
	Joint.Parent = A
	return Joint
end
local function Show(Label, A, B)
	print(Label .. ":", "A", A.Position.Z, "B", B.Position.Z)
end
local X = Vector3.new(0, 0, 100)
local Firsts = {
	{ "A.Position written", function(A) A.Position += X end },
	{ "A.Orientation written", function(A) A.Orientation = Vector3.new(0, 90, 0) end },
	{ "A.CFrame written", function(A) A.CFrame += X end },
	{ "B.Position written", function(_, B) B.Position = Vector3.new(At, 50, 200) end },
	{ "B.CFrame written", function(_, B) B.CFrame = CFrame.new(At, 50, 200) end },
	{ "B moved in bulk", function(_, B) workspace:BulkMoveTo({ B }, { CFrame.new(At, 50, 200) }) end },
	{ "both moved in bulk", function(A, B) workspace:BulkMoveTo({ A, B }, { CFrame.new(At, 50, 200), CFrame.new(At, 50, 230) }) end },
	{ "both moved in bulk, B first", function(A, B) workspace:BulkMoveTo({ B, A }, { CFrame.new(At, 50, 230), CFrame.new(At, 50, 200) }) end },
	{ "B:PivotTo()", function(_, B) B:PivotTo(CFrame.new(At, 50, 200)) end },
	{ "the model's PivotTo()", function(_, _, _, M) M:PivotTo(CFrame.new(At, 50, 200)) end },
	{ "the model's MoveTo()", function(_, _, _, M) M:MoveTo(Vector3.new(At, 50, 200)) end },
	{ "the model's TranslateBy()", function(_, _, _, M) M:TranslateBy(X) end },
	{ "the model scaled", function(_, _, _, M) M:ScaleTo(2) end },
	{ "C1 written", function(_, _, J) J.C1 = CFrame.new(0, 0, 1) end },
	{ "Part0 changed", function(_, _, J)
		local C = Instance.new("Part")
		C.Size, C.Position, C.Parent = Vector3.one * 5, Vector3.new(At, 50, 70), workspace
		J.Part0 = C
	end },
	{ "switched off and on", function(_, _, J) J.Enabled = false J.Enabled = true end },
	{ "taken out and in", function(A, _, J) J.Parent = nil J.Parent = A end },
	{ "Part1 cleared and set", function(_, B, J) J.Part1 = nil J.Part1 = B end },
}
local Lasts = {
	{ "switched off", function(_, _, J) J.Enabled = false end },
	{ "B anchored", function(_, B) B.Anchored = true end },
}
for _, First in Firsts do
	for _, Last in Lasts do
		local A, B, M = Pair()
		local J = Weld(A, B)
		First[2](A, B, J, M)
		Last[2](A, B, J)
		Show("joined, " .. First[1] .. ", " .. Last[1], A, B)
		M:Destroy()
	end
end
-- a model's pivot, with a PrimaryPart and without, and with one of its own; the other joints
do
	for _, Read in { { "GetPivot()", function(M) return M:GetPivot() end }, { "WorldPivot", function(M) return M.WorldPivot end }, { "GetScale()", function(M) return M:GetScale() end } } do
		local A, B, M = Pair(false, true)
		Weld(A, B)
		Read[2](M)
		B.Anchored = true
		Show("no PrimaryPart, " .. Read[1] .. ", B anchored", A, B)
		M:Destroy()
	end
	do
		local A, B, M = Pair()
		Weld(A, B)
		local _ = M.WorldPivot
		B.Anchored = true
		Show("a PrimaryPart, WorldPivot, B anchored", A, B)
		M:Destroy()
	end
	for _, Name in { "GetPivot", "WorldPivot" } do
		local A, B, M = Pair(false, true)
		M.WorldPivot = CFrame.new(At, 60, 0)
		Weld(A, B)
		local _ = if Name == "GetPivot" then M:GetPivot() else M.WorldPivot
		B.Anchored = true
		Show("a pivot of its own, " .. Name .. ", B anchored", A, B)
		M:Destroy()
	end
	for _, Kind in { "Motor6D", "Motor", "Snap", "ManualWeld", "Glue" } do
		local A, B, M = Pair()
		Weld(A, B, Kind)
		B.Anchored = true
		Show(Kind .. ", B anchored", A, B)
		M:Destroy()
	end
	local A, B, M = Pair(true)
	local J = Weld(A, B)
	J:Destroy()
	Show("to an anchored part, destroyed", A, B)
	M:Destroy()
end
-- the points of a frame: joined at one, anchored at the next
local RunService = game:GetService("RunService")
local function Later(Label, Between)
	local A, B, M = Pair()
	Between(function() Weld(A, B) end, function() B.Anchored = true end)
	for _ = 1, 4 do
		task.wait()
	end
	Show(Label, A, B)
	M:Destroy()
end
Later("joined in a deferred thread, anchored in one it defers", function(Join, Anchor)
	task.defer(function() Join() task.defer(Anchor) end)
end)
Later("joined in a deferred thread, anchored two defers on", function(Join, Anchor)
	task.defer(function() Join() task.defer(function() task.defer(Anchor) end) end)
end)
Later("joined before a defer, anchored in it", function(Join, Anchor)
	Join()
	task.defer(Anchor)
end)
Later("joined in a connection, anchored in a deferred thread it makes", function(Join, Anchor)
	local Event = Instance.new("BindableEvent")
	Event.Event:Connect(function() Join() task.defer(Anchor) end)
	Event:Fire()
end)
Later("joined in Heartbeat, anchored by the next connection", function(Join, Anchor)
	local One, Two
	One = RunService.Heartbeat:Connect(function() One:Disconnect() Join() end)
	Two = RunService.Heartbeat:Connect(function() Two:Disconnect() Anchor() end)
end)
Later("joined in Heartbeat, anchored in a thread it defers", function(Join, Anchor)
	local One
	One = RunService.Heartbeat:Connect(function() One:Disconnect() Join() task.defer(Anchor) end)
end)
Later("joined in PreSimulation, anchored in PostSimulation", function(Join, Anchor)
	local One, Two
	One = RunService.PreSimulation:Connect(function()
		One:Disconnect()
		Join()
		Two = RunService.PostSimulation:Connect(function() Two:Disconnect() Anchor() end)
	end)
end)
Later("joined in PostSimulation, anchored in Heartbeat", function(Join, Anchor)
	local One, Two
	One = RunService.PostSimulation:Connect(function()
		One:Disconnect()
		Join()
		Two = RunService.Heartbeat:Connect(function() Two:Disconnect() Anchor() end)
	end)
end)
Later("joined in PostSimulation, anchored by a task.delay(0) made before", function(Join, Anchor)
	local One
	One = RunService.PreSimulation:Connect(function()
		One:Disconnect()
		task.delay(0, Anchor)
		local Two
		Two = RunService.PostSimulation:Connect(function() Two:Disconnect() Join() end)
	end)
end)
Later("joined and anchored by two task.delay(0)", function(Join, Anchor)
	task.delay(0, Join)
	task.delay(0, Anchor)
end)
Later("joined by task.delay(0), anchored in a thread it defers", function(Join, Anchor)
	task.delay(0, function() Join() task.defer(Anchor) end)
end)
