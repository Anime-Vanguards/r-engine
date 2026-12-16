-- BasePart:CanCollideWith for parts left in the "Default" group: the docs say every part starts there and that Default
-- collides with Default, and CanCollideWith follows the parts' collision groups.
local A = Instance.new("Part")
A.Anchored = true
A.CanCollide = true
A.CFrame = CFrame.new(0, 700, 0)
A.Parent = workspace
local B = Instance.new("Part")
B.Anchored = true
B.CanCollide = true
B.CFrame = CFrame.new(20, 700, 0)
B.Parent = workspace

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanCollideWith: "This function takes into account the collision groups of the two parts"
-- docs: https://create.roblox.com/docs/workspace/collisions#register-groups: "All BaseParts automatically belong to this default group ... meaning that they will collide with all other objects in the Default group"
print("A with B: " .. P.try(A.CanCollideWith, A, B))
print("B with A: " .. P.try(B.CanCollideWith, B, A))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CollisionGroup: "Parts start off in the default group whose name is \"Default\""
print("groups: " .. A.CollisionGroup .. " " .. B.CollisionGroup)
A:Destroy()
B:Destroy()
