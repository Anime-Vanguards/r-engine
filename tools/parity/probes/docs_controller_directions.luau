-- ControllerManager.FacingDirection and UpDirection are unit vectors; UpDirection keeps its value for a zero, NaN or
-- infinite one.
local Manager = Instance.new("ControllerManager")
local function Show(Vector)
	return string.format("%.2f %.2f %.2f", Vector.X + 0, Vector.Y + 0, Vector.Z + 0)
end
Manager.FacingDirection = Vector3.new(0, 0, 25)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#FacingDirection: "Any Vector3 assigned will be automatically unitized."
print("FacingDirection", Show(Manager.FacingDirection))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#UpDirection: "The unit vector describing the up direction for the character, which defaults to (0, 1, 0) (world up)."
print("UpDirection", Show(Manager.UpDirection))
Manager.UpDirection = Vector3.new(30, 40, 0)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#UpDirection: "Any Vector3 assigned is automatically unitized; a zero, NaN, or infinite value is ignored."
print("unitized", Show(Manager.UpDirection))
for Name, Value in { Vector3.zero, Vector3.new(0 / 0, 1, 0), Vector3.new(math.huge, 0, 0) } do
	Manager.UpDirection = Value
	print("ignored", Show(Manager.UpDirection))
end
