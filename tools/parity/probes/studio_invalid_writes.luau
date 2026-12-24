-- A part's CFrame written with a non-finite entry, and an assembly velocity written non-finite: what reads back at once,
-- the next frame and after (events/invalid-writes) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- members: BasePart.CFrame
-- members: BasePart.AssemblyLinearVelocity, BasePart.AssemblyAngularVelocity
-- parity: physics=on
local PH = {}
local __Frames = 5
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
-- the scene, as tools/physics/scenarios/events/invalid-writes.luau has it
workspace.Gravity = 0
local nan = 0 / 0
local function components(cf)
	return string.format("%.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g", cf:GetComponents())
end
local function vector(v) return string.format("%.9g %.9g %.9g", v.X, v.Y, v.Z) end
local function rotated(x) return CFrame.new(x, 128, 12) * CFrame.Angles(0.3, -0.5, 0.2) end
local function target(kind, x)
	if kind == "badX" then return CFrame.new(nan, 128, 12) end
	if kind == "badY" then return CFrame.new(x, nan, 12) end
	if kind == "badZ" then return CFrame.new(x, 128, nan) end
	if kind == "infiniteX" then return CFrame.new(math.huge, 128, 12) end
	if kind == "partial" then return CFrame.new(x, 128, 12, 1, nan, 0, 0, 1, 0, 0, 0, 1) end
	return CFrame.new(x, 128, 12, nan, nan, nan, nan, nan, nan, nan, nan, nan)
end

PH.trace(PH.part({ Name = "Marker", Position = Vector3.new(0, 240, 32), Anchored = true }))
local cases = {
	{ "X", "badX" }, { "Y", "badY" }, { "Z", "badZ" }, { "InfiniteX", "infiniteX" },
	{ "Rotation", "rotation" }, { "MatrixEntry", "partial" }, { "AnchoredX", "badX", true },
	{ "AnchoredRotation", "rotation", true }, { "Repaired", "repair" },
	{ "Linear", "linear" }, { "Angular", "angular" }, { "InfiniteLinear", "infiniteLinear" },
}
for index, case in cases do
	local name, kind, anchored = table.unpack(case)
	local x = index * 12
	local part = PH.part({ Name = name, CFrame = rotated(x), Size = Vector3.one * 2,
		Anchored = anchored == true, CanCollide = false, CanTouch = false,
		CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0) })
	if not anchored and game:GetService("RunService"):IsServer() then part:SetNetworkOwner(nil) end
	PH.watch(part.AncestryChanged, name .. "-parent", function(_, parent) return if parent then parent.Name else "-" end)
	PH.watch(part.Destroying, name .. "-destroy", function() return "destroy" end)
	local function read(stage)
		PH.note(name .. "-" .. stage, table.concat({
			if part.Parent then part.Parent.Name else "-", components(part.CFrame),
			vector(part.AssemblyLinearVelocity), vector(part.AssemblyAngularVelocity),
		}, " "))
	end
	PH.at(2, function()
		local original = part.CFrame
		if kind == "linear" or kind == "infiniteLinear" then
			part.AssemblyLinearVelocity = Vector3.new(1, 2, 3)
			local value = Vector3.new(9, if kind == "linear" then nan else math.huge, 6)
			PH.note(name .. "-input", vector(value))
			part.AssemblyLinearVelocity = value
		elseif kind == "angular" then
			part.AssemblyAngularVelocity = Vector3.new(1, 2, 3)
			local value = Vector3.new(9, nan, 6)
			PH.note(name .. "-input", vector(value))
			part.AssemblyAngularVelocity = value
		else
			local value = target(kind, x)
			PH.note(name .. "-input", components(value))
			part.CFrame = value
			if kind == "repair" then part.CFrame = original end
		end
		read("write")
	end)
	PH.at(3, function()
		read("next")
		if not part.Parent then part.Parent = game:GetService("ReplicatedStorage") end
	end)
	PH.at(4, function() read("retained") end)
end
PH.run()

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
