-- parity: loopback clients=2
-- Player:Kick as the documentation states it (Player, Players, RemoteFunction): a client's Kick of another client's player
-- leaves that player in the game; the server's Kick of client 2's player disconnects it: an InvokeClient waiting on that
-- client throws, PlayerRemoving fires for it before Players' ChildRemoved (whether it is still under Players when a handler
-- runs is not printed: handlers run deferred), and then the server no longer has it. Only whether a call errors is printed,
-- never its message. Client 2 prints nothing.
-- members: Player:Kick
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
--- server
Players.CharacterAutoLoads = false
local All = P.players()
local Wait = Instance.new("RemoteFunction")
Wait.Name = "DocsKickWait"
Wait.Parent = Storage
local Events = {}
Players.PlayerRemoving:Connect(function(Player)
	table.insert(Events, "PlayerRemoving " .. Player.UserId)
end)
Players.ChildRemoved:Connect(function(Child)
	if Child:IsA("Player") then
		table.insert(Events, "ChildRemoved " .. Child.UserId)
	end
end)
P.meet("ready")
-- (client 2 has tried to kick player 1)
P.meet("tried")
task.wait(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Kick: "When using this method from a `Class.LocalScript`, only the local user's client can be kicked."
print("player 1 in the game after client 2's Kick of it: " .. tostring(Players:GetPlayerByUserId(1) == All[1]))
local Invoked = nil
task.spawn(function()
	Invoked = pcall(Wait.InvokeClient, Wait, All[2])
end)
task.wait(0.5)
All[2]:Kick("docs")
local Deadline = os.clock() + 20
while (#Events < 2 or Invoked == nil) and os.clock() < Deadline do
	task.wait()
end
task.wait(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteFunction#InvokeClient: "If the client disconnects while it's being invoked, `Class.RemoteFunction:InvokeClient()|InvokeClient()` throws an error."
print("InvokeClient waiting on the kicked client: " .. (if Invoked == nil then "waiting" elseif Invoked then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#PlayerRemoving: "This event fires right before a `Class.Player` leaves the experience, before `Class.Instance.ChildRemoved|ChildRemoved` fires on `Class.Players`"
print("events: " .. table.concat(Events, ", "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Kick: "Forcibly disconnect a player from the experience"
print("after: GetPlayers " .. #Players:GetPlayers() .. ", GetPlayerByUserId(2) " .. tostring(Players:GetPlayerByUserId(2)))
P.meet("done", 1)
--- client
local All = P.players()
local Wait = Storage:WaitForChild("DocsKickWait")
Wait.OnClientInvoke = function()
	task.wait(60)
end
P.meet("ready")
if P.client == 2 then
	pcall(All[1].Kick, All[1], "docs")
	-- (its lines, none, go to the server before the kick)
	__LoopbackFinish(__LoopbackLines, __LoopbackRealPrint)
	P.meet("tried")
	task.wait(30)
	return
end
P.meet("tried")
P.meet("done")
