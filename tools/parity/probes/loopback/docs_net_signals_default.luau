-- parity: loopback signals=default
-- Workspace.SignalBehavior Default as its page states it: whether the handlers of a fired event, of a changed property and of a
-- change in ancestry have run when the call that set them off returns, and when an event fired in a handler runs its own.
-- members: Enum.SignalBehavior.Default
--- server
local Ran = {}
local Event = Instance.new("BindableEvent")
Event.Event:Connect(function()
	Ran.event = true
end)
local Folder = Instance.new("Folder")
Folder:GetPropertyChangedSignal("Name"):Connect(function()
	Ran.property = true
end)
Folder.ChildAdded:Connect(function()
	Ran.ancestry = true
end)
-- docs: https://create.roblox.com/docs/scripting/events/deferred: "The `Enum.SignalBehavior.Default` value of `Class.Workspace.SignalBehavior` is currently equivalent to `Enum.SignalBehavior.Immediate`"
Event:Fire()
print("a BindableEvent's handler when Fire returns: " .. tostring(Ran.event == true))
Folder.Name = "DocsRenamed"
print("a property's handler when the write returns: " .. tostring(Ran.property == true))
Instance.new("Folder").Parent = Folder
print("ChildAdded's handler when the parent is set: " .. tostring(Ran.ancestry == true))
-- docs: https://create.roblox.com/docs/scripting/events/deferred: "After being deferred, an event handler is resumed at the next resumption point."
task.wait()
print("after a task.wait(): " .. tostring(Ran.event == true) .. " " .. tostring(Ran.property == true) .. " " .. tostring(Ran.ancestry == true))
-- docs: https://create.roblox.com/docs/scripting/events/deferred: "With the `Immediate` behavior, if an event triggers another event, the second event handler fires immediately."
local Order = {}
local Second = Instance.new("BindableEvent")
Second.Event:Connect(function()
	table.insert(Order, "second")
end)
local First = Instance.new("BindableEvent")
First.Event:Connect(function()
	table.insert(Order, "first starts")
	Second:Fire()
	table.insert(Order, "first ends")
end)
First:Fire()
task.wait()
print("an event fired in a handler: " .. table.concat(Order, ", "))
P.meet("done")
--- client
P.meet("done")
