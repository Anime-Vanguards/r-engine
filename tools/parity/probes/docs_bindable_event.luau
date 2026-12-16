-- BindableEvent as Roblox's reference states it (expected/docs_bindable_event.txt names the page): Fire returns nothing and
-- does not yield (with no connection, and with a connected function that yields); Event receives Fire's arguments (numbers,
-- strings, booleans, Instances, Enums); every connected function runs, and one that errors does not stop the others
-- members: BindableEvent:Fire, BindableEvent.Event
local Event = Instance.new("BindableEvent")
print("classname " .. Event.ClassName)

-- "This method does not yield, even if no script has connected to the event"
local Unconnected = coroutine.create(function()
	Event:Fire(1)
end)
coroutine.resume(Unconnected)
print("fire-unconnected " .. coroutine.status(Unconnected))
P.sync()

local Received = {}
Event.Event:Connect(function(...)
	table.insert(Received, table.pack(...))
end)
-- "and even if a connected function yields"
local Yielded = 0
Event.Event:Connect(function()
	task.wait(0.04)
	Yielded += 1
end)
local Target = Instance.new("Folder")
local ReturnCount = -1
local Firing = coroutine.create(function()
	ReturnCount = select("#", Event:Fire(42, "text", true, Target, Enum.NormalId.Top))
end)
coroutine.resume(Firing)
print("fire-connected " .. coroutine.status(Firing))
-- Fire returns ()
print("fire-returns " .. ReturnCount)
P.sync()
-- Event fires "using the same arguments as parameters"
print("event-count " .. #Received)
local Args = Received[1]
print("event-arg-count " .. (if Args then Args.n else -1))
if Args then
	print("event-number " .. P.num(Args[1]))
	print("event-string " .. tostring(Args[2]))
	print("event-boolean " .. tostring(Args[3]))
	print("event-instance " .. tostring(Args[4] == Target))
	print("event-enum " .. tostring(Args[5] == Enum.NormalId.Top))
end
task.wait(0.1)
print("event-yielding-handler-finished " .. Yielded)

-- "BindableEvents create threads of each connected function, so even if one firing errors, others continue"
local Second = Instance.new("BindableEvent")
local After = 0
Second.Event:Connect(function()
	error("handler failure")
end)
Second.Event:Connect(function()
	After += 1
end)
Second:Fire()
P.sync()
print("event-error-others-continue " .. After)
-- each Fire fires Event
Second:Fire()
Second:Fire()
P.sync()
print("event-each-fire " .. After)
