-- ObjectValue as Roblox's reference states it (expected/docs_object_value.txt names the pages): a ValueBase that
-- holds a reference to another instance;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: ObjectValue.Changed
-- not counted (only type, existence, no-error or a read-back): ObjectValue.Value
local Value = Instance.new("ObjectValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
local Target = Instance.new("Folder")
Value.Value = Target
print("value-ref " .. tostring(Value.Value == Target))
Value.Value = nil
print("value-nil " .. tostring(Value.Value))
Value.Value = Value
print("value-self " .. tostring(Value.Value == Value))

local Other = Instance.new("Folder")
Other.Name = "Other"
Value.Value = nil
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = Other
P.sync()
print("changed-count " .. Count)
print("changed-args " .. ArgCount)
print("changed-type " .. typeof(Arg))
print("changed-value " .. tostring(Arg == Other) .. " " .. Arg.Name)
-- Object.Changed: "For ValueBase objects such as IntValue and StringValue, this event only fires when the object's Value property changes"
Count = 0
Value.Name = "Renamed"
P.sync()
print("changed-on-rename " .. Count)
