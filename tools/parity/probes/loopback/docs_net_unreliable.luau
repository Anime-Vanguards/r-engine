-- parity: loopback
-- UnreliableRemoteEvent as the documentation states it (UnreliableRemoteEvent, scripting/events/remote#unreliableremoteevents):
-- firing doesn't yield; an event whose payload is far over the 1000-byte limit (a 10,000-byte string, so encoding overhead
-- cannot matter) is dropped, each way; and one that arrives while nothing is connected is discarded, not queued, each way.
-- Nothing prints whether a small event arrives: the page guarantees no delivery.
-- members: UnreliableRemoteEvent:FireClient, UnreliableRemoteEvent:FireAllClients, UnreliableRemoteEvent:FireServer
local Storage = game:GetService("ReplicatedStorage")
local Big = string.rep("x", 10000)
local function Remote(Name)
	local Event = Instance.new("UnreliableRemoteEvent")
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
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
--- server
local Player = P.player()
local Large = Remote("DocsLarge")
local Unheard = Remote("DocsUnheard")
local LargeCount = 0
Large.OnServerEvent:Connect(function(_, Value)
	if Value == Big then
		LargeCount += 1
	end
end)
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent: "Scripts firing a `Class.UnreliableRemoteEvent` do not yield."
print("FireClient from a new thread, when resume returns: " .. Yields(Large.FireClient, Large, Player, "small"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent: "Scripts firing a `Class.UnreliableRemoteEvent` do not yield."
print("FireAllClients from a new thread, when resume returns: " .. Yields(Large.FireAllClients, Large, "small"))
for _ = 1, 3 do
	Large:FireClient(Player, Big)
	Large:FireAllClients(Big)
end
-- (fired to the client before it connects anything to Unheard)
for _ = 1, 3 do
	Unheard:FireClient(Player, "small")
end
P.meet("fired")
Frames(20)
local UnheardCount = 0
Unheard.OnServerEvent:Connect(function()
	UnheardCount += 1
end)
Frames(20)
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent#FireServer: "Has a 1000 byte limit to the payload of the event. Events with larger payloads are dropped."
print("10000-byte events from the client received: " .. LargeCount)
-- docs: https://create.roblox.com/docs/scripting/events/remote#unreliableremoteevents: "Unlike a `Class.RemoteEvent`, Roblox discards the message immediately instead of queuing it."
print("events from the client before a handler connected, received after: " .. UnheardCount)
P.meet("done")
--- client
local Large = Storage:WaitForChild("DocsLarge")
local Unheard = Storage:WaitForChild("DocsUnheard")
local LargeCount = 0
Large.OnClientEvent:Connect(function(Value)
	if Value == Big then
		LargeCount += 1
	end
end)
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent: "Scripts firing a `Class.UnreliableRemoteEvent` do not yield."
print("FireServer from a new thread, when resume returns: " .. Yields(Large.FireServer, Large, "small"))
for _ = 1, 3 do
	Large:FireServer(Big)
end
-- (fired to the server before it connects anything to Unheard)
for _ = 1, 3 do
	Unheard:FireServer("small")
end
P.meet("fired")
Frames(20)
local UnheardCount = 0
Unheard.OnClientEvent:Connect(function()
	UnheardCount += 1
end)
Frames(20)
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent#FireClient: "Has a 1000 byte limit to the payload of the event. Events with larger payloads are dropped."
print("10000-byte events from the server received: " .. LargeCount)
-- docs: https://create.roblox.com/docs/scripting/events/remote#unreliableremoteevents: "Unlike a `Class.RemoteEvent`, Roblox discards the message immediately instead of queuing it."
print("events from the server before a handler connected, received after: " .. UnheardCount)
P.meet("done")
