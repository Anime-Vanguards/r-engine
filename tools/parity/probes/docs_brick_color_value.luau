-- BrickColorValue as Roblox's reference states it (expected/docs_brick_color_value.txt names the pages): a ValueBase that
-- holds a single BrickColor;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: BrickColorValue.Value, BrickColorValue.Changed
local Value = Instance.new("BrickColorValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
Value.Value = BrickColor.new("Bright blue")
print("value-type " .. typeof(Value.Value))
print("value " .. Value.Value.Name .. " " .. tostring(Value.Value == BrickColor.new("Bright blue")))
Value.Value = BrickColor.new("Really red")
print("value-red " .. Value.Value.Name)

Value.Value = BrickColor.new("Really red")
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = BrickColor.new("Bright blue")
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. Arg.Name)
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
