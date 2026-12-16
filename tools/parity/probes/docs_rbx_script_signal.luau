-- RBXScriptSignal and RBXScriptConnection as Roblox's reference states them: Connect calling its listener each time
-- the event fires with the event's arguments and returning a connection, Once delivering only the first event and
-- disconnecting before its function runs, Wait yielding until the signal fires and returning its arguments, and a
-- connection's Connected turning false on Disconnect, after which its listener is not called
-- members: RBXScriptSignal:Connect, RBXScriptSignal:Once, RBXScriptSignal:Wait
-- members: RBXScriptConnection.Connected, RBXScriptConnection:Disconnect
local Event = Instance.new("BindableEvent")

-- Connect: "Establishes a function to be called when the event fires. Returns an RBXScriptConnection"
local Calls = {}
local Connection = Event.Event:Connect(function(...)
	table.insert(Calls, table.concat({ ... }, ","))
end)
print("connect-type " .. typeof(Connection))
print("connected " .. tostring(Connection.Connected))
Event:Fire("a", 1)
Event:Fire("b", 2)
task.wait()
task.wait()
-- the page states no order for two firings: sorted
table.sort(Calls)
print("connect-calls " .. P.num(#Calls) .. " " .. table.concat(Calls, " "))

-- Disconnect: Connected "becomes false if Disconnect() is called"
Connection:Disconnect()
print("disconnected " .. tostring(Connection.Connected))
Event:Fire("c", 3)
task.wait()
task.wait()
print("after-disconnect-calls " .. P.num(#Calls))

-- Once: "only the first event will be delivered", disconnected "prior the function being called"
local OnceCalls = {}
local OnceConnectedInside
local OnceConnection
OnceConnection = Event.Event:Once(function(Value)
	OnceConnectedInside = OnceConnection.Connected
	table.insert(OnceCalls, Value)
end)
print("once-type " .. typeof(OnceConnection))
print("once-connected " .. tostring(OnceConnection.Connected))
Event:Fire("first")
Event:Fire("second")
task.wait()
task.wait()
print("once-calls " .. P.num(#OnceCalls) .. " " .. table.concat(OnceCalls, " "))
print("once-connected-inside " .. tostring(OnceConnectedInside))
print("once-connected-after " .. tostring(OnceConnection.Connected))

-- Once disconnected before the event fires: "can be used to disconnect the listener before it fires"
local EarlyCalls = 0
local Early = Event.Event:Once(function()
	EarlyCalls += 1
end)
Early:Disconnect()
Event:Fire()
task.wait()
task.wait()
print("once-disconnected-early " .. P.num(EarlyCalls) .. " " .. tostring(Early.Connected))

-- Wait: "Yields the current thread until the signal fires and returns the arguments provided by the signal"
task.delay(0, function()
	Event:Fire("x", 7, true)
end)
local A, B, C = Event.Event:Wait()
print("wait-returns " .. tostring(A) .. " " .. P.num(B) .. " " .. tostring(C))
task.delay(0, function()
	Event:Fire()
end)
print("wait-no-args " .. P.num(select("#", Event.Event:Wait())))
