-- CFrameValue as Roblox's reference states it (expected/docs_cframe_value.txt names the pages): a ValueBase that
-- holds a single CFrame;
-- Value read back as stored, and Changed firing with the new value (one argument of the documented type, not a property
-- name) and only when Value changes
-- members: CFrameValue.Value, CFrameValue.Changed
local Value = Instance.new("CFrameValue")
print("classname " .. Value.ClassName)
print("isa-valuebase " .. tostring(Value:IsA("ValueBase")))
local Turned = CFrame.new(1, 2, 3, 0, 0, 1, 0, 1, 0, -1, 0, 0)
Value.Value = Turned
print("value-type " .. typeof(Value.Value))
print("value-components " .. P.nums(Value.Value:GetComponents()))
print("value-equal " .. tostring(Value.Value == Turned))
Value.Value = CFrame.new(-4, 5.5, 6)
print("value-position " .. P.nums(Value.Value.X, Value.Value.Y, Value.Value.Z))

Value.Value = CFrame.new()
P.sync()
local Count, ArgCount, Arg = 0, -1, nil
Value.Changed:Connect(function(...)
	Count += 1
	ArgCount = select("#", ...)
	Arg = ...
end)
-- "The Changed event fires with the new value being stored in the object, instead of a string representing the property"
Value.Value = CFrame.new(7, 8, 9)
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
