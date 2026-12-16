-- InstanceHandle as Roblox's reference states it: the page's examples (Get on a handle and on an empty one, an
-- instance attribute read back as a handle that Wait resolves, a missing attribute versus an empty handle, equality
-- by target), new throwing on anything but an Instance or nil, Wait returning at once for an available target and
-- for an empty handle, and Wait throwing on a timeout that is zero,
-- negative or not a number
-- members: InstanceHandle.new, InstanceHandle:Get, InstanceHandle:Wait
local Workspace = game:GetService("Workspace")

-- the constructor's example
local Target = Instance.new("Part")
Target.Name = "TargetPart"
local Handle = InstanceHandle.new(Target)
local Empty = InstanceHandle.new(nil)
print("new-type " .. typeof(Handle) .. " " .. typeof(Empty))
print("get " .. (if Handle:Get() then Handle:Get().Name else "nil")) -- "--> TargetPart"
print("get-same " .. tostring(Handle:Get() == Target))
print("get-empty " .. tostring(Empty:Get())) -- "--> nil"
-- "Throws if instance is neither an Instance nor nil"
print("new-string-throws " .. tostring(not pcall(InstanceHandle.new, "TargetPart")))
print("new-number-throws " .. tostring(not pcall(InstanceHandle.new, 5)))
print("new-table-throws " .. tostring(not pcall(InstanceHandle.new, {})))

-- equality: the page's example, and "All empty handles are equal to each other"
local Instance1 = Instance.new("Part")
local Instance2 = Instance.new("Part")
local A = InstanceHandle.new(Instance1)
local B = InstanceHandle.new(Instance1)
local C = InstanceHandle.new(Instance2)
print("equal-same-target " .. tostring(A == B)) -- "--> true"
print("equal-other-target " .. tostring(A == C)) -- "--> false"
print("equal-empty " .. tostring(InstanceHandle.new(nil) == InstanceHandle.new(nil)))
print("equal-empty-vs-target " .. tostring(InstanceHandle.new(nil) == A))
-- "even after the target is gone"
local Gone = Instance.new("Part")
local G1, G2 = InstanceHandle.new(Gone), InstanceHandle.new(Gone)
Gone:Destroy()
print("equal-after-destroy " .. tostring(G1 == G2))

-- Wait: "returns immediately when the target is already available and when the handle is empty" (each line on its
-- own, printing "error" if its calls raise one)
local function Line(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error"))
end
Line("wait-available", function()
	local Waited = Handle:Wait(10)
	return if Waited then Waited.Name else "nil"
end)
Line("wait-empty", function()
	return Empty:Wait(10)
end)
Line("wait-no-timeout-available", function()
	return if Handle:Wait() == Target then "TargetPart" else "nil"
end)
-- "Throws if timeout is zero, negative, or not a number"
print("wait-zero-throws " .. tostring(not pcall(function()
	return Handle:Wait(0)
end)))
print("wait-negative-throws " .. tostring(not pcall(function()
	return Handle:Wait(-1)
end)))
print("wait-string-throws " .. tostring(not pcall(function()
	return Handle:Wait("ten")
end)))

-- attributes: the page's examples
local Holder = Instance.new("Part")
print("attribute-missing " .. tostring(Holder:GetAttribute("Target"))) -- "--> nil"
Line("attribute-empty-handle", function()
	Holder:SetAttribute("Target", InstanceHandle.new(nil))
	local EmptyAttribute = Holder:GetAttribute("Target")
	return typeof(EmptyAttribute) .. " " .. tostring(EmptyAttribute:Get()) -- "--> nil"
end)
local Part = Instance.new("Part")
local TargetInWorld = Instance.new("Part")
TargetInWorld.Name = "TargetPart"
Part.Parent = Workspace
TargetInWorld.Parent = Workspace
pcall(function()
	Part:SetAttribute("Target", TargetInWorld)
end)
Line("attribute-handle-type", function()
	return typeof(Part:GetAttribute("Target"))
end)
Line("attribute-wait", function()
	local Resolved = Part:GetAttribute("Target"):Wait(10)
	return if Resolved then "Target is " .. Resolved.Name else "nil" -- "--> Target is TargetPart"
end)
-- "InstanceHandle attributes also appear in Instance:GetAttributes()"
Line("attribute-in-get-attributes", function()
	return typeof(Part:GetAttributes().Target)
end)
Part:Destroy()
TargetInWorld:Destroy()
