-- parity: loopback streaming=legacy
-- What Roblox's pages leave open, as a Studio play test answers it: the ban methods with banning on, Player.Neutral against Team,
-- a PersistentPerPlayer model's players on both sides, and GetNetworkPing in a local session.
-- members: Player:GetNetworkPing
local Players = game:GetService("Players")
local function Try(Label, Function, ...)
	local Results = table.pack(pcall(Function, ...))
	for Index = 1, Results.n do
		Results[Index] = tostring(Results[Index])
	end
	print(Label .. ": " .. table.concat(Results, " | "))
end
--- server
local Player = P.player()
P.meet("ready")
-- 1. the ban methods with Players.BanningEnabled on, as a new place has it (UserIds is empty so that nobody is banned)
Try("BanAsync", Players.BanAsync, Players, { UserIds = {}, Duration = 60, DisplayReason = "docs", PrivateReason = "docs" })
Try("UnbanAsync", Players.UnbanAsync, Players, { UserIds = {} })
-- 2. Neutral against Team: the Player.Neutral and Team pages state different results
local Team = Instance.new("Team")
Team.Name = "DocsTeam"
Team.TeamColor = BrickColor.new("Bright red")
Team.AutoAssignable = false
Team.Parent = game:GetService("Teams")
Player.Team = Team
print("on a team: " .. tostring(Player.Team) .. " " .. tostring(Player.Neutral) .. " " .. tostring(Player.TeamColor))
Player.Neutral = true
task.wait()
print("made neutral: " .. tostring(Player.Team) .. " " .. tostring(Player.Neutral) .. " " .. tostring(Player.TeamColor))
-- 3. GetPersistentPlayers right after AddPersistentPlayer, then after a frame
local Model = Instance.new("Model")
Model.Name = "DocsPersistent"
Model.ModelStreamingMode = Enum.ModelStreamingMode.PersistentPerPlayer
Model.Parent = workspace
Model:AddPersistentPlayer(Player)
print("persistent players at once: " .. #Model:GetPersistentPlayers())
task.wait()
print("a frame later: " .. #Model:GetPersistentPlayers())
P.meet("added")
-- 4. GetNetworkPing on the server in a local session
task.wait(3)
print("the server's GetNetworkPing is above 0: " .. tostring(Player:GetNetworkPing() > 0))
P.meet("done")
--- client
P.meet("ready")
P.meet("added")
task.wait(2)
local Model = workspace:WaitForChild("DocsPersistent", 5)
print("the client's GetPersistentPlayers: " .. (if Model then tostring(#(Model :: any):GetPersistentPlayers()) else "no model"))
print("the client's GetNetworkPing is above 0: " .. tostring(Players.LocalPlayer:GetNetworkPing() > 0))
P.meet("done")
