-- The error cases the collision group pages state, as call outcomes (ok/error only: the pages quote no error text):
-- setting collidability with an unregistered group, unregistering "Default", and CanCollideWith with a non-BasePart.
local PhysicsService = game:GetService("PhysicsService")
local function Status(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#CollisionGroupSetCollidable: "This method will throw an error if either of the groups is unregistered in this world"
print("SetCollidable, first group unregistered: " .. Status(workspace.CollisionGroupSetCollidable, workspace, "DocsNeverRegistered", "Default", false))
print("SetCollidable, second group unregistered: " .. Status(workspace.CollisionGroupSetCollidable, workspace, "Default", "DocsNeverRegistered", false))
print("SetCollidable, both unregistered: " .. Status(workspace.CollisionGroupSetCollidable, workspace, "DocsNeverA", "DocsNeverB", true))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService#CollisionGroupSetCollidable: "This method will throw an error if either of the groups is unregistered"
print("PhysicsService SetCollidable, unregistered: " .. Status(PhysicsService.CollisionGroupSetCollidable, PhysicsService, "Default", "DocsNeverRegistered", false))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#UnregisterCollisionGroup: "If the reserved name \"Default\" is provided or if the method is called from a client, it will throw an error"
print("Unregister Default: " .. Status(workspace.UnregisterCollisionGroup, workspace, "Default"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService#UnregisterCollisionGroup: "If the reserved name \"Default\" is provided or if the method is called from a client, it will throw an error"
print("PhysicsService Unregister Default: " .. Status(PhysicsService.UnregisterCollisionGroup, PhysicsService, "Default"))
-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "one Default collision group which cannot be renamed or deleted"
print("Default still registered: " .. tostring(workspace:IsCollisionGroupRegistered("Default")))

local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local Folder = Instance.new("Folder")
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanCollideWith: "This function will error if the specified part is not a BasePart"
print("CanCollideWith a Folder: " .. Status(Part.CanCollideWith, Part, Folder))
print("CanCollideWith nil: " .. Status(Part.CanCollideWith, Part, nil))
print("CanCollideWith the Workspace: " .. Status(Part.CanCollideWith, Part, workspace))
Folder:Destroy()
Part:Destroy()
