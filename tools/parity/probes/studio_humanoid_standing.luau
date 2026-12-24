-- What holds a Humanoid up when its parts don't collide: R15 and R6 bodies over an anchored slab, one property changed at a time (what
-- collides, HipHeight, the root's height, the limbs' names, scale values, a moved Humanoid, a slab that doesn't collide). Each line is a
-- body after 1.5 s, then, where it found the floor, after a second of Humanoid:Move. The reference: HipHeight "Determines the distance (in studs) off the ground the
-- RootPart should be when the humanoid is standing"; an R15's height is half the root plus HipHeight, an R6's adds its leg.
-- members: Humanoid.HipHeight, Humanoid:Move, Humanoid.FloorMaterial, Humanoid:GetState
-- parity: physics=on
local V = Vector3.new
local TOP = 200
local lanes = {}
local function block(parent, name, size, at, collide)
	local p = Instance.new("Part")
	p.Name, p.Size, p.Position, p.CanCollide = name, size, at, collide
	p.Parent = parent
	return p
end
local SCALES = { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" }
-- rig: "R15" (15 parts), "R6" (7 parts), "mixed" (an R15 Humanoid over an R6 body's parts), "root" (an R15 Humanoid and a root alone)
-- solid: "all", "limbs" (all but the root) or nothing
local function body(name, o, at)
	local m = Instance.new("Model")
	m.Name = name
	local function limb(part, size, offset, parent, joint)
		local p = block(m, part, size, at + offset, o.solid == "all" or (o.solid == "limbs" and parent ~= nil))
		if parent then
			local j = Instance.new("Motor6D")
			j.Name, j.Part0, j.Part1 = joint, parent, p
			j.C0 = parent.CFrame:ToObjectSpace(p.CFrame)
			j.Parent = parent
		end
		return p
	end
	local r = limb("HumanoidRootPart", V(2, o.rootY or 2, 1), Vector3.zero)
	r.RootPriority = 127
	if o.rig == "R15" then
		local lower = limb("LowerTorso", V(2, 0.4, 1), V(0, -0.4, 0), r, "Root")
		local upper = limb("UpperTorso", V(2, 1.2, 1), V(0, 0.4, 0), lower, "Waist")
		limb("Head", V(1, 1, 1), V(0, 1.5, 0), upper, "Neck")
		for side, x in { Left = -1, Right = 1 } do
			local arm = limb(side .. "UpperArm", V(1, 1, 1), V(x * 1.5, 0.5, 0), upper, side .. "Shoulder")
			local fore = limb(side .. "LowerArm", V(1, 1, 1), V(x * 1.5, -0.5, 0), arm, side .. "Elbow")
			limb(side .. "Hand", V(1, 0.3, 1), V(x * 1.5, -1.15, 0), fore, side .. "Wrist")
			local thigh = limb(side .. "UpperLeg", V(1, 1.2, 1), V(x * 0.5, -1.2, 0), lower, side .. "Hip")
			local shin = limb(side .. "LowerLeg", V(1, 0.9, 1), V(x * 0.5, -2.25, 0), thigh, side .. "Knee")
			limb(side .. "Foot", V(1, 0.3, 1), V(x * 0.5, -2.85, 0), shin, side .. "Ankle")
		end
	elseif o.rig ~= "root" then
		local torso = limb("Torso", V(2, 2, 1), Vector3.zero, r, "RootJoint")
		limb("Head", V(1, 1, 1), V(0, 1.5, 0), torso, "Neck")
		for side, x in { Left = -1, Right = 1 } do
			limb(side .. " Arm", V(1, 2, 1), V(x * 1.5, 0, 0), torso, side .. " Shoulder")
			limb(side .. " Leg", V(1, 2, 1), V(x * 0.5, -2, 0), torso, side .. " Hip")
		end
	end
	m.PrimaryPart = r
	return m, r
end
local function humanoid(o)
	local h = Instance.new("Humanoid")
	h.RigType = if o.rig == "R6" then Enum.HumanoidRigType.R6 else Enum.HumanoidRigType.R15
	h.RequiresNeck, h.BreakJointsOnDeath = false, false
	h.HipHeight = o.hip or 0
	if o.manual then h.AutomaticScalingEnabled = false end
	for _, name in o.scales or {} do
		local n = Instance.new("NumberValue")
		n.Name, n.Value, n.Parent = name, 1, h
	end
	return h
end
local function lane(name, o)
	local at = V(#lanes * 60, TOP, 0)
	local floor = block(workspace, "Slab", V(50, 2, 50), at - V(0, 1, 0), not o.ghost)
	floor.Anchored, floor.Material = true, Enum.Material.Concrete
	local m, r = body(name, o, at + V(0, o.from or 5, 0))
	local h
	if o.moved then
		-- (the Humanoid of a body that is in the Workspace already, taken over by this one)
		local old, oldRoot = body("Old", { rig = "R15" }, at + V(0, 40, 0))
		oldRoot.Anchored = true
		h = humanoid({ rig = "R15", hip = 2, scales = SCALES })
		h.Parent, old.Parent = old, workspace
		task.wait(0.1)
		h.Parent = m
		h.HipHeight = o.hip or 0
		old:Destroy()
	else
		h = humanoid(o)
		h.Parent = m
	end
	m.Parent = workspace
	table.insert(lanes, { name = name, m = m, h = h, r = r, at = at, floor = floor })
end

lane("R15 hip 2, all collide", { rig = "R15", hip = 2, solid = "all" })
lane("R15 hip 2, root alone doesn't", { rig = "R15", hip = 2, solid = "limbs" })
lane("R15 hip 2, none collide", { rig = "R15", hip = 2 })
lane("R6 hip 0, all collide", { rig = "R6", solid = "all" })
lane("R6 hip 0, root alone doesn't", { rig = "R6", solid = "limbs" })
lane("R6 hip 0, none collide", { rig = "R6" })
lane("R15 hip 2, none collide, slab neither", { rig = "R15", hip = 2, ghost = true })
lane("R6 hip 0, none collide, slab neither", { rig = "R6", ghost = true })
for _, hip in { 1, 0.5, 0.1, 0, -0.5, -1 } do
	lane("R15 hip " .. hip .. ", none collide", { rig = "R15", hip = hip })
	lane("mixed hip " .. hip .. ", none collide", { rig = "mixed", hip = hip })
end
lane("R15 hip 0, all collide", { rig = "R15", solid = "all" })
lane("mixed hip 0, all collide", { rig = "mixed", solid = "all" })
lane("mixed hip 0, root alone doesn't", { rig = "mixed", solid = "limbs" })
lane("root hip 0", { rig = "root" })
lane("root hip 1", { rig = "root", hip = 1 })
lane("mixed hip 0, root 1 high", { rig = "mixed", rootY = 1 })
lane("mixed hip 0, root 4 high", { rig = "mixed", rootY = 4 })
lane("mixed hip 0, starts standing", { rig = "mixed", from = 1 })
for _, c in { { 2, -0.01 }, { 2, -0.1 }, { 2, -0.19 }, { 2, -0.21 }, { 4, -0.39 }, { 4, -0.41 }, { 1, -0.09 }, { 1, -0.11 } } do
	lane(`root {c[1]} high, hip {c[2]}, starts standing`, { rig = "root", rootY = c[1], hip = c[2], from = c[1] / 2 + c[2] })
end
lane("mixed hip 0, four scales", { rig = "mixed", scales = SCALES })
lane("mixed hip 0, a height scale", { rig = "mixed", scales = { "BodyHeightScale" } })
lane("mixed hip 0, four scales, automatic scaling off", { rig = "mixed", scales = SCALES, manual = true })
lane("mixed hip 2, four scales", { rig = "mixed", hip = 2, scales = SCALES })
lane("root hip 2, four scales", { rig = "root", hip = 2, scales = SCALES })
lane("mixed hip 0, moved Humanoid", { rig = "mixed", moved = true })
lane("mixed hip 2, moved Humanoid", { rig = "mixed", hip = 2, moved = true })

local function number(n) return (string.gsub(string.format("%.2f", n), "^%-0%.00$", "0.00")) end
local function standing(l)
	local y = l.r.Position.Y - l.at.Y
	if y < -5 then return "fell through" end
	-- (a body that found no floor lies on what collides of it. How far a resting part sinks in is tools/physics' question, not this one's.)
	if l.h.FloorMaterial == Enum.Material.Air then return string.format("lies at %.1f", y) end
	return "height " .. number(y)
end
local function solid(l)
	local names = {}
	for _, p in l.m:GetChildren() do
		if p:IsA("BasePart") and p.CanCollide then table.insert(names, p.Name) end
	end
	table.sort(names)
	return if #names == 0 then "none" else table.concat(names, " ")
end
task.wait(1.5)
for _, l in lanes do
	print(`{l.name}: {standing(l)}, {l.h:GetState().Name}, {l.h.FloorMaterial.Name}, HipHeight {number(l.h.HipHeight)}, collide: {solid(l)}`)
end
for _, l in lanes do
	l.x, l.found = l.r.Position.X, l.h.FloorMaterial ~= Enum.Material.Air
	l.h:Move(V(1, 0, 0))
end
task.wait(1)
for _, l in lanes do
	-- (a body that found no floor lies on what collides, or falls: how far it slides differs from one play test to the next)
	if not l.found then continue end
	local x = l.r.Position.X - l.x
	print(`{l.name}: {if x > 10 then "walks" elseif x < 0.5 then "stays" else "drags"}, {standing(l)}, {l.h:GetState().Name}`)
end
for _, l in lanes do
	l.m:Destroy()
	l.floor:Destroy()
end
