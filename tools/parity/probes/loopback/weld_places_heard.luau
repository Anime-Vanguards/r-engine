-- parity: loopback
-- What a client hears of a loose part and of the joint that a server script puts in and takes away again in one frame, and where the part
-- stands by each of those events (weld_places_same_frame says where it stands afterwards).
local Ways = {
	{ "in and out", function(Joint, A) Joint.Parent = A Joint.Parent = nil end },
	{ "in and destroyed", function(Joint, A) Joint.Parent = A Joint:Destroy() end },
	{ "in, read and out", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Parent = nil end },
	{ "switched on and off", function(Joint) Joint.Enabled = true Joint.Enabled = false end, true },
	{ "switched on, read and off", function(Joint, _, B) Joint.Enabled = true local _ = B.CFrame Joint.Enabled = false end, true },
	{ "in and Part1 cleared", function(Joint, A) Joint.Parent = A Joint.Part1 = nil end },
	{ "in, read and Part1 cleared", function(Joint, A, B) Joint.Parent = A local _ = B.CFrame Joint.Part1 = nil end },
	{ "in", function(Joint, A) Joint.Parent = A end },
	{ "written", function(_, _, B) B.CFrame += Vector3.zAxis * 4 end },
}
local function Name(Index)
	return `Way{Index}`
end
local function Where(A, B)
	return string.format("%.3f", B.Position.Z - A.Position.Z)
end
--- server
workspace.Gravity = 0
local Pairs = {}
for Index, Way in Ways do
	local M = Instance.new("Model")
	M.Name = Name(Index)
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Name, B.Name = "A", "B"
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.Anchored = true
	A.Position, B.Position = Vector3.new(Index * 30, 50, 0), Vector3.new(Index * 30, 50, 13)
	A.Parent, B.Parent = M, M
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1 = A, B
	Joint.C0 = CFrame.new(0, 0, 3)
	if Way[3] then
		Joint.Enabled = false
		Joint.Parent = A
	end
	M.Parent = workspace
	B:SetNetworkOwner(nil)
	Pairs[Index] = { A = A, B = B, Joint = Joint }
end
P.meet("made")
P.meet("listening")
for Index, Way in Ways do
	local Pair = Pairs[Index]
	Way[2](Pair.Joint, Pair.A, Pair.B)
end
for _ = 1, 20 do
	task.wait()
end
P.meet("done")
P.meet("over")
--- client
P.meet("made")
local Heard = {}
for Index in Ways do
	local M = workspace:WaitForChild(Name(Index), 30)
	local A, B = M:WaitForChild("A", 30), M:WaitForChild("B", 30)
	local List = {}
	Heard[Index] = List
	local function Hear(Text)
		table.insert(List, `{Text} ({Where(A, B)})`)
	end
	A.ChildAdded:Connect(function(X) Hear("+" .. X.ClassName) end)
	A.ChildRemoved:Connect(function(X) Hear("-" .. X.ClassName) end)
	B.Changed:Connect(function(Key) Hear(Key) end)
	for _, Key in { "CFrame", "Position" } do
		B:GetPropertyChangedSignal(Key):Connect(function() Hear("signal " .. Key) end)
	end
end
for _ = 1, 5 do
	task.wait()
end
for _, List in Heard do
	table.clear(List)
end
P.meet("listening")
P.meet("done")
for _ = 1, 20 do
	task.wait()
end
for Index, Way in Ways do
	print(Way[1] .. ":", if #Heard[Index] == 0 then "nothing" else table.concat(Heard[Index], ", "))
end
P.meet("over")
