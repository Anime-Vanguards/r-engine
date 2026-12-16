-- NumberValue as Roblox's reference states it (expected/docs_number_value.txt names the pages): a ValueBase that
-- holds a double, up to +-1.7976931348623157e+308 and exact integers within +-2^53;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: NumberValue.Value, NumberValue.Changed
local Value = Instance.new("NumberValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
for _, Case in { 0.1, -2.5, math.pi, 1.7976931348623157e308, -1.7976931348623157e308, 2 ^ 53, -2 ^ 53 } do
	Value.Value = Case
	print("value " .. P.num(Case) .. " " .. tostring(Value.Value == Case))
end

Value.Value = 1
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = 0.1
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. P.num(Arg))
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
