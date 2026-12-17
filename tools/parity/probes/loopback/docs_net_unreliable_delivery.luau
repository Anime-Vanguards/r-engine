-- parity: loopback
-- What an UnreliableRemoteEvent hands its handlers as the reference states it: the arguments the call passed, after the firing
-- client's player on the server. Any one event may be lost, so each side fires one a frame for a second.
-- members: UnreliableRemoteEvent.OnClientEvent, UnreliableRemoteEvent.OnServerEvent
--- server
local Player = P.player()
local Event = Instance.new("UnreliableRemoteEvent")
Event.Name = "DocsDelivery"
Event.Parent = game:GetService("ReplicatedStorage")
local Got
Event.OnServerEvent:Connect(function(...)
	Got = Got or table.pack(...)
end)
P.meet("ready")
for _ = 1, 60 do
	Event:FireClient(Player, "to the client", 12)
	task.wait()
end
P.meet("fired")
task.wait(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent#FireServer: "Connected events receive the `Class.Player` argument of the firing client."
print("OnServerEvent: " .. tostring(Got ~= nil and Got[1] == Player) .. " " .. tostring(Got and Got[2]) .. " " .. tostring(Got and Got[3]) .. ", " .. tostring(Got and Got.n) .. " values")
P.meet("done")
--- client
local Event = game:GetService("ReplicatedStorage"):WaitForChild("DocsDelivery")
local Got
Event.OnClientEvent:Connect(function(...)
	Got = Got or table.pack(...)
end)
P.meet("ready")
for _ = 1, 60 do
	Event:FireServer("to the server", 34)
	task.wait()
end
P.meet("fired")
task.wait(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/UnreliableRemoteEvent#FireClient: "Fires the `Class.UnreliableRemoteEvent.OnClientEvent|OnClientEvent` event for the specific client in the required `Class.Player` argument."
print("OnClientEvent: " .. tostring(Got and Got[1]) .. " " .. tostring(Got and Got[2]) .. ", " .. tostring(Got and Got.n) .. " values")
P.meet("done")
