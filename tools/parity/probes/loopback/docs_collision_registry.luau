-- parity: loopback
-- Registering, configuring, renaming and unregistering collision groups as the docs state it: on the server (where the
-- PhysicsService page limits these changes) the groups a script registers, PhysicsService forwarding to the Workspace,
-- collidability between groups and CanCollideWith for parts in them, RenameCollisionGroup leaving parts' CollisionGroup
-- alone, unregistering, and a WorldModel's own group state; on the client, RenameCollisionGroup and
-- UnregisterCollisionGroup throwing. The server removes every group it makes.
local PhysicsService = game:GetService("PhysicsService")
local function Status(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end
--- server
local function Registered(Name)
	return tostring(workspace:IsCollisionGroupRegistered(Name))
end
local function Listed(Name)
	local Count = 0
	for _, Entry in workspace:GetRegisteredCollisionGroups() do
		if Entry.name == Name then
			Count += 1
		end
	end
	return Count
end
local function Part(Group, X)
	local Made = Instance.new("Part")
	Made.Anchored = true
	Made.CanCollide = true
	Made.CFrame = CFrame.new(X, 1000, 0)
	Made.Parent = workspace
	if Group then
		Made.CollisionGroup = Group
	end
	return Made
end

workspace:RegisterCollisionGroup("DocsA")
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#RegisterCollisionGroup: "Registers a new collision group in this world with the given name"
print("DocsA registered: " .. Registered("DocsA"))
print("DocsA listed: " .. Listed("DocsA"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService: "Existing PhysicsService calls will forward to Workspace"
print("DocsA registered (PhysicsService): " .. tostring(PhysicsService:IsCollisionGroupRegistered("DocsA")))
PhysicsService:RegisterCollisionGroup("DocsP")
print("DocsP from PhysicsService registered on the Workspace: " .. Registered("DocsP"))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#RegisterCollisionGroup: "The name cannot be \"Default\""
pcall(workspace.RegisterCollisionGroup, workspace, "Default")
print("Default listed after registering Default: " .. Listed("Default"))

-- docs: https://create.roblox.com/docs/workspace/collisions#configure-group-collisions: "Under default configuration, objects in all groups collide with each other"
print("DocsA with DocsA: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsA", "DocsA")))
print("DocsA with DocsP: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsA", "DocsP")))
print("DocsA with Default: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsA", "Default")))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#CollisionGroupSetCollidable: "Sets the collision status between two groups in this world"
print("SetCollidable DocsA DocsP false: " .. Status(workspace.CollisionGroupSetCollidable, workspace, "DocsA", "DocsP", false))
print("DocsA with DocsP: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsA", "DocsP")))
print("DocsP with DocsA: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsP", "DocsA")))
print("DocsA with Default: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsA", "Default")))
-- docs: https://create.roblox.com/docs/workspace/collisions#configure-group-collisions: "If objects in the same group should or shouldn't collide with each other within that model, use that group name for both the first and second parameters"
workspace:CollisionGroupSetCollidable("DocsP", "DocsP", false)
print("DocsP with DocsP after setting it false: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsP", "DocsP")))

local InA = Part("DocsA", 0)
local InP = Part("DocsP", 10)
local InP2 = Part("DocsP", 20)
local InDefault = Part(nil, 30)
-- docs: https://create.roblox.com/docs/workspace/collisions#assign-objects-to-groups: "assign the group's string name ... to the part's CollisionGroup property"
print("part groups: " .. InA.CollisionGroup .. " " .. InP.CollisionGroup .. " " .. InDefault.CollisionGroup)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanCollideWith: "This function takes into account the collision groups of the two parts"
print("CanCollideWith DocsA part, DocsP part: " .. tostring(InA:CanCollideWith(InP)))
print("CanCollideWith DocsP part, DocsA part: " .. tostring(InP:CanCollideWith(InA)))
print("CanCollideWith DocsP part, DocsP part: " .. tostring(InP:CanCollideWith(InP2)))
print("CanCollideWith DocsA part, Default part: " .. tostring(InA:CanCollideWith(InDefault)))

