-- Bone as Roblox's reference states it (expected/docs_bone.txt names the page): Transform holds a manually written
-- offset relative to the bone's CFrame, TransformedWorldCFrame combines the bone's CFrame offset and Transform in world
-- space (pure translations here, so the order of the two can't matter) and refuses a write, and the inherited world
-- properties keep the un-transformed position
-- members: Bone.Transform, Bone.TransformedWorldCFrame
local function Show(Value)
	return P.nums(Value.X, Value.Y, Value.Z)
end

local Part = Instance.new("Part")
Part.Anchored = true
Part.CFrame = CFrame.new(10, 0, 0)
Part.Parent = workspace
local Bone = Instance.new("Bone")
Bone.CFrame = CFrame.new(0, 1, 0)
Bone.Parent = Part
-- "it can be manipulated manually in a manner similar to Motor6D.Transform"
Bone.Transform = CFrame.new(1, 0, 0)
P.sync()
print("transform " .. Show(Bone.Transform.Position))
print("transform-type " .. typeof(Bone.Transform))
-- "the combined CFrame offset of the bone and the current animation offset (Transform) in world space"
print("transformed-world " .. Show(Bone.TransformedWorldCFrame.Position))
print("transformed-world-type " .. typeof(Bone.TransformedWorldCFrame))
-- "The inherited WorldCFrame and other world properties return the initial un-transformed position."
print("world-position " .. Show(Bone.WorldPosition))

Bone.Transform = CFrame.new(0, 0, -2)
P.sync()
print("transformed-world-2 " .. Show(Bone.TransformedWorldCFrame.Position))

-- TransformedWorldCFrame is read-only
print("transformed-world-write " .. (if pcall(function()
	(Bone :: any).TransformedWorldCFrame = CFrame.new()
end) then "ok" else "error"))
Part:Destroy()
