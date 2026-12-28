-- parity: physics=on
-- Touched and TouchEnded fire only from physical movement: setting an anchored part's CFrame or Position so that it
-- intersects another anchored part, then moving it back out, fires neither event.
local Count = { Touched = 0, TouchEnded = 0 }
local A = Instance.new("Part")
A.Anchored = true
A.CanTouch = true
A.Size = Vector3.new(4, 4, 4)
A.CFrame = CFrame.new(0, 900, 0)
A.Parent = workspace
local B = Instance.new("Part")
B.Anchored = true
B.CanTouch = true
B.Size = Vector3.new(4, 4, 4)
B.CFrame = CFrame.new(30, 900, 0)
B.Parent = workspace
for _, Part in { A, B } do
	Part.Touched:Connect(function()
		Count.Touched += 1
	end)
	Part.TouchEnded:Connect(function()
		Count.TouchEnded += 1
	end)
end
local function Frames(N)
	for _ = 1, N do
		task.wait()
	end
end
Frames(2)
B.CFrame = CFrame.new(1, 900, 0)
Frames(10)
-- docs: https://create.roblox.com/docs/workspace/collisions#touched: "will not fire when the part's Position or CFrame is explicitly set such that it intersects another part or voxel"
print("Touched after setting CFrame into A: " .. Count.Touched)
B.CFrame = CFrame.new(30, 900, 0)
Frames(10)
-- docs: https://create.roblox.com/docs/workspace/collisions#touchended: "will not fire when the part's Position or CFrame is explicitly set such that it stops intersecting another part or voxel"
print("TouchEnded after setting CFrame out of A: " .. Count.TouchEnded)
B.Position = Vector3.new(0, 901, 0)
Frames(10)
-- docs: https://create.roblox.com/docs/workspace/collisions#collision-events: "only fire as a result of physical movement, not from a Position or CFrame changes that cause a part to intersect or stop intersecting another part"
print("Touched after setting Position into A: " .. Count.Touched)
B.Position = Vector3.new(30, 900, 0)
Frames(10)
print("TouchEnded after setting Position out of A: " .. Count.TouchEnded)
A:Destroy()
B:Destroy()
