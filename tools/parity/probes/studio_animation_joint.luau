-- An AnimationConstraint's defaults, and its Active and whether its parts share a root over frames as it is driven,
-- disabled and enabled again (measure-constraints/animation-joint) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- not counted (no entry in the documented lists): AnimationConstraint.Active
-- parity: physics=on
local PH = {}
local __Frames = 156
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
-- the scene, as tools/physics/scenarios/measure-constraints/animation-joint.luau has it less its frame clock
local group = Instance.new("Folder", workspace)
local oldGravity = workspace.Gravity
workspace.Gravity = 0
local origin = CFrame.new(0, 128, 0)
local function body(label, pose, anchored, density)
	local p = PH.part({
		Name = label,
		Size = Vector3.new(2, 2, 2),
		CFrame = pose,
		Anchored = anchored,
		CanCollide = false,
		CanTouch = false,
		CustomPhysicalProperties = PhysicalProperties.new(density, 0, 0),
	}, group)
	if not anchored then
		if game:GetService("RunService"):IsServer() then p:SetNetworkOwner(nil) end
		assert(not game:GetService("RunService"):IsServer() or p:GetNetworkOwner() == nil)
		PH.trace(p, label)
	end
	return p
end
local timebase = body("timebase", CFrame.new(0, 200, 0), false, 1)
timebase.AssemblyLinearVelocity = Vector3.xAxis * 12
local canSlide, slider = pcall(Instance.new, "SlidingBallConstraint")
PH.note("sliding.creatable", canSlide)
if canSlide then slider:Destroy() end
local canAnimate, fresh = pcall(Instance.new, "AnimationConstraint")
PH.note("animation.creatable", canAnimate)
if canAnimate then
	PH.note("animation.defaults", string.format("%s %.9g %.9g %.9g %.9g %.9g %.9g",
		tostring(fresh.IsKinematic), fresh.LinearStrength, fresh.AngularStrength, fresh.LinearDamping, fresh.AngularDamping,
		fresh.MaxForce, fresh.MaxTorque))
	fresh:Destroy()
	for _, t in {
		{ "soft", 0.02, 1, 100000, 1, false, false }, { "double", 0.04, 1, 100000, 1, false, false },
		{ "elastic", 0.02, 0, 100000, 1, false, false }, { "weak", 0.5, 1, 16, 1, false, false },
		{ "heavy", 0.5, 1, 16, 2, false, false }, { "free", 0.5, 1, 16, 1, true, false },
		{ "kinematic", 0.02, 1, 0, 1, false, true },
	} do
		local label = "animation." .. t[1]
		local base = body(label .. ".ref", origin, not t[6], 1)
		local part = body(label, origin * CFrame.new(2, 0, 0) * CFrame.Angles(math.rad(30), 0, 0), false, t[5])
		local c = Instance.new("AnimationConstraint")
		c.Attachment0 = Instance.new("Attachment", base)
		c.Attachment1 = Instance.new("Attachment", part)
		c.IsKinematic = t[7]
		c.LinearStrength, c.AngularStrength = t[2], t[2]
		c.LinearDamping, c.AngularDamping = t[3], t[3]
		c.MaxForce, c.MaxTorque = t[4], t[4]
		c.Parent = part
		PH.at(65, function() c.Transform = CFrame.new(1, 0, 0) * CFrame.Angles(math.rad(-15), 0, 0) end)
		PH.at(119, function() c.Enabled = false end)
		PH.at(137, function() c.Enabled = true end)
		for _, f in { 2, 40, 90, 124, 145 } do
			PH.at(f, function()
				PH.note(label .. ".state", tostring(c.Active) .. " " .. tostring(base.AssemblyRootPart == part.AssemblyRootPart))
			end)
		end
	end
end
PH.at(100, function() workspace.Gravity = 24 end)
PH.run(156)
group:Destroy()
workspace.Gravity = oldGravity

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
