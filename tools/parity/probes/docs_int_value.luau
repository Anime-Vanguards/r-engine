-- IntValue as Roblox's reference states it (expected/docs_int_value.txt names the pages): a ValueBase that
-- holds a signed 64-bit integer, rounding to the nearest integer with halfway cases away from 0;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: IntValue.Value, IntValue.Changed
local Value = Instance.new("IntValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
for _, Case in { 5, -12, 0, 2 ^ 53, -2 ^ 53 } do
	Value.Value = Case
	print("value " .. P.num(Case) .. " " .. P.num(Value.Value))
end
-- "rounding of values to the nearest integer, with halfway cases rounded away from 0"
for _, Case in { 2.5, -2.5, 0.5, -0.5, 2.4, 2.6, -2.4, -2.6, 7.5 } do
	Value.Value = Case
	print("round " .. P.num(Case) .. " " .. P.num(Value.Value))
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
-- the new value as stored: 7.5 rounds to 8
Value.Value = 7.5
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
