-- A WorldModel's own collision group state as the docs describe it without registering anything: UseWorkspaceCollisionGroups
-- starts false, the per-world group limit, CollisionGroupsAreCollidable for unregistered groups, and
-- CollisionGroupSetCollidable's error for them.
local World = Instance.new("WorldModel")
World.Parent = workspace
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldModel#UseWorkspaceCollisionGroups: "When false (default), this WorldModel uses its own collision groups for all collision-related behavior"
print("UseWorkspaceCollisionGroups: " .. tostring(World.UseWorkspaceCollisionGroups))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetMaxCollisionGroups: "the maximum number of collision groups the engine supports per world. This value is currently 32"
print("max groups: " .. P.try(World.GetMaxCollisionGroups, World))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#CollisionGroupsAreCollidable: "This method will also return true if either of the groups are unregistered in this world"
print("unregistered pair: " .. P.try(World.CollisionGroupsAreCollidable, World, "DocsNeverA", "DocsNeverB"))
print("unregistered with Default: " .. P.try(World.CollisionGroupsAreCollidable, World, "DocsNeverA", "Default"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#CollisionGroupSetCollidable: "This method will throw an error if either of the groups is unregistered in this world"
print("SetCollidable, unregistered: " .. (if pcall(World.CollisionGroupSetCollidable, World, "DocsNeverA", "DocsNeverB", false) then "ok" else "error"))
World.UseWorkspaceCollisionGroups = true
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldModel#UseWorkspaceCollisionGroups: "When true, this WorldModel uses Workspace collision groups"
print("UseWorkspaceCollisionGroups after setting: " .. tostring(World.UseWorkspaceCollisionGroups))
World:Destroy()
