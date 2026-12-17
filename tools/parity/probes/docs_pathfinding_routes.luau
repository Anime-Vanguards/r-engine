-- PathfindingService's routes as Roblox's reference and pathfinding guide state them (expected/docs_pathfinding_routes.txt names the
-- pages): a route's ends and order, agent parameters, jumps, climbs, region modifiers, PassThrough and PathfindingLinks. Only what
-- the pages state is printed: no client's waypoints, which they do not give.
-- members: Path:ComputeAsync, Path:GetWaypoints, Path.Status, PathfindingModifier.Label, PathfindingModifier.PassThrough, PathfindingLink.Attachment0, PathfindingLink.Attachment1, PathfindingLink.IsBidirectional, PathfindingLink.Label
local PathfindingService = game:GetService("PathfindingService")
local function Part(Size, Position, Class)
	local New = Instance.new(Class or "Part")
	New.Anchored = true
	New.Size = Size
	New.Position = Position
	New.Parent = workspace
	return New
end
local function Compute(Parameters, Start, Finish)
	local Path = PathfindingService:CreatePath(Parameters)
	Path:ComputeAsync(Start, Finish)
	return Path
end
local Y = 2000
local Up = Vector3.new(0, 3, 0)
local function Flat(A, B)
	return (Vector3.new(A.X, 0, A.Z) - Vector3.new(B.X, 0, B.Z)).Magnitude
end
local function Has(Path, Test)
	for _, Waypoint in Path:GetWaypoints() do
		if Test(Waypoint) then
			return true
		end
	end
	return false
end

