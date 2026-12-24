-- parity: loopback place=studio clients=2 web=off
-- A joining player's character (Players.CharacterAutoLoads, src/services/players.rs JOIN_LOAD_DELAY, src/lua/server.luau
-- R.AppearanceWait): whether the server's CharacterAdded comes in a later frame than its PlayerAdded, and whether
-- CharacterAppearanceLoaded fires, for a player whose load takes no appearance (CanLoadCharacterAppearance off) and for one
-- whose load takes the avatar's (the default R15). Captured with Roblox's web unreachable, as r-engine runs: the avatar request
-- fails and the stand-in comes. How many frames pass isn't printed: it follows the server's load and how fast the request fails
-- (2 to 10 frames for the first player, 4 to 55 for the second, over six sessions).
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Frame = 0
RunService.Heartbeat:Connect(function()
	Frame += 1
end)
--- server
local Rows = {}
Players.PlayerAdded:Connect(function(Player)
	local Joined, Added = Frame, nil
	local Takes = Player.UserId == 2
	Player.CanLoadCharacterAppearance = Takes
	local Label = if Takes then "with the appearance" else "without the appearance"
	Player.CharacterAdded:Connect(function()
		Added = Frame
		table.insert(Rows, Player.UserId .. ": " .. Label .. ", CharacterAdded in a later frame than PlayerAdded " .. tostring(Added > Joined))
	end)
	Player.CharacterAppearanceLoaded:Connect(function()
		table.insert(Rows, Player.UserId .. ": " .. Label .. ", CharacterAppearanceLoaded with its character in place "
			.. tostring(Player.Character ~= nil) .. ", in CharacterAdded's frame " .. tostring(Added == Frame))
	end)
end)
local All = P.players()
local Deadline = os.clock() + 60
while os.clock() < Deadline and not (All[1] and All[1].Character and All[2] and All[2].Character) do
	task.wait()
end
task.wait(0.5)
P.meet("end")
table.sort(Rows)
for _, Row in Rows do
	print(Row)
end
--- client
P.meet("end")
