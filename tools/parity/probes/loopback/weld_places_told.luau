-- parity: loopback physics=on
-- What a client is told of where a loose part stands when its server joined, moved and freed it in one frame and something read the part's
-- place in between, so that it stays where the joint put it (weld_places_same_frame, weld_places_heard: the client puts the part back
-- first). Also with a joint that both sides have had for long.
local RunService = game:GetService("RunService")
local Ways = {
	{ "in, read and out", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Parent = nil end },
	{ "in, read and destroyed", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint:Destroy() end },
	{ "in, read and Part0 cleared", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Part0 = nil end },
	{ "in, read and Part1 cleared", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Part1 = nil end },
	{ "in, C0 written, read and out", function(Joint, A, B) Joint.Parent = A Joint.C0 = CFrame.new(0, 0, 5) local _ = B.CFrame Joint.Parent = nil end },
	{ "in, the part written and out", function(Joint, A, B) Joint.Parent = A B.CFrame = CFrame.new(B.Position.X, 50, 20) Joint.Parent = nil end },
	{ "off: switched on and off", function(Joint) Joint.Enabled = true Joint.Enabled = false end, "off" },
	{ "off: switched on, read and off", function(Joint, _, B) Joint.Enabled = true local _ = B.CFrame Joint.Enabled = false end, "off" },
	{ "there: out", function(Joint) Joint.Parent = nil end, "there" },
	{ "there: C0 written", function(Joint) Joint.C0 = CFrame.new(0, 0, 5) end, "there" },
	{ "there: C0 written and out", function(Joint) Joint.C0 = CFrame.new(0, 0, 5) Joint.Parent = nil end, "there" },
	{ "there: C0 written and destroyed", function(Joint) Joint.C0 = CFrame.new(0, 0, 5) Joint:Destroy() end, "there" },
	{ "there: C0 written, read and out", function(Joint, _, B) Joint.C0 = CFrame.new(0, 0, 5) local _ = B.CFrame Joint.Parent = nil end, "there" },
	{ "there: C0 written and switched off", function(Joint) Joint.C0 = CFrame.new(0, 0, 5) Joint.Enabled = false end, "there" },
	{ "there: C0 written, read and switched off", function(Joint, _, B) Joint.C0 = CFrame.new(0, 0, 5) local _ = B.CFrame Joint.Enabled = false end, "there" },
	{ "there: switched off, on and off", function(Joint) Joint.Enabled = false Joint.Enabled = true Joint.Enabled = false end, "there" },
	{ "there: the part written and out", function(Joint, _, B) B.CFrame = CFrame.new(B.Position.X, 50, 20) Joint.Parent = nil end, "there" },
}
local Kinds = { "Weld", "Motor6D" }
local function Name(Kind, Index)
	return `{Kind}{Index}`
end
local function Where(A, B)
	return string.format("%.3f", B.Position.Z - A.Position.Z)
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
		M.Parent = workspace
		-- (refused once the part is joined to an anchored one)
		B:SetNetworkOwner(nil)
		if Way[3] then
			Joint.Enabled = Way[3] == "there"
			Joint.Parent = A
		end
		table.insert(Pairs, { A = A, B = B, Joint = Joint, Way = Way, Label = `{Kind}, {Way[1]}:` })
	end
end
P.meet("made")
P.meet("listening")
for _, Pair in Pairs do
	Pair.Way[2](Pair.Joint, Pair.A, Pair.B)
end
for _ = 1, 30 do
	task.wait()
end
for _, Pair in Pairs do
	print(Pair.Label, Where(Pair.A, Pair.B), string.format("%.3f", Pair.A.Position.Z))
end
P.meet("done")
P.meet("over")
--- client
P.meet("made")
local Pairs = {}
for _, Kind in Kinds do
	for Index, Way in Ways do
		local M = workspace:WaitForChild(Name(Kind, Index), 30)
		local A, B = M:WaitForChild("A", 30), M:WaitForChild("B", 30)
		if Way[3] then
			A:WaitForChild(Kind, 30)
		end
		table.insert(Pairs, { A = A, B = B, Label = `{Kind}, {Way[1]}:`, Heard = {}, Places = {} })
	end
end
for _ = 1, 10 do
	task.wait()
end
for _, Pair in Pairs do
	local A, B = Pair.A, Pair.B
	local function Hear(Text)
		table.insert(Pair.Heard, `{Text} ({Where(A, B)})`)
	end
	A.ChildAdded:Connect(function(X) Hear("+" .. X.ClassName) end)
	A.ChildRemoved:Connect(function(X) Hear("-" .. X.ClassName) end)
	for _, Part in { A, B } do
		for _, Key in { "CFrame", "Position" } do
			Part:GetPropertyChangedSignal(Key):Connect(function() Hear(`{Part.Name} {Key}`) end)
		end
	end
	Pair.Places[1] = Where(A, B)
end
-- every place the part has at the end of a frame, in order
local Watch = RunService.Heartbeat:Connect(function()
	for _, Pair in Pairs do
		local Place = Where(Pair.A, Pair.B)
		if Pair.Places[#Pair.Places] ~= Place then
			table.insert(Pair.Places, Place)
		end
	end
end)
P.meet("listening")
P.meet("done")
for _ = 1, 30 do
	task.wait()
end
Watch:Disconnect()
for _, Pair in Pairs do
	print("heard: " .. Pair.Label, if #Pair.Heard == 0 then "nothing" else table.concat(Pair.Heard, ", "))
end
for _, Pair in Pairs do
	print("places: " .. Pair.Label, table.concat(Pair.Places, ", "), string.format("%.3f", Pair.A.Position.Z))
end
P.meet("over")
