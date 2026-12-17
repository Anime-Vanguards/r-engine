-- parity: loopback
-- Workspace.DistributedGameTime as the reference states it: seconds the server has run on the server, seconds since it connected on
-- the client, so a client never reads more than the server it joined.
-- members: Workspace.DistributedGameTime
--- server
local Player = P.player()
local Clock = Instance.new("RemoteFunction")
Clock.Name = "DocsClock"
Clock.Parent = game:GetService("ReplicatedStorage")
P.meet("ready")
local Started, At = workspace.DistributedGameTime, time()
task.wait(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#DistributedGameTime: "The amount of time, in seconds, that the game has been running."
print("over a second it goes up by: " .. string.format("%.1f", workspace.DistributedGameTime - Started) .. ", time() by " .. string.format("%.1f", time() - At))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#DistributedGameTime: "on the server it represents how long the server has been running. On the client, it represents how long the client has been connected to the server."
local OnClient = Clock:InvokeClient(Player)
print("the client's is over 1 and no more than the server's: " .. tostring(OnClient > 1 and OnClient <= workspace.DistributedGameTime))
P.meet("done")
--- client
game:GetService("ReplicatedStorage"):WaitForChild("DocsClock").OnClientInvoke = function()
	return workspace.DistributedGameTime
end
P.meet("ready")
P.meet("done")
