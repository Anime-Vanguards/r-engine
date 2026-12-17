-- Vector3Value as Roblox's reference states it (expected/docs_vector3_value.txt names the pages): a ValueBase that
-- holds a single Vector3;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: Vector3Value.Changed
local Value = Instance.new("Vector3Value")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
Value.Value = Vector3.new(1, -2.5, 3)
print("value-type " .. typeof(Value.Value))
print("value " .. P.nums(Value.Value.X, Value.Value.Y, Value.Value.Z))
Value.Value = Vector3.zero
print("value-zero " .. P.nums(Value.Value.X, Value.Value.Y, Value.Value.Z))

Value.Value = Vector3.zero
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = Vector3.new(4, 5, -6)
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. P.nums(Arg.X, Arg.Y, Arg.Z))
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
-- not counted (only type, existence, no-error or a read-back): Vector3Value.Value
