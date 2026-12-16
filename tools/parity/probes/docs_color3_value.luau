-- Color3Value as Roblox's reference states it (expected/docs_color3_value.txt names the pages): a ValueBase that
-- holds a single Color3;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: Color3Value.Value, Color3Value.Changed
local Value = Instance.new("Color3Value")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
Value.Value = Color3.new(0.5, 0.25, 1)
print("value-type " .. typeof(Value.Value))
print("value " .. P.nums(Value.Value.R, Value.Value.G, Value.Value.B))
Value.Value = Color3.new(0, 0, 0)
print("value-black " .. P.nums(Value.Value.R, Value.Value.G, Value.Value.B))

Value.Value = Color3.new(0, 0, 0)
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = Color3.new(1, 0.5, 0)
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. P.nums(Arg.R, Arg.G, Arg.B))
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
