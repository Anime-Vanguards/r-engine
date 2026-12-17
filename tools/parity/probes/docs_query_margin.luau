-- RaycastParams.Margin: a Raycast with one is a sphere cast of that radius, and it widens a Blockcast and a Spherecast
-- on every side.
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
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
local Wall = Block(Vector3.new(0, 700, 0), Vector3.new(4, 4, 4), true)
local Params = RaycastParams.new()
local function Hit(Result)
	return if Result then Near(Result.Distance, math.round(Result.Distance)) else "nothing"
end
local From, Along = Vector3.new(-20, 703, 0), Vector3.new(40, 0, 0)
print("Margin 0: ray", Hit(workspace:Raycast(From, Along, Params)), "block", Hit(workspace:Blockcast(CFrame.new(From), Vector3.one, Along, Params)), "sphere", Hit(workspace:Spherecast(From, 0.5, Along, Params)))
Params.Margin = 2
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#Margin: "Setting a non-zero Margin on a WorldRoot:Raycast() makes the operation behave as a sphere cast of that radius."
local Ray, Sphere = workspace:Raycast(From, Along, Params), workspace:Spherecast(From, 2, Along)
print("ray hits:", Ray ~= nil and Ray.Instance == Wall, "as a sphere of 2 does:", Ray ~= nil and Sphere ~= nil and math.abs(Ray.Distance - Sphere.Distance) < 0.01)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#Margin: "Expands the cast shape uniformly in every direction."
print("block hits:", workspace:Blockcast(CFrame.new(From), Vector3.one, Along, Params) ~= nil, "sphere hits:", workspace:Spherecast(From, 0.5, Along, Params) ~= nil)
-- (head on, the widened shapes meet the face at x -2 that much sooner: 18 studs less half their size and the margin)
local Level = Vector3.new(-20, 700, 0)
print("head on: ray", Hit(workspace:Raycast(Level, Along, Params)), "block of 2", Hit(workspace:Blockcast(CFrame.new(Level), Vector3.new(2, 2, 2), Along, Params)), "sphere of 1", Hit(workspace:Spherecast(Level, 1, Along, Params)))
