-- WorldModel as Roblox's reference states it (expected/docs_world_model.txt names the pages): a WorldRoot (itself a
-- Model) whose UseWorkspaceCollisionGroups is false by default and takes true
-- members: WorldModel.UseWorkspaceCollisionGroups
local World = Instance.new("WorldModel")
print("classname " .. World.ClassName)
-- WorldModel inherits WorldRoot, which inherits Model
print("isa " .. tostring(World:IsA("WorldRoot")) .. " " .. tostring(World:IsA("Model")) .. " " .. tostring(World:IsA("PVInstance")))
-- "When false (default), this WorldModel uses its own collision groups"
print("use-workspace-groups-default " .. tostring(World.UseWorkspaceCollisionGroups))
print("use-workspace-groups-type " .. type(World.UseWorkspaceCollisionGroups))
World.UseWorkspaceCollisionGroups = true
print("use-workspace-groups-set " .. tostring(World.UseWorkspaceCollisionGroups))
World.UseWorkspaceCollisionGroups = false
print("use-workspace-groups-reset " .. tostring(World.UseWorkspaceCollisionGroups))
