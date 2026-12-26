-- parity: loopback
-- Where a loose part stands on the server and on its client after a server script joined it to an anchored one and took the joint away
-- again, in one frame or a few frames later: the part stands 13 studs off, and the joint would put it at 3. (weld_places_late says when
-- one side puts the part back; what the other side is told is asked here.)
local Ways = {
	{ "stays", function(Joint, A) Joint.Parent = A end },
	{ "in and out", function(Joint, A) Joint.Parent = A Joint.Parent = nil end },
	{ "in and destroyed", function(Joint, A) Joint.Parent = A Joint:Destroy() end },
	{ "switched on and off", function(Joint) Joint.Enabled = true Joint.Enabled = false end, true },
	{ "in and Part1 cleared", function(Joint, A) Joint.Parent = A Joint.Part1 = nil end },
	{ "in and Part0 cleared", function(Joint, A) Joint.Parent = A Joint.Part0 = nil end },
	{ "in, read and out", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Parent = nil end },
	{ "in, read and destroyed", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint:Destroy() end },
	{ "in, and out from a deferred thread", function(Joint, A) Joint.Parent = A task.defer(function() Joint.Parent = nil end) end },
	{ "in, and out after five waits", function(Joint, A)
		Joint.Parent = A
		task.spawn(function()
			for _ = 1, 5 do task.wait() end
			Joint.Parent = nil
		end)
	end },
	{ "in, C0 written and out", function(Joint, A) Joint.Parent = A Joint.C0 = CFrame.new(0, 0, 5) Joint.Parent = nil end },
	{ "in and out twice", function(Joint, A) Joint.Parent = A Joint.Parent = nil Joint.Parent = A Joint.Parent = nil end },
	{ "in, out and in", function(Joint, A) Joint.Parent = A Joint.Parent = nil Joint.Parent = A end },
	{ "in, and the part written before it goes out", function(Joint, A, B) Joint.Parent = A B.CFrame = CFrame.new(B.Position.X, 50, 20) Joint.Parent = nil end },
}
local Kinds = { "Weld", "Motor6D" }
local function Name(Kind, Index)
	return `{Kind}{Index}`
end
local function Where(Pair)
	return string.format("%.3f", Pair.B.Position.Z - Pair.A.Position.Z)
end
--- server
workspace.Gravity = 0
local Pairs = {}
for KindIndex, Kind in Kinds do
	for Index, Way in Ways do
		local M = Instance.new("Model")
		M.Name = Name(Kind, Index)
		local A, B = Instance.new("Part"), Instance.new("Part")
		A.Name, B.Name = "A", "B"
		A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
		A.Anchored = true
		A.Position, B.Position = Vector3.new(Index * 30, 50, KindIndex * 60), Vector3.new(Index * 30, 50, KindIndex * 60 + 13)
		A.Parent, B.Parent = M, M
		local Joint = Instance.new(Kind)
		Joint.Part0, Joint.Part1 = A, B
		Joint.C0 = CFrame.new(0, 0, 3)
		if Way[3] then
			Joint.Enabled = false
			Joint.Parent = A
		end
		M.Parent = workspace
		B:SetNetworkOwner(nil)
		table.insert(Pairs, { A = A, B = B, Joint = Joint, Way = Way, Label = `{Kind}, {Way[1]}` })
	end
end
P.meet("made")
P.meet("seen")
for _, Pair in Pairs do
	Pair.Way[2](Pair.Joint, Pair.A, Pair.B)
end
for _ = 1, 20 do
	task.wait()
end
for _, Pair in Pairs do
	print(Pair.Label, Where(Pair))
end
P.meet("done")
P.meet("read")
-- the client's copies after the server moves what it holds
for _, Pair in Pairs do
	Pair.A.CFrame += Vector3.yAxis * 10
end
for _ = 1, 20 do
	task.wait()
end
for _, Pair in Pairs do
	print("moved: " .. Pair.Label, Where(Pair), string.format("%.3f", Pair.B.Position.Y))
end
P.meet("moved")
P.meet("over")
--- client
P.meet("made")
local Pairs = {}
for _, Kind in Kinds do
	for Index, Way in Ways do
		local M = workspace:WaitForChild(Name(Kind, Index), 30)
		table.insert(Pairs, { A = M:WaitForChild("A", 30), B = M:WaitForChild("B", 30), Label = `{Kind}, {Way[1]}` })
	end
end
for _ = 1, 5 do
	task.wait()
end
for _, Pair in Pairs do
	print("before: " .. Pair.Label, Where(Pair))
end
P.meet("seen")
P.meet("done")
for _ = 1, 20 do
	task.wait()
end
for _, Pair in Pairs do
	print(Pair.Label, Where(Pair), `joint there: {Pair.A:FindFirstChildWhichIsA("JointInstance") ~= nil}`)
end
P.meet("read")
P.meet("moved")
for _ = 1, 20 do
	task.wait()
end
for _, Pair in Pairs do
	print("moved: " .. Pair.Label, Where(Pair), string.format("%.3f", Pair.B.Position.Y))
end
P.meet("over")
