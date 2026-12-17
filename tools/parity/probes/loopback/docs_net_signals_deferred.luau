-- parity: loopback signals=deferred
-- Workspace.SignalBehavior Deferred as its page states it: whether the handlers of a fired event, of a changed property and of a
-- change in ancestry have run when the call that set them off returns, and when an event fired in a handler runs its own.
-- members: Enum.SignalBehavior.Deferred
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
-- docs: https://create.roblox.com/docs/reference/engine/enums/SignalBehavior: "All events are deferred and their handlers resumed at specific resumptions points each frame."
Event:Fire()
print("a BindableEvent's handler when Fire returns: " .. tostring(Ran.event == true))
Folder.Name = "DocsRenamed"
print("a property's handler when the write returns: " .. tostring(Ran.property == true))
Instance.new("Folder").Parent = Folder
print("ChildAdded's handler when the parent is set: " .. tostring(Ran.ancestry == true))
-- docs: https://create.roblox.com/docs/scripting/events/deferred: "After being deferred, an event handler is resumed at the next resumption point."
task.wait()
print("after a task.wait(): " .. tostring(Ran.event == true) .. " " .. tostring(Ran.property == true) .. " " .. tostring(Ran.ancestry == true))
-- docs: https://create.roblox.com/docs/scripting/events/deferred: "With the `Deferred` behavior, the second event is added to the back of a queue and run later."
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
-- docs: https://create.roblox.com/docs/scripting/events/deferred: "Calling `Class.Instance.Disconnect()|Disconnect()` drops all pending event handler invocations"
local Count = 0
local Many = Instance.new("BindableEvent")
local Connection
Connection = Many.Event:Connect(function()
	Count += 1
	Connection:Disconnect()
end)
Many:Fire()
Many:Fire()
Many:Fire()
task.wait()
print("three fires to a handler that disconnects: ran " .. Count)
P.meet("done")
--- client
P.meet("done")
