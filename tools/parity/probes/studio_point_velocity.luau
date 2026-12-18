-- A client's GetVelocityAtPosition on a turned part and a welded tip, against the root's velocity and spin, read right
-- after the writes (events/point-velocity) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- members: BasePart:GetVelocityAtPosition
-- parity: physics=on
local PH = {}
local __Frames = 2
local __Workspace, __Gravity = {}, workspace.Gravity
for _, Child in workspace:GetChildren() do __Workspace[Child] = true end
do
	local RunService = game:GetService("RunService")
	local Steps, Connections, Frame = {}, {}, 0
	function PH.at(At, Step)
		Steps[At] = Steps[At] or {}
		table.insert(Steps[At], Step)
	end
	function PH.note(Label, Value) print(Label .. " " .. tostring(Value)) end
	function PH.part(Props, Parent)
		local Made = Instance.new(Props.ClassName or "Part")
		for Key, Value in Props do
			if Key ~= "ClassName" and Key ~= "Parent" then Made[Key] = Value end
		end
		Made.Parent = Parent or Props.Parent or workspace
		return Made
	end
	function PH.trace(Item) return Item end
	function PH.traceModel(Item) return Item end
	function PH.traceHumanoid(Item) return Item end
	function PH.frame() return Frame end
	PH.rng = Random.new(1)
	function PH.watch(Signal, Label, Format)
		local Connection = Signal:Connect(function(...)
			local Ok, Value = pcall(Format or function(...) return table.concat(table.pack(...), " ") end, ...)
			print("event f" .. Frame .. " " .. Label .. " " .. (if Ok then tostring(Value) else "error"))
		end)
		table.insert(Connections, Connection)
		return Connection
	end
	-- A frame is 1/60 s of simulated time, as tools/physics/prelude.luau counts it: a server that steps at 240 Hz fires
	-- PreSimulation four times a frame. A frame's steps run before the first physics step that starts in it.
	function PH.run(Frames)
		Frames = Frames or __Frames
		for _, Step in Steps[0] or {} do Step() end
		local Time = 0
		while Frame < Frames do
			local Dt = RunService.PreSimulation:Wait()
			local Now = math.floor(Time * 60 + 0.125) + 1
			while Frame < Now and Frame < Frames do
				Frame += 1
				for _, Step in Steps[Frame] or {} do Step() end
			end
			Time += Dt
		end
		for _, Connection in Connections do Connection:Disconnect() end
	end
end
-- the scene, as tools/physics/scenarios/events/point-velocity.luau has it
workspace.Gravity = 0
local function vector(v) return string.format("%.9g %.9g %.9g", v.X, v.Y, v.Z) end
for i, translation in { Vector3.zero, Vector3.new(310, 60, 40), Vector3.new(4010, 620, 1600) } do
	local root = PH.part({ Name = "Root" .. i, Size = Vector3.new(2, 4, 6), CanCollide = false,
		CFrame = CFrame.new(translation) * CFrame.fromEulerAnglesXYZ(0.3, 0.5, 0.7) })
	local tip = PH.part({ Name = "Tip" .. i, Size = Vector3.one, CanCollide = false, Position = translation + Vector3.new(2, 1, 0) })
	local joint = Instance.new("Weld")
	joint.Part0, joint.Part1, joint.C0 = root, tip, root.CFrame:ToObjectSpace(tip.CFrame)
	joint.Parent = root
	root.AssemblyLinearVelocity, root.AssemblyAngularVelocity = Vector3.new(1, 2, 3), Vector3.new(0.4, 0.5, 0.6)
	local point = translation + Vector3.new(1, 2, 1)
	local spin = root.AssemblyAngularVelocity
	PH.note("centre" .. i, vector(root.AssemblyCenterOfMass))
	PH.note("linear" .. i, vector(root.AssemblyLinearVelocity))
	for _, p in { root, tip } do
		PH.note(p.Name .. "-position", vector(p.Position))
		PH.note(p.Name .. "-legacy", vector(p.Velocity))
		for j, sample in { point, p.Position } do
			local key = p.Name .. j
			PH.note(key .. "-actual", vector(p:GetVelocityAtPosition(sample)))
			PH.note(key .. "-root", vector(root.Velocity + spin:Cross(sample - root.Position)))
			PH.note(key .. "-part", vector(p.Velocity + spin:Cross(sample - p.Position)))
			PH.note(key .. "-centre", vector(root.AssemblyLinearVelocity + spin:Cross(sample - root.AssemblyCenterOfMass)))
		end
	end
	if i == 1 then PH.trace(root) end
end
PH.run()

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
