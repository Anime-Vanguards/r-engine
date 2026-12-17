-- parity: loopback
-- RemoteEvent delivery as the documentation states it (RemoteEvent, scripting/events/remote#delivery-guarantees): firing
-- doesn't yield (FireClient, FireAllClients, FireServer); messages arrive in the order fired across different RemoteEvents
-- (A, B, A), each way; messages that arrive while nothing is connected are queued and delivered in order once a handler
-- connects, each way; and OnServerEvent's first parameter is the firing client's player.
-- members: RemoteEvent:FireClient, RemoteEvent:FireAllClients, RemoteEvent:FireServer, RemoteEvent.OnClientEvent, RemoteEvent.OnServerEvent
local Storage = game:GetService("ReplicatedStorage")
local function Remote(Name)
	local Event = Instance.new("RemoteEvent")
	Event.Name = Name
	Event.Parent = Storage
	return Event
end
-- Whether a call made from a new thread has finished when resume returns ("dead": it never yielded)
local function Yields(Function, ...)
	local Thread = coroutine.create(Function)
	coroutine.resume(Thread, ...)
	return coroutine.status(Thread)
end
--- server
local Player = P.player()
local A, B = Remote("DocsA"), Remote("DocsB")
local Queue = Remote("DocsQueue")
local Order = {}
local From = {}
A.OnServerEvent:Connect(function(Sender, Value)
	table.insert(Order, "A" .. Value)
	table.insert(From, Sender == Player)
end)
B.OnServerEvent:Connect(function(Sender, Value)
	table.insert(Order, "B" .. Value)
	table.insert(From, Sender == Player)
end)
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteEvent: "Scripts firing a `Class.RemoteEvent` do not yield."
print("FireClient from a new thread, when resume returns: " .. Yields(A.FireClient, A, Player, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteEvent: "Scripts firing a `Class.RemoteEvent` do not yield."
print("FireAllClients from a new thread, when resume returns: " .. Yields(A.FireAllClients, A, 0))
A:FireClient(Player, 1)
B:FireClient(Player, 2)
A:FireClient(Player, 3)
B:FireAllClients(4)
A:FireAllClients(5)
-- (fired to the client before it connects anything to Queue)
Queue:FireClient(Player, 1)
Queue:FireClient(Player, 2)
Queue:FireClient(Player, 3)
P.meet("fired")
-- (the client has fired to Queue before anything here is connected to it)
for _ = 1, 10 do
	task.wait()
end
local Queued = {}
Queue.OnServerEvent:Connect(function(_, Value)
	table.insert(Queued, Value)
end)
for _ = 1, 10 do
	task.wait()
end
-- docs: https://create.roblox.com/docs/scripting/events/remote#remoteevents: "Messages arrive in the order you fire them, **including across different `Class.RemoteEvent` instances**."
print("from the client, in order: " .. table.concat(Order, " "))
-- docs: https://create.roblox.com/docs/scripting/events/remote#client-server: "the first parameter of the event handler on the server is always the `Class.Player` object of the client that calls it"
print("first parameter is the client's player: " .. tostring(#From == 3 and From[1] and From[2] and From[3]))
-- docs: https://create.roblox.com/docs/scripting/events/remote#remoteevents: "Roblox queues it and delivers it, in order, as soon as a handler connects."
print("fired before a handler connected: " .. table.concat(Queued, " "))
P.meet("done")
--- client
local A = Storage:WaitForChild("DocsA")
local B = Storage:WaitForChild("DocsB")
local Queue = Storage:WaitForChild("DocsQueue")
local Order = {}
A.OnClientEvent:Connect(function(Value)
	table.insert(Order, "A" .. Value)
end)
B.OnClientEvent:Connect(function(Value)
	table.insert(Order, "B" .. Value)
end)
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteEvent: "Scripts firing a `Class.RemoteEvent` do not yield."
print("FireServer from a new thread, when resume returns: " .. Yields(A.FireServer, A, 0))
B:FireServer(1)
A:FireServer(2)
-- (fired to the server before it connects anything to Queue)
Queue:FireServer(1)
Queue:FireServer(2)
Queue:FireServer(3)
P.meet("fired")
for _ = 1, 10 do
	task.wait()
end
local Queued = {}
Queue.OnClientEvent:Connect(function(Value)
	table.insert(Queued, Value)
end)
for _ = 1, 10 do
	task.wait()
end
-- docs: https://create.roblox.com/docs/scripting/events/remote#remoteevents: "Messages arrive in the order you fire them, **including across different `Class.RemoteEvent` instances**. ... This applies whether you use `Class.RemoteEvent:FireClient()|FireClient()` or `Class.RemoteEvent:FireAllClients()|FireAllClients()`."
print("from the server, in order: " .. table.concat(Order, " "))
-- docs: https://create.roblox.com/docs/scripting/events/remote#remoteevents: "Roblox queues it and delivers it, in order, as soon as a handler connects."
print("fired before a handler connected: " .. table.concat(Queued, " "))
P.meet("done")