-- an open floor, its top at Y: "a series of waypoints that trace the path from start to end", "ordered from path start to path end"
local Floor = Part(Vector3.new(60, 2, 60), Vector3.new(0, Y - 1, 0))
task.wait(0.2)
local Start, Finish = Vector3.new(-20, Y, 0) + Up, Vector3.new(20, Y, 0) + Up
local Open = Compute(nil, Start, Finish)
local Waypoints = Open:GetWaypoints()
print("open " .. Open.Status.Name)
print("open-ends " .. tostring(Flat(Waypoints[1].Position, Start) < 2) .. " " .. tostring(Flat(Waypoints[#Waypoints].Position, Finish) < 2))
-- "An array of Vector3 positions for each waypoint in the path"
local Points = Open:GetPointCoordinates()
local Same = #Points == #Waypoints
for Index, Point in Points do
	Same = Same and typeof(Point) == "Vector3" and Point == Waypoints[Index].Position
end
print("point-coordinates " .. tostring(Same))
-- WaypointSpacing: "Spacing between intermediate waypoints in path. If set to math.huge, there will be no intermediate waypoints"
print("spacing-huge " .. #Compute({ WaypointSpacing = math.huge }, Start, Finish):GetWaypoints())
local Wide, Narrow = #Compute({ WaypointSpacing = 10 }, Start, Finish):GetWaypoints(), #Compute({ WaypointSpacing = 2 }, Start, Finish):GetWaypoints()
print("spacing-narrower-has-more " .. tostring(Narrow > Wide and Wide > 2))

-- a wall with one door: the route goes through the door; AgentRadius is "the minimum amount of horizontal space", AgentHeight
-- "the minimum amount of vertical space required for empty space to be considered traversable"
local Left = Part(Vector3.new(2, 20, 26), Vector3.new(0, Y + 10, -17))
local Right = Part(Vector3.new(2, 20, 26), Vector3.new(0, Y + 10, 17))
local Lintel = Part(Vector3.new(2, 12, 8), Vector3.new(0, Y + 14, 0))
task.wait(0.2)
Start, Finish = Vector3.new(-20, Y, 15) + Up, Vector3.new(20, Y, 15) + Up
local Door = Compute(nil, Start, Finish)
print("door " .. Door.Status.Name)
print("door-used " .. tostring(Has(Door, function(Waypoint)
	return math.abs(Waypoint.Position.Z) < 4 and math.abs(Waypoint.Position.X) < 8
end)))
print("door-too-narrow " .. Compute({ AgentRadius = 6 }, Start, Finish).Status.Name)
print("door-too-low " .. Compute({ AgentHeight = 12 }, Start, Finish).Status.Name)

-- PassThrough: "Determines if the parts enclosed by the modifier are traversable, even if they would normally be collided with"
local Leaf = Part(Vector3.new(1, 8, 8), Vector3.new(0, Y + 4, 0))
task.wait(0.2)
print("door-closed " .. Compute(nil, Start, Finish).Status.Name)
local Region = Part(Vector3.new(3, 9, 9), Vector3.new(0, Y + 4, 0))
Region.CanCollide = false
local Modifier = Instance.new("PathfindingModifier")
Modifier.Parent = Region
task.wait(0.2)
print("door-region " .. Compute(nil, Start, Finish).Status.Name)
Modifier.PassThrough = true
print("door-pass-through " .. Compute(nil, Start, Finish).Status.Name)
Leaf:Destroy()

-- Label: the region is named in Costs; "A modifier can be defined as non-traversable by setting its value to math.huge"
Modifier.PassThrough = false
Modifier.Label = "DangerZone"
task.wait(0.2)
print("region-cost-1 " .. Compute({ Costs = { DangerZone = 1 } }, Start, Finish).Status.Name)
print("region-cost-huge " .. Compute({ Costs = { DangerZone = math.huge } }, Start, Finish).Status.Name)
print("region-other-label " .. Compute({ Costs = { SafeZone = math.huge } }, Start, Finish).Status.Name)
-- "any material can be defined as non-traversable by setting its value to math.huge"
Region:Destroy()
Floor.Material = Enum.Material.CrackedLava
task.wait(0.2)
print("material-cost-100 " .. Compute({ Costs = { CrackedLava = 100 } }, Start, Finish).Status.Name)
print("material-cost-huge " .. Compute({ Costs = { CrackedLava = math.huge } }, Start, Finish).Status.Name)
for _, Old in { Floor, Left, Right, Lintel } do
	Old:Destroy()
end

-- a region to go round: "you might want characters to avoid a defined region"
local Field = Part(Vector3.new(60, 2, 60), Vector3.new(0, Y - 1, 0))
local Swamp = Part(Vector3.new(10, 6, 30), Vector3.new(0, Y + 3, 0))
Swamp.CanCollide = false
local SwampModifier = Instance.new("PathfindingModifier")
SwampModifier.Label = "Swamp"
SwampModifier.Parent = Swamp
task.wait(0.2)
Start, Finish = Vector3.new(-20, Y, 0) + Up, Vector3.new(20, Y, 0) + Up
local function InSwamp(Waypoint)
	return math.abs(Waypoint.Position.X) < 4 and math.abs(Waypoint.Position.Z) < 14
end
print("region-cheap-crossed " .. tostring(Has(Compute({ WaypointSpacing = 2 }, Start, Finish), InSwamp)))
print("region-dear-crossed " .. tostring(Has(Compute({ WaypointSpacing = 2, Costs = { Swamp = 20 } }, Start, Finish), InSwamp)))
-- PathWaypoint.Label: "The name of the navigation area that generates this waypoint"
print("region-label " .. tostring(Has(Compute({ WaypointSpacing = 2 }, Start, Finish), function(Waypoint)
	return InSwamp(Waypoint) and Waypoint.Label == "Swamp"
end)))
Field:Destroy()
Swamp:Destroy()

-- a ledge 4 studs up: "if the destination can only be reached by the agent jumping but AgentCanJump is false" the computation
-- fails; "Automatic jump links have Jump as their label"
local Low = Part(Vector3.new(30, 2, 30), Vector3.new(-15, Y - 1, 0))
local High = Part(Vector3.new(30, 6, 30), Vector3.new(15, Y + 1, 0))
task.wait(0.2)
Start, Finish = Vector3.new(-15, Y, 0) + Up, Vector3.new(15, Y + 4, 0) + Up
local Jumped = Compute(nil, Start, Finish)
print("jump " .. Jumped.Status.Name)
print("jump-waypoint " .. tostring(Has(Jumped, function(Waypoint)
	return Waypoint.Action == Enum.PathWaypointAction.Jump and Waypoint.Label == "Jump"
end)))
print("jump-not-allowed " .. Compute({ AgentCanJump = false }, Start, Finish).Status.Name)
High:Destroy()

-- a tower 24 studs up with a TrussPart against it: AgentCanClimb, "A climbable path has a Label named Climb"
local Tower = Part(Vector3.new(30, 26, 30), Vector3.new(15, Y + 11, 0))
local Truss = Part(Vector3.new(2, 24, 2), Vector3.new(-1, Y + 12, 0), "TrussPart")
task.wait(0.2)
Finish = Vector3.new(15, Y + 24, 0) + Up
local Climbed = Compute({ AgentCanClimb = true }, Start, Finish)
print("climb " .. Climbed.Status.Name)
print("climb-waypoint " .. tostring(Has(Climbed, function(Waypoint)
	return Waypoint.Label == "Climb"
end)))
print("climb-default " .. Compute(nil, Start, Finish).Status.Name)
Tower:Destroy()
Truss:Destroy()

-- a chasm no jump crosses, and a PathfindingLink over it: "The originating attachment of the link", "The landing attachment of the
-- link", "This label is included in the waypoint generated by this link"; Custom: "A developer-defined custom action is needed to
-- traverse a PathfindingLink"
local Far = Part(Vector3.new(30, 2, 30), Vector3.new(75, Y - 1, 0))
local A, B = Instance.new("Attachment"), Instance.new("Attachment")
A.Position, B.Position = Vector3.new(12, 2, 0), Vector3.new(-12, 2, 0)
A.Parent, B.Parent = Low, Far
task.wait(0.2)
Finish = Vector3.new(75, Y, 0) + Up
print("chasm " .. Compute(nil, Start, Finish).Status.Name)
local Link = Instance.new("PathfindingLink")
Link.Label = "UseBoat"
Link.Attachment0 = A
Link.Attachment1 = B
Link.Parent = workspace
local Crossed = Compute({ Costs = { UseBoat = 2 } }, Start, Finish)
print("link " .. Crossed.Status.Name)
print("link-waypoint " .. tostring(Has(Crossed, function(Waypoint)
	return Waypoint.Label == "UseBoat" and Waypoint.Action == Enum.PathWaypointAction.Custom
end)))
-- IsBidirectional: "Enables a path to traverse a link in both directions. The default value is true"
print("link-back " .. Compute(nil, Finish, Start).Status.Name)
Link.IsBidirectional = false
print("link-back-one-way " .. Compute(nil, Finish, Start).Status.Name)
print("link-forth-one-way " .. Compute(nil, Start, Finish).Status.Name)
Link.Attachment0, Link.Attachment1 = B, A
print("link-turned-forth " .. Compute(nil, Start, Finish).Status.Name)
print("link-turned-back " .. Compute(nil, Finish, Start).Status.Name)
Link.Attachment1 = nil
print("link-one-end " .. Compute(nil, Finish, Start).Status.Name)
Low:Destroy()
Far:Destroy()
Link:Destroy()
