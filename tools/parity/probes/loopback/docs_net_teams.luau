-- parity: loopback
-- A player's team as the reference states it: setting Team joins it (Team.PlayerAdded, TeamColor, Neutral), setting TeamColor
-- switches to the team of that color or to none, and Neutral takes the player off it (Team.PlayerRemoved).
-- members: Player.Team, Player.TeamColor, Player.Neutral
local Teams = game:GetService("Teams")
--- server
local function Made(Name, Color)
	local Team = Instance.new("Team")
	Team.Name = Name
	Team.TeamColor = BrickColor.new(Color)
	Team.AutoAssignable = false
	Team.Parent = Teams
	return Team
end
local Red, Blue = Made("DocsRed", "Bright red"), Made("DocsBlue", "Bright blue")
local Events = {}
for _, Team in { Red, Blue } do
	Team.PlayerAdded:Connect(function()
		table.insert(Events, Team.Name .. " added")
	end)
	Team.PlayerRemoved:Connect(function()
		table.insert(Events, Team.Name .. " removed")
	end)
end
local function Fired()
	task.wait(0.2)
	table.sort(Events)
	local Text = table.concat(Events, ", ")
	table.clear(Events)
	return Text
end
local Player = P.player()
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Team#AutoAssignable: "If no such team is available, `Class.Player.Neutral` will be set to true."
print("joined with no auto-assignable team: Neutral " .. tostring(Player.Neutral) .. ", Team " .. tostring(Player.Team))
Player.Team = Red
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Team: "When this property is set, the player has joined the `Class.Team` and the `Class.Team.PlayerAdded` event fires on the associated team."
print("Team set: " .. Fired())
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Neutral: "When `false`, the player is on a specific team. The `Class.Player.Team|Team` property will correspond to the `Class.Team` that the player is on, as will the `Class.Player.TeamColor|TeamColor`."
print("then: Neutral " .. tostring(Player.Neutral) .. ", TeamColor " .. Player.TeamColor.Name .. ", GetPlayers " .. #Red:GetPlayers())
-- docs: https://create.roblox.com/docs/reference/engine/classes/Team: "Changing `Class.Player.TeamColor` will cause `Class.Player.Team` to switch to the Team with the corresponding `Class.Team.TeamColor`"
Player.TeamColor = BrickColor.new("Bright blue")
print("TeamColor set to DocsBlue's: " .. tostring(Player.Team) .. "; " .. Fired())
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#TeamColor: "If no `Class.Team` object has the associated `Datatype.BrickColor`, the player will not be associated with a team."
Player.TeamColor = BrickColor.new("Bright green")
print("TeamColor set to no team's: " .. tostring(Player.Team) .. "; " .. Fired())
Player.Team = Red
Fired()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Team#PlayerRemoved: "This can be due to the `Class.Player` leaving the game, `Class.Player.Neutral` being set to true or the `Class.Player` joining a different team."
Player.Neutral = true
print("Neutral set: " .. Fired() .. ", GetPlayers " .. #Red:GetPlayers())
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
