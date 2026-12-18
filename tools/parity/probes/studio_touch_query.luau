-- GetTouchingParts on anchored pairs: overlapping by 1, then touching faces, 0.01 apart and 0.01 deep, with CanCollide,
-- CanTouch and Touched listeners varied (events/touch-query) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- members: BasePart:GetTouchingParts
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
-- the scene, as tools/physics/scenarios/events/touch-query.luau has it
workspace.Gravity = 0
local rows = {}
for i, props in {
	{ "Solid", true, true, true, true, false, false },
	{ "Mute", true, true, false, false, false, false },
	{ "Passive", false, true, true, true, false, false },
	{ "One", false, true, true, true, true, false },
	{ "Reverse", false, true, true, true, false, true },
	{ "BothOff", false, false, true, true, true, false },
	{ "BothWatched", false, false, true, true, true, true },
	{ "OtherMute", false, true, true, false, true, false },
} do
	local name, collideA, collideB, touchA, touchB, watchA, watchB = table.unpack(props)
	local centre = Vector3.new(12 * i, 60, 0)
	local a = PH.part({ Name = name .. "A", Size = Vector3.one * 2, Position = centre, Anchored = true, CanCollide = collideA, CanTouch = touchA })
	local b = PH.part({ Name = name .. "B", Size = Vector3.one * 2, Position = centre + Vector3.xAxis, Anchored = true, CanCollide = collideB, CanTouch = touchB })
	if watchA then PH.watch(a.Touched, a.Name) end
	if watchB then PH.watch(b.Touched, b.Name) end
	table.insert(rows, { name, a, b })
end
local function read(label)
	for _, pair in rows do
		PH.note(pair[1] .. "-" .. label, tostring(#pair[2]:GetTouchingParts()) .. "/" .. tostring(#pair[3]:GetTouchingParts()))
	end
end
read("created")
PH.at(1, function() read("initial") end)
PH.at(2, function()
	for _, pair in rows do pair[3].Position = pair[2].Position + Vector3.xAxis * 2 end
	read("tangent")
end)
PH.at(3, function()
	for _, pair in rows do pair[3].Position = pair[2].Position + Vector3.xAxis * 2.01 end
	read("gap")
end)
PH.at(4, function()
	for _, pair in rows do pair[3].Position = pair[2].Position + Vector3.xAxis * 1.99 end
	read("shallow")
end)
PH.trace(rows[1][2])
PH.run()

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
