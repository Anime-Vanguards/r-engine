-- parity: loopback physics=on
-- Collision filtering in simulation, as the Collisions guide states it: blocks dropped 1 stud above an anchored floor on
-- the server, where a plain block lands on it and Touched fires, a CanCollide false block passes through (and still
-- touches it), a CanCollide false and CanTouch false block passes through without touching, a block in a group set not
-- to collide with the floor's passes through, a block tied to the floor by a NoCollisionConstraint passes through, and a
-- block tied by one to some other part still lands. After 60 frames a block that passed through is far below the floor.
--- server
local RunService = game:GetService("RunService")
workspace:RegisterCollisionGroup("DocsFloor")
workspace:RegisterCollisionGroup("DocsPass")
workspace:CollisionGroupSetCollidable("DocsFloor", "DocsPass", false)

local FloorY = 300
local Floor = Instance.new("Part")
Floor.Name = "Floor"
Floor.Anchored = true
Floor.CanCollide = true
Floor.CanTouch = true
Floor.Size = Vector3.new(80, 4, 20)
Floor.CFrame = CFrame.new(0, FloorY, 0)
Floor.CollisionGroup = "DocsFloor"
Floor.Parent = workspace
local Elsewhere = Instance.new("Part")
Elsewhere.Anchored = true
Elsewhere.CFrame = CFrame.new(0, FloorY + 100, 200)
Elsewhere.Parent = workspace

local Touching = {}
Floor.Touched:Connect(function(Other)
	Touching[Other] = true
end)

local Blocks = {}
local function Block(Name, X, Setup)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = false
	Made.CanCollide = true
	Made.CanTouch = true
	Made.Size = Vector3.new(2, 2, 2)
	Made.CFrame = CFrame.new(X, FloorY + 2 + 1 + 1, 0)
	Setup(Made)
	table.insert(Blocks, Made)
	return Made
end
local Plain = Block("plain block", -30, function() end)
local Ghost = Block("CanCollide false block", -20, function(Made)
	Made.CanCollide = false
end)
local NoTouch = Block("CanCollide false, CanTouch false block", -10, function(Made)
	Made.CanCollide = false
	Made.CanTouch = false
end)
local Grouped = Block("block in a group not colliding with the floor's", 0, function(Made)
	Made.CollisionGroup = "DocsPass"
end)
local Unlinked = Block("block with a NoCollisionConstraint to the floor", 10, function(Made)
	local Constraint = Instance.new("NoCollisionConstraint")
	Constraint.Part0 = Made
	Constraint.Part1 = Floor
	Constraint.Enabled = true
	Constraint.Parent = Made
end)
local LinkedElsewhere = Block("block with a NoCollisionConstraint to another part", 20, function(Made)
	local Constraint = Instance.new("NoCollisionConstraint")
	Constraint.Part0 = Made
	Constraint.Part1 = Elsewhere
	Constraint.Enabled = true
	Constraint.Parent = Made
end)
for _, Made in Blocks do
	Made.Parent = workspace
	Made:SetNetworkOwner(nil)
end

local Frames = 0
local Done = Instance.new("BindableEvent")
local Connection = RunService.Heartbeat:Connect(function()
	Frames += 1
	if Frames == 60 then
		Done:Fire()
	end
end)
Done.Event:Wait()
Connection:Disconnect()

local FloorTop, FloorBottom = FloorY + 2, FloorY - 2
local function Where(Made)
	local Y = Made.Position.Y
	return if Y > FloorTop then "on the floor" elseif Y < FloorBottom - 10 then "below the floor" else "inside the floor"
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanCollide: "CanCollide determines whether a part will physically interact with other parts"
print(Plain.Name .. ": " .. Where(Plain))
-- docs: https://create.roblox.com/docs/workspace/collisions#touched: "The Touched event fires when a BasePart comes in contact with another"
print(Plain.Name .. " touched the floor: " .. tostring(Touching[Plain] == true))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanCollide: "When disabled, other parts can pass through the part uninterrupted"
print(Ghost.Name .. ": " .. Where(Ghost))
-- docs: https://create.roblox.com/docs/workspace/collisions#collision-events: "Even if CanCollide is disabled for a part, you can detect touch and non‑touch through Touched and TouchEnded events"
print(Ghost.Name .. " touched the floor: " .. tostring(Touching[Ghost] == true))
print(NoTouch.Name .. ": " .. Where(NoTouch))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanTouch: "If true, other touching parts must also have CanTouch set to true for touch events to fire"
print(NoTouch.Name .. " touched the floor: " .. tostring(Touching[NoTouch] == true))
-- docs: https://create.roblox.com/docs/workspace/collisions#collision-groups: "Parts within non‑colliding groups pass through each other completely, even if both parts have their CanCollide property set to true"
print(Grouped.Name .. ": " .. Where(Grouped))
-- docs: https://create.roblox.com/docs/reference/engine/classes/NoCollisionConstraint: "The NoCollisionConstraint prevents collisions between two specific parts, but those parts may still register collisions with the rest of the world"
print(Unlinked.Name .. ": " .. Where(Unlinked))
-- docs: https://create.roblox.com/docs/workspace/collisions#part-to-part-filtering: "Connected parts will not collide with each other, but they can still collide with other objects"
print(LinkedElsewhere.Name .. ": " .. Where(LinkedElsewhere))

for _, Made in Blocks do
	Made:Destroy()
end
Floor:Destroy()
Elsewhere:Destroy()
workspace:UnregisterCollisionGroup("DocsFloor")
workspace:UnregisterCollisionGroup("DocsPass")
P.meet("done")
--- client
P.meet("done")
