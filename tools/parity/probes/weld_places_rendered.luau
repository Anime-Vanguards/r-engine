-- parity: rendered
-- After weld_places_points.luau: whether a frame that is drawn places a new assembly's parts. A and B are joined at one point of a frame, and
-- at the next PreAnimation, with a render step between, A is moved and the joint switched off with nothing reading B: B went along
-- ("placed"), or stands where it was before the joint ("not"). In a client that draws nothing it isn't placed (weld_places_changed.luau).
P.sync()
workspace.Gravity = 0
-- (Roblox's camera script reads every part at its binding, by its queries: weld_places_bindings.luau)
workspace.CurrentCamera.CameraType = Enum.CameraType.Scriptable
workspace.CurrentCamera.CFrame = CFrame.new(0, 50, 60)
local RunService = game:GetService("RunService")
local function Pair(X)
	local M = Instance.new("Model")
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.CanCollide, B.CanCollide = false, false
	A.Position, B.Position = Vector3.new(X, 50, 0), Vector3.new(X, 50, 13)
	A.Parent, B.Parent, M.Parent = M, M, workspace
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = A, B, CFrame.new(0, 0, 3), A
	return { A = A, B = B, J = Joint }
end
for _ = 1, 5 do
	task.wait()
end
for _, Where in { { "in view", 0 }, { "out of view", 20000 } } do
	for _, First in { "PostSimulation", "Heartbeat", "RenderStepped", "PreRender" } do
		-- (a render step between the two: PreRender ran after the join, or is the join's own)
		local Set, Drawn, Done = nil, false, nil
		local Render = RunService.PreRender:Connect(function()
			if Set then
				Drawn = true
			end
		end)
		local Last
		Last = RunService.PreAnimation:Connect(function()
			if Drawn and not Done then
				Last:Disconnect()
				Set.A.CFrame += Vector3.new(0, 0, 100)
				Set.J.Enabled = false
				Done = Set
			end
		end)
		RunService[First]:Once(function()
			Set = Pair(Where[2])
			Drawn = First == "PreRender"
		end)
		local Limit = os.clock() + 5
		while not Done and os.clock() < Limit do
			task.wait()
		end
		Render:Disconnect()
		print(`{Where[1]}, joined at {First}:`, if not Done then "never" elseif math.round(Done.B.Position.Z) == 103 then "placed" else "not")
	end
end
