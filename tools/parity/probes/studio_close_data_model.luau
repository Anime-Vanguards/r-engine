-- DataModel's place ids in a place that was never published, which Roblox's reference leaves open (PlaceId "will correspond with the
-- template being used", CreatorId the owner's "UserId" or group's ID), and that they are read-only; and the events of a game that
-- does not end or change while a probe runs: GraphicsQualityChangeRequest (the F10 hotkeys), ServerLowMemoryWarning (memory pressure),
-- ServerRestartScheduled (a restart from the Creator Hub), Close (the game shutting down) and ServiceRemoving (a service torn down
-- with it) each take a connection and fire never in 30 frames. An id prints as 0 or "not 0" only.
-- members: DataModel.PlaceId, DataModel.GameId, DataModel.CreatorId, DataModel.CreatorType
-- members: DataModel.GraphicsQualityChangeRequest, DataModel.ServerLowMemoryWarning, DataModel.ServerRestartScheduled
-- members: ServiceProvider.Close, ServiceProvider.ServiceRemoving
local RunService = game:GetService("RunService")
P.sync()
local function Zero(Value)
	return if Value == 0 then "0" else "not 0"
end
for _, Name in { "PlaceId", "GameId", "CreatorId" } do
	print(Name .. " " .. P.try(function()
		local Value = (game :: any)[Name]
		return typeof(Value), Zero(Value), Value == math.floor(Value)
	end))
end
print("CreatorType " .. P.try(function()
	return tostring(game.CreatorType)
end))
for _, Write in { { "PlaceId", 5 }, { "GameId", 5 }, { "CreatorId", 5 }, { "CreatorType", Enum.CreatorType.Group } } do
	print(Write[1] .. " write " .. P.try(function()
		(game :: any)[Write[1]] = Write[2]
		return Zero(tonumber((game :: any)[Write[1]]) or 0)
	end))
end
local Fired, Connections = {}, {}
local Events = { "GraphicsQualityChangeRequest", "ServerLowMemoryWarning", "ServerRestartScheduled", "Close", "ServiceRemoving" }
for _, Name in Events do
	Fired[Name] = 0
	print(Name .. " connect " .. P.try(function()
		local Connection = (game :: any)[Name]:Connect(function()
			Fired[Name] += 1
		end)
		table.insert(Connections, Connection)
		return typeof(Connection), Connection.Connected
	end))
end
-- a service made now adds one and removes none
print("service made " .. P.try(function()
	return game:GetService("KeyframeSequenceProvider").ClassName
end))
for _ = 1, 30 do
	RunService.Heartbeat:Wait()
end
for _, Name in Events do
	print(Name .. " fired " .. Fired[Name])
end
for _, Connection in Connections do
	Connection:Disconnect()
end
