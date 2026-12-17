-- RaycastParams.SizeGradient scales the cast shape along the cast: an overhang a sphere of constant size passes under
-- is hit once it has grown.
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
Block(Vector3.new(0, 702, 0), Vector3.new(4, 1, 4), true)
local Params = RaycastParams.new()
local From, Along = Vector3.new(-30, 700, 0), Vector3.new(40, 0, 0)
print("SizeGradient 0:", workspace:Spherecast(From, 1, Along, Params) ~= nil)
Params.SizeGradient = 2
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#SizeGradient: "The shape starts at its original size and is scaled by 1 + SizeGradient by the end of the cast, interpolating in between."
print("SizeGradient 2:", workspace:Spherecast(From, 1, Along, Params) ~= nil)
-- (the overhang's underside is 1.5 up: a sphere of 1.2 reaches neither it at once nor at constant size)
Params.SizeGradient = -1
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#SizeGradient: "-1 shrinks it away entirely"
print("a sphere of 2 at constant size:", workspace:Spherecast(From, 2, Along) ~= nil, "shrinking away:", workspace:Spherecast(From, 2, Along, Params) ~= nil)
