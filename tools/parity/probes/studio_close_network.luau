-- Networking members of a session that is already joined and goes nowhere: Player.OnTeleport ("fires when the TeleportState of a player
-- changes": no teleport is asked for) and NetworkClient's ConnectionAccepted and ConnectionFailed (a client connects before its scripts
-- run) take a connection and fire never in 30 frames, and a server has no NetworkClient.
-- members: Player.OnTeleport, NetworkClient.ConnectionAccepted, NetworkClient.ConnectionFailed
-- not counted (no result and no error): ReplicatedFirst:RemoveDefaultLoadingScreen
-- not counted (a game script may not read Workspace.StreamingIntegrityMode, so the line says nothing of the item): Enum.StreamingIntegrityMode.Default
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
P.sync()
local Player = Players.LocalPlayer or Players:GetPlayers()[1] or (Context and Context.Join()) or Players.PlayerAdded:Wait()
local Fired = { OnTeleport = 0, ConnectionAccepted = 0, ConnectionFailed = 0 }
local Connections = {}
print("OnTeleport connect " .. P.try(function()
	local Connection = Player.OnTeleport:Connect(function()
		Fired.OnTeleport += 1
	end)
	table.insert(Connections, Connection)
	return typeof(Connection)
end))
print("NetworkClient " .. P.try(function()
	local Found = game:FindService("NetworkClient")
	return if Found then Found.ClassName else "none"
end))
local Client = game:FindService("NetworkClient")
if Client then
	for _, Name in { "ConnectionAccepted", "ConnectionFailed" } do
		print(Name .. " connect " .. P.try(function()
			local Connection = (Client :: any)[Name]:Connect(function()
				Fired[Name] += 1
			end)
			table.insert(Connections, Connection)
			return typeof(Connection)
		end))
	end
end
local ReplicatedFirst = game:GetService("ReplicatedFirst")
print("RemoveDefaultLoadingScreen " .. P.try(function()
	return select("#", ReplicatedFirst:RemoveDefaultLoadingScreen())
end))
print("RemoveDefaultLoadingScreen again " .. P.try(function()
	return select("#", ReplicatedFirst:RemoveDefaultLoadingScreen())
end))
print("StreamingIntegrityMode " .. P.try(function()
	return tostring(workspace.StreamingIntegrityMode)
end))
for _ = 1, 30 do
	RunService.Heartbeat:Wait()
end
print("fired " .. Fired.OnTeleport .. " " .. Fired.ConnectionAccepted .. " " .. Fired.ConnectionFailed)
for _, Connection in Connections do
	Connection:Disconnect()
end
