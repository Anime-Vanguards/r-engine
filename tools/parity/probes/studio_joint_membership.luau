-- Each constraint class's Enabled, Active, Attachment:GetConstraints and BasePart:GetJoints membership, and a hub's
-- GetJoints, GetConstraints and GetConnectedParts, as ends anchor, disable, detach and move (measure-constraints/joint-membership) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- members: Attachment:GetConstraints, BasePart:GetJoints, BasePart:GetConnectedParts
-- parity: physics=on
local PH = {}
local __Frames = 96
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
-- the scene, as tools/physics/scenarios/measure-constraints/joint-membership.luau has it less its frame clock, mass notes and solver force reads
local group = Instance.new("Folder", workspace)
local oldGravity = workspace.Gravity
workspace.Gravity = 0
local origin = Vector3.new(0, 128, 0)
local function body(label, pose, density, anchored)
	local part = PH.part({
		Name = label,
		Size = Vector3.new(2, 2, 2),
		CFrame = pose,
		Anchored = anchored,
		CanCollide = false,
		CanTouch = false,
		CustomPhysicalProperties = PhysicalProperties.new(density, 0, 0),
	}, group)
	if not anchored then
		if game:GetService("RunService"):IsServer() then part:SetNetworkOwner(nil) end
		assert(not game:GetService("RunService"):IsServer() or part:GetNetworkOwner() == nil)
		PH.trace(part, label)
	end
	return part
end
-- A freely translating cube measures elapsed physics time independently of the callback clock.
local clockBody = body("timebase", CFrame.new(0, 200, 0), 1, false)
clockBody.AssemblyLinearVelocity = Vector3.xAxis * 12
local function attachment(part, pose)
	local a = Instance.new("Attachment")
	a.CFrame = pose or CFrame.identity
	a.Parent = part
	return a
end

local elsewhere = Instance.new("WorldModel", group)
local function listed(inst, method, constraint)
	local ok, list = pcall(function() return inst[method](inst) end)
	return if ok then tostring(table.find(list, constraint) ~= nil) else "unavailable"
end
for _, class in {
	"HingeConstraint", "BallSocketConstraint", "PrismaticConstraint", "CylindricalConstraint", "UniversalConstraint",
	"SpringConstraint", "RopeConstraint", "RodConstraint", "TorsionSpringConstraint", "PlaneConstraint",
	"AlignPosition", "AlignOrientation", "LinearVelocity", "AngularVelocity", "VectorForce", "Torque", "LineForce",
} do
	local first = body(class .. ".light", CFrame.new(origin), 1, false)
	local second = body(class .. ".heavy", CFrame.new(origin), 10, false)
	local a = attachment(first)
	local b = attachment(second)
	local samePart = attachment(first, CFrame.new(0, 0.5, 0))
	local c = Instance.new(class)
	c.Attachment0 = a
	c.Attachment1 = b
	if class == "UniversalConstraint" then b.CFrame = CFrame.Angles(math.pi / 2, 0, 0) end
	if class == "RodConstraint" or class == "RopeConstraint" or class == "SpringConstraint" or class == "LineForce" then
		second.CFrame = CFrame.new(origin + Vector3.xAxis * 4)
		if class == "SpringConstraint" then c.Stiffness = 64; c.FreeLength = 3
		elseif class == "LineForce" then c.Magnitude = 16; c.ReactionForceEnabled = true
		else c.Length = 4 end
	end
	if class == "AngularVelocity" then c.MaxTorque = 16; c.AngularVelocity = Vector3.xAxis * 4 end
	if class == "Torque" then c.Torque = Vector3.xAxis * 16 end
	if class == "VectorForce" then c.Force = Vector3.xAxis * 16 end
	if class == "LinearVelocity" then c.VectorVelocity = Vector3.xAxis * 4; c.MaxForce = 16 end
	c.Parent = first
	second.AssemblyLinearVelocity = Vector3.new(4, -2, 1)
	second.AssemblyAngularVelocity = Vector3.new(3, 1, -2)

	for _, f in { 10, 20, 29, 37, 45, 53, 61, 69, 77, 85, 93 } do
		PH.at(f, function()
			local state = { tostring(c.Enabled), tostring(c.Active), listed(a, "GetConstraints", c),
				listed(b, "GetConstraints", c), listed(first, "GetJoints", c), listed(second, "GetJoints", c),
				tostring(first.AssemblyRootPart == second.AssemblyRootPart) }
			PH.note(class .. ".state", table.concat(state, " "))
		end)
	end
	PH.at(15, function() first.Anchored = true end)
	PH.at(25, function() c.Enabled = false end)
	PH.at(33, function() c.Attachment1 = nil; c.Enabled = true end)
	PH.at(41, function() c.Attachment1 = samePart end)
	local weld
	PH.at(49, function()
		c.Attachment1 = b
		first.Anchored = false
		if game:GetService("RunService"):IsServer() then first:SetNetworkOwner(nil) end
		weld = Instance.new("WeldConstraint")
		weld.Part0, weld.Part1, weld.Parent = first, second, first
	end)
	PH.at(57, function() weld:Destroy(); second.Parent = elsewhere end)
	PH.at(65, function() second.Parent = group; if game:GetService("RunService"):IsServer() then second:SetNetworkOwner(nil) end end)
	PH.at(73, function() c.Parent = nil end)
	PH.at(81, function() c.Parent = first end)
	PH.at(89, function() b.Position += Vector3.yAxis end)
end
local hub = body("hub", CFrame.new(origin), 1, false)
local hubAttachment = attachment(hub)
local spokes = {}
for i, class in { "HingeConstraint", "RopeConstraint", "WeldConstraint", "RodConstraint" } do
	local spoke = body("spoke" .. i, CFrame.new(origin + Vector3.zAxis * i), 1, false)
	local c = Instance.new(class)
	c.Name = "joint" .. i
	if class == "WeldConstraint" then
		c.Part0, c.Part1 = hub, spoke
	else
		c.Attachment0, c.Attachment1 = hubAttachment, attachment(spoke)
	end
	c.Parent = hub
	spokes[i] = c
end
local function names(instances)
	local list = {}
	for _, inst in instances do table.insert(list, inst.Name) end
	return table.concat(list, ",")
end
for _, f in { 10, 25, 45, 70, 90 } do
	PH.at(f, function()
		PH.note("hub.joints", names(hub:GetJoints()))
		PH.note("hub.attachments", names(hubAttachment:GetConstraints()))
		PH.note("hub.direct", names(hub:GetConnectedParts(false)))
		PH.note("hub.recursive", names(hub:GetConnectedParts(true)))
	end)
end
PH.at(15, function() spokes[1].Enabled = false end)
PH.at(35, function() spokes[2].Attachment0 = nil end)
PH.at(55, function() spokes[2].Attachment0 = hubAttachment end)
PH.at(75, function() spokes[1].Enabled = true end)
PH.run(96)
group:Destroy()
workspace.Gravity = oldGravity

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
