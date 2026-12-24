-- Which side owns each leg joint (child or parent part) and what BodyHeightScale gives HipHeight then (measure-humanoid/scaling-joint-owner) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- members: Humanoid.HipHeight
-- parity: physics=on
local PH = {}
local __Frames = 15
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
-- the scene, as tools/physics/scenarios/measure-humanoid/scaling-joint-owner.luau has it
local V = Vector3.new
local cases = {}

local function build(name, constraint, owner)
	local model = Instance.new("Model")
	model.Name = name
	local position = V(#cases * 24, 35, 0)
	local function limb(label, size, offset, p0, jointName)
		local part = PH.part({ Name = label, Size = size, Position = position + offset,
			CanCollide = label == "LowerTorso" or label == "UpperTorso" or label == "Head" }, model)
		if not p0 then return part end

		local a0, a1 = Instance.new("Attachment"), Instance.new("Attachment")
		a0.Name, a1.Name = jointName .. "RigAttachment", jointName .. "RigAttachment"
		-- Hip, knee and ankle pivots sit at the top of the child. Both attachments share a world point.
		local isLeg = jointName:find("Hip") or jointName:find("Knee") or jointName:find("Ankle")
		a1.Position = V(0, if isLeg then size.Y / 2 else 0, 0)
		a0.CFrame = p0.CFrame:ToObjectSpace(part.CFrame * a1.CFrame)
		a0.Parent, a1.Parent = p0, part
		local joint
		if constraint then
			joint = Instance.new("AnimationConstraint")
			joint.Attachment0, joint.Attachment1, joint.IsKinematic = a0, a1, true
		else
			joint = Instance.new("Motor6D")
			joint.Part0, joint.Part1 = p0, part
			joint.C0, joint.C1 = a0.CFrame, a1.CFrame
		end
		local rightLeg = isLeg and jointName:sub(1, 5) == "Right"
		local childOwns = owner == "all" or (owner == "right" and rightLeg)
			or (owner == "root" and jointName == "Root")
			or (owner == "root-right" and (jointName == "Root" or rightLeg))
		joint.Name = jointName
		joint.Parent = if childOwns then part else p0
		return part
	end

	local root = limb("HumanoidRootPart", V(2, 2, 1), Vector3.zero)
	root.RootPriority = 127
	local lower = limb("LowerTorso", V(2, 0.6, 1), V(0, -0.7, 0), root, "Root")
	local upper = limb("UpperTorso", V(2, 1.4, 1), V(0, 0.3, 0), lower, "Waist")
	limb("Head", V(2, 1, 1), V(0, 1.5, 0), upper, "Neck")
	for side, sign in { Left = -1, Right = 1 } do
		local arm = limb(side .. "UpperArm", V(1, 0.9, 1), V(sign * 1.5, 0.55, 0), upper, side .. "Shoulder")
		local fore = limb(side .. "LowerArm", V(1, 0.8, 1), V(sign * 1.5, -0.3, 0), arm, side .. "Elbow")
		limb(side .. "Hand", V(1, 0.3, 1), V(sign * 1.5, -0.85, 0), fore, side .. "Wrist")
		local extra = if side == "Right" then 0.4 else 0
		local thigh = limb(side .. "UpperLeg", V(1, 0.85, 1), V(sign * 0.5, -1.425, 0), lower, side .. "Hip")
		local shin = limb(side .. "LowerLeg", V(1, 0.85 + extra, 1), V(sign * 0.5, -2.275 - extra / 2, 0), thigh, side .. "Knee")
		limb(side .. "Foot", V(1, 0.3, 1), V(sign * 0.5, -2.85 - extra, 0), shin, side .. "Ankle")
	end
	PH.part({ Name = "Floor", Size = V(22, 1, 22), Position = position - V(0, 3.5, 0), Anchored = true })
	local humanoid = Instance.new("Humanoid")
	humanoid.RigType, humanoid.HipHeight = Enum.HumanoidRigType.R15, 2
	model.PrimaryPart = root
	humanoid.Parent, model.Parent = model, workspace
	if game:GetService("RunService"):IsServer() then root:SetNetworkOwner(nil) end
	table.insert(cases, { model = model, h = humanoid, root = root })
end

local function chain(model, side)
	local lower = model.LowerTorso
	local thigh, shin, foot = model[side .. "UpperLeg"], model[side .. "LowerLeg"], model[side .. "Foot"]
	local hip, knee, ankle = side .. "HipRigAttachment", side .. "KneeRigAttachment", side .. "AnkleRigAttachment"
	return -model.HumanoidRootPart.RootRigAttachment.Position.Y + lower.RootRigAttachment.Position.Y
		- lower[hip].Position.Y + thigh[hip].Position.Y - thigh[knee].Position.Y + shin[knee].Position.Y
		- shin[ankle].Position.Y + foot[ankle].Position.Y + foot.Size.Y / 2
end

local function read(t, phase)
	local root, model = t.root, t.model
	local a = root.RootRigAttachment
	PH.note(model.Name .. "-" .. phase, string.format("%.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g",
		if t.value then t.value.Value else 0, t.h.HipHeight, root.Size.Y, a.Position.Y,
		if a:FindFirstChild("OriginalPosition") then a.OriginalPosition.Value.Y else -999,
		if root:FindFirstChild("OriginalSize") then root.OriginalSize.Value.Y else -999,
		t.h.HipHeight + root.Size.Y / 2, chain(model, "Left"), chain(model, "Right"), t.h.Health))
end

for _, owner in { "none", "root", "right", "root-right", "all" } do build("motor-" .. owner, false, owner) end
for _, owner in { "none", "all" } do build("constraint-" .. owner, true, owner) end
for _, t in cases do read(t, "created") end
PH.at(2, function()
	for _, t in cases do
		for _, name in { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" } do
			local v = Instance.new("NumberValue")
			v.Name, v.Value = name, 1
			if name == "BodyHeightScale" then t.value = v end
			v.Parent = t.h
			read(t, "attached-" .. name)
		end
	end
end)
for _, target in { { 5, 0.75 }, { 8, 1.5 }, { 11, 1 } } do
	PH.at(target[1], function()
		for _, t in cases do
			read(t, "before")
			t.value.Value = target[2]
			read(t, "inline")
		end
	end)
	PH.at(target[1] + 1, function() for _, t in cases do read(t, "next") end end)
end
PH.run(15)

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
