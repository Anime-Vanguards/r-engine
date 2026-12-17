-- parity: loopback
-- NetworkReplicator:GetPlayer as the reference states it: on the server each connection's player, on the client its own.
-- members: NetworkReplicator:GetPlayer
--- server
local Player = P.player()
P.meet("ready")
local Found = {}
for _, Child in game:GetService("NetworkServer"):GetChildren() do
	if Child:IsA("NetworkReplicator") then
		table.insert(Found, Child:GetPlayer())
	end
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/NetworkReplicator#GetPlayer: "On a `Class.ServerReplicator`, this is the remote client's player; on a `Class.ClientReplicator` it is the local player."
print("the replicators' players: " .. #Found .. ", the client's player " .. tostring(Found[1] == Player))
P.meet("done")
--- client
P.meet("ready")
local Replicator = game:GetService("NetworkClient"):FindFirstChildWhichIsA("NetworkReplicator")
print("the replicator's player is the LocalPlayer: " .. tostring(Replicator ~= nil and Replicator:GetPlayer() == game:GetService("Players").LocalPlayer))
P.meet("done")
