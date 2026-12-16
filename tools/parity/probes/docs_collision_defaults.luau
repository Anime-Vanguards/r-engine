-- What the docs state about a world's collision groups before any script changes them: the group limit, the "Default"
-- group every part starts in, and CollisionGroupsAreCollidable for groups that were never registered.
local PhysicsService = game:GetService("PhysicsService")

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetMaxCollisionGroups: "the maximum number of collision groups the engine supports per world. This value is currently 32"
print("workspace max groups: " .. P.try(workspace.GetMaxCollisionGroups, workspace))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService#GetMaxCollisionGroups: "Returns the maximum number of collision groups the engine supports. This value is currently 32"
print("PhysicsService max groups: " .. P.try(PhysicsService.GetMaxCollisionGroups, PhysicsService))

-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "The editor includes one Default collision group which cannot be renamed or deleted"
print("Default registered: " .. P.try(workspace.IsCollisionGroupRegistered, workspace, "Default"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService: "Existing PhysicsService calls will forward to Workspace"
print("Default registered (PhysicsService): " .. P.try(PhysicsService.IsCollisionGroupRegistered, PhysicsService, "Default"))

local Ok, Groups = pcall(workspace.GetRegisteredCollisionGroups, workspace)
local Defaults, Fields = 0, "none"
if Ok and type(Groups) == "table" then
	for _, Entry in Groups do
		if type(Entry) == "table" and Entry.name == "Default" then
			Defaults += 1
			Fields = `name {typeof(Entry.name)} mask {typeof(Entry.mask)}`
		end
	end
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetRegisteredCollisionGroups: "Each value in the returned table is itself a table and containing two members: mask (integer) ... name (string)"
print("Default entries listed: " .. Defaults)
print("Default entry fields: " .. Fields)

-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "All BaseParts automatically belong to this default group ... meaning that they will collide with all other objects in the Default group"
print("Default with Default: " .. P.try(workspace.CollisionGroupsAreCollidable, workspace, "Default", "Default"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#CollisionGroupsAreCollidable: "This method will also return true if either of the groups are unregistered in this world"
print("Default with unregistered: " .. P.try(workspace.CollisionGroupsAreCollidable, workspace, "Default", "DocsNeverRegistered"))
print("unregistered with unregistered: " .. P.try(workspace.CollisionGroupsAreCollidable, workspace, "DocsNeverA", "DocsNeverB"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService#CollisionGroupsAreCollidable: "This method will also return true if either of the groups are unregistered"
print("unregistered pair (PhysicsService): " .. P.try(PhysicsService.CollisionGroupsAreCollidable, PhysicsService, "DocsNeverA", "Default"))

local Part = Instance.new("Part")
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CollisionGroup: "Parts start off in the default group whose name is \"Default\""
print("new part's group: " .. Part.CollisionGroup)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CollisionGroupId: "Parts start off in the \"Default\" group whose ID is 0"
print("new part's group id: " .. P.num(Part.CollisionGroupId))
Part:Destroy()
