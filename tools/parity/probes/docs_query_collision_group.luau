-- The CollisionGroup of RaycastParams and OverlapParams (https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#CollisionGroup):
-- a query with none set runs as the Default group and skips parts in a group set not to collide with Default; a query in
-- that group hits its own group (groups collide by default) and skips Default; once the group is set not to collide with
-- itself the query hits nothing. Checked as a server script (a client may not register groups, says so and stops). Two
-- anchored boxes stacked under a downward ray and inside one query box; the scene is 256 studs out.
local Group = "DocsQueryGhost"
local Registered, Refusal = pcall(function()
	workspace:RegisterCollisionGroup(Group)
end)
if not Registered then
	print("register error " .. P.err(Refusal))
	return
end
workspace:CollisionGroupSetCollidable(Group, "Default", false)
local Root = Instance.new("Folder")
Root.Name = "DocsQueryCollisionGroup"
Root.Parent = workspace
local function Box(Name, Y)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Vector3.new(8, 2, 8)
	Made.Position = Vector3.new(256, Y, 256)
	Made.Parent = Root
	return Made
end
local Top = Box("Top", 40)
Top.CollisionGroup = Group
Box("Bottom", 30)
local function Cast(CollisionGroup)
	local Params = RaycastParams.new()
	if CollisionGroup then
		Params.CollisionGroup = CollisionGroup
	end
	local Result = workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, -64, 0), Params)
	return if Result then Result.Instance.Name else "nil"
end
local function Overlap(CollisionGroup)
	local Params = OverlapParams.new()
	if CollisionGroup then
		Params.CollisionGroup = CollisionGroup
	end
	local Names = {}
	for _, Part in workspace:GetPartBoundsInBox(CFrame.new(256, 35, 256), Vector3.new(4, 16, 4), Params) do
		table.insert(Names, Part.Name)
	end
	table.sort(Names)
	return "[" .. table.concat(Names, " ") .. "]"
end

-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#CollisionGroup: "If this property is omitted, the raycast assumes the Default collision group."
print("raycast no group", Cast(nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#CollisionGroup: "If this property is omitted, the operation assumes the Default collision group."
print("overlap no group", Overlap(nil))
-- docs: https://create.roblox.com/docs/workspace/collisions#configure-group-collisions: "Under default configuration, objects in all groups collide with each other."
print("raycast in group", Cast(Group))
print("overlap in group", Overlap(Group))
workspace:CollisionGroupSetCollidable(Group, Group, false)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#CollisionGroup: "Parts in collision groups that are set to not collide with this group are ignored."
print("raycast in group, not self-colliding", Cast(Group))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#CollisionGroup: "Parts in collision groups that are set to not collide with this group are ignored."
print("overlap in group, not self-colliding", Overlap(Group))
Root:Destroy()
workspace:UnregisterCollisionGroup(Group)
