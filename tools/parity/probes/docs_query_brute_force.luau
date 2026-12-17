-- RaycastParams.BruteForceAllSlow and OverlapParams.BruteForceAllSlow: the query sees a part with CanCollide, CanTouch
-- and CanQuery off.
local function Block(Position, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size or Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Made.CFrame = if typeof(Position) == "CFrame" then Position else CFrame.new(Position)
	Made.Anchored = Anchored or false
	Made.CanCollide = false
	Made.Parent = workspace
	return Made
end
local Hidden = Block(Vector3.new(0, 700, 0), Vector3.new(4, 4, 4), true)
Hidden.CanCollide, Hidden.CanTouch, Hidden.CanQuery = false, false, false
local Ray, Overlap = RaycastParams.new(), OverlapParams.new()
local function Seen()
	local Hit = workspace:Raycast(Vector3.new(-20, 700, 0), Vector3.new(40, 0, 0), Ray)
	return Hit ~= nil and Hit.Instance == Hidden, table.find(workspace:GetPartBoundsInBox(CFrame.new(0, 700, 0), Vector3.one, Overlap), Hidden) ~= nil
end
print("off", Seen())
Ray.BruteForceAllSlow, Overlap.BruteForceAllSlow = true, true
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#BruteForceAllSlow: "When enabled, the query will ignore all part collision properties and perform a brute-force check on every part."
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#BruteForceAllSlow: "When enabled, the query will ignore all part collision properties and perform a brute-force check on every part."
print("on", Seen())