workspace:RenameCollisionGroup("DocsA", "DocsB")
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#RenameCollisionGroup: "Renames the specified registered collision group in this world, but does not rename the CollisionGroup property of parts that utilize the group"
print("after renaming DocsA to DocsB, DocsA registered: " .. Registered("DocsA"))
print("after renaming DocsA to DocsB, DocsB registered: " .. Registered("DocsB"))
print("after renaming, the DocsA part's group: " .. InA.CollisionGroup)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#RenameCollisionGroup: "If the specified group does not exist, this method will not do anything"
print("rename a missing group: " .. Status(workspace.RenameCollisionGroup, workspace, "DocsMissing", "DocsX"))
print("DocsX registered: " .. Registered("DocsX"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#RenameCollisionGroup: "This method will throw a runtime error in the following circumstances: Invalid or empty name provided for either argument"
print("rename DocsB to an empty name: " .. Status(workspace.RenameCollisionGroup, workspace, "DocsB", ""))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#UnregisterCollisionGroup: "If an invalid name is provided, the method will not do anything"
print("unregister a missing group: " .. Status(workspace.UnregisterCollisionGroup, workspace, "DocsMissing"))
print("unregister DocsP: " .. Status(workspace.UnregisterCollisionGroup, workspace, "DocsP"))
print("DocsP registered: " .. Registered("DocsP"))
print("DocsP listed: " .. Listed("DocsP"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#UnregisterCollisionGroup: "If there are any parts in the collision group when it is removed, those parts will still maintain the same collision group name"
print("the DocsP part's group after unregistering: " .. InP.CollisionGroup)
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CollisionGroupId: "If a part is unregistered, the value becomes -1"
print("the DocsP part's group id after unregistering: " .. P.num(InP.CollisionGroupId))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#CollisionGroupsAreCollidable: "This method will also return true if either of the groups are unregistered in this world"
print("DocsB with unregistered DocsP: " .. tostring(workspace:CollisionGroupsAreCollidable("DocsB", "DocsP")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService#UnregisterCollisionGroup: "Unregisters the collision group for the given name"
print("unregister DocsB through PhysicsService: " .. Status(PhysicsService.UnregisterCollisionGroup, PhysicsService, "DocsB"))
print("DocsB registered: " .. Registered("DocsB"))

-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "workspace:CollisionGroupsAreCollidable(\"Projectile\", \"Wall\")  --> false ... worldModel:CollisionGroupsAreCollidable(\"Projectile\", \"Wall\") --> true"
local World = Instance.new("WorldModel")
World.Name = "WorldModel"
World.Parent = workspace
workspace:RegisterCollisionGroup("Projectile")
workspace:RegisterCollisionGroup("Wall")
workspace:CollisionGroupSetCollidable("Projectile", "Wall", false)
World:RegisterCollisionGroup("Projectile")
World:RegisterCollisionGroup("Wall")
World:CollisionGroupSetCollidable("Projectile", "Wall", true)
print("Workspace Projectile with Wall: " .. tostring(workspace:CollisionGroupsAreCollidable("Projectile", "Wall")))
print("WorldModel Projectile with Wall: " .. tostring(World:CollisionGroupsAreCollidable("Projectile", "Wall")))
World:RegisterCollisionGroup("DocsWorldOnly")
print("WorldModel-only group registered on the Workspace: " .. Registered("DocsWorldOnly"))
World.UseWorkspaceCollisionGroups = true
-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "calling collision group methods on that model will continue to read/write only to that model's group states, not back to Workspace"
print("WorldModel Projectile with Wall, using the Workspace's groups: " .. tostring(World:CollisionGroupsAreCollidable("Projectile", "Wall")))
World:CollisionGroupSetCollidable("Projectile", "Wall", true)
print("Workspace Projectile with Wall after the WorldModel sets it: " .. tostring(workspace:CollisionGroupsAreCollidable("Projectile", "Wall")))

for _, Made in { InA, InP, InP2, InDefault, World } do
	Made:Destroy()
end
for _, Name in { "DocsA", "DocsB", "DocsP", "DocsX", "Projectile", "Wall" } do
	pcall(workspace.UnregisterCollisionGroup, workspace, Name)
end
P.meet("done")
--- client
P.meet("done")
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#RenameCollisionGroup: "This method will throw a runtime error in the following circumstances: ... The method is called from a client"
print("rename Default on the client: " .. Status(workspace.RenameCollisionGroup, workspace, "Default", "DocsRenamed"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/PhysicsService#RenameCollisionGroup: "This method will throw a runtime error in the following circumstances: ... The method is called from a client"
print("rename Default on the client (PhysicsService): " .. Status(PhysicsService.RenameCollisionGroup, PhysicsService, "Default", "DocsRenamed"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#UnregisterCollisionGroup: "If the reserved name \"Default\" is provided or if the method is called from a client, it will throw an error"
print("unregister Default on the client: " .. Status(workspace.UnregisterCollisionGroup, workspace, "Default"))
-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "one Default collision group which cannot be renamed or deleted"
print("Default registered on the client: " .. tostring(workspace:IsCollisionGroupRegistered("Default")))
print("DocsRenamed registered on the client: " .. tostring(workspace:IsCollisionGroupRegistered("DocsRenamed")))
