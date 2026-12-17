-- RayValue as Roblox's reference states it (expected/docs_ray_value.txt names the pages): a ValueBase that
-- holds a single Ray (the page's example: from (0, 50, 0) facing +X);
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: RayValue.Changed
-- not counted (only type, existence, no-error or a read-back): RayValue.Value
local Value = Instance.new("RayValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
-- the page's example: "a ray at (0, 50, 0) and it faces in the positive-X direction"
Value.Value = Ray.new(Vector3.new(0, 50, 0), Vector3.new(10, 0, 0))
local Stored = Value.Value
print("value-type " .. typeof(Stored))
print("value-origin " .. P.nums(Stored.Origin.X, Stored.Origin.Y, Stored.Origin.Z))
print("value-direction " .. P.nums(Stored.Direction.X, Stored.Direction.Y, Stored.Direction.Z))

Value.Value = Ray.new(Vector3.zero, Vector3.new(1, 0, 0))
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = Ray.new(Vector3.new(1, 2, 3), Vector3.new(0, -4, 0))
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. P.nums(Arg.Origin.X, Arg.Origin.Y, Arg.Origin.Z, Arg.Direction.X, Arg.Direction.Y, Arg.Direction.Z))
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
