-- StringValue as Roblox's reference states it (expected/docs_string_value.txt names the pages): a ValueBase that
-- holds a string of at most 200,000 characters (longer: a "String too long" error);
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: StringValue.Value, StringValue.Changed
local Value = Instance.new("StringValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
Value.Value = "hello"
print("value " .. Value.Value)
Value.Value = ""
print("value-empty " .. #Value.Value)
-- "The length of the string can't be more than 200,000 characters; anything longer causes a String too long error"
local Longest = string.rep("a", 200000)
local Ok = pcall(function()
	Value.Value = Longest
end)
print("value-200000 " .. tostring(Ok) .. " " .. tostring(Value.Value == Longest))
local Ok2, Message = pcall(function()
	Value.Value = string.rep("b", 200001)
end)
print("value-200001-ok " .. tostring(Ok2))
print("value-200001-error " .. tostring(string.find(tostring(Message), "String too long", 1, true) ~= nil))

Value.Value = "before"
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = "after"
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. Arg)
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
