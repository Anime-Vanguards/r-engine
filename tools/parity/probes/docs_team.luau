-- Team and Teams as Roblox's reference states them (expected/docs_team.txt names the pages): GetTeams returning only
-- the teams parented directly to Teams, TeamColor and AutoAssignable's types, and on the client's own player
-- GetPlayers listing a player whose Team is the team and Neutral false, PlayerAdded firing when the player is assigned,
-- PlayerRemoved when Neutral is set to true or the player joins a different team (no identity is printed: only whether
-- the player passed is the client's own)
-- members: Teams:GetTeams, Team:GetPlayers, Team.PlayerAdded, Team.PlayerRemoved
-- not counted (only type, existence, no-error or a read-back): Team.TeamColor, Team.AutoAssignable
local Players = game:GetService("Players")
local Teams = game:GetService("Teams")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Has(List, Item)
	return table.find(List, Item) ~= nil
end

local Red = Instance.new("Team")
Red.Name = "DocsRed"
Red.TeamColor = BrickColor.new("Bright red")
Red.Parent = Teams
local Blue = Instance.new("Team")
Blue.Name = "DocsBlue"
Blue.TeamColor = BrickColor.new("Bright blue")
Blue.Parent = Teams
local Nested = Instance.new("Team")
Nested.Name = "DocsNested"
Nested.TeamColor = BrickColor.new("Lime green")
Nested.Parent = Red
local Elsewhere = Instance.new("Team")
Elsewhere.Name = "DocsElsewhere"
Elsewhere.TeamColor = BrickColor.new("New Yeller")
Elsewhere.Parent = workspace

-- "returns a table containing the game's Team objects ... only ... Team objects that are directly parented to the
-- Teams service"
Show("get-teams-direct", function()
	local List = Teams:GetTeams()
	return tostring(Has(List, Red)) .. " " .. tostring(Has(List, Blue))
end)
Show("get-teams-nested", function()
	return tostring(Has(Teams:GetTeams(), Nested))
end)
Show("get-teams-elsewhere", function()
	return tostring(Has(Teams:GetTeams(), Elsewhere))
end)
Show("team-color-type", function()
	return typeof(Red.TeamColor) .. " " .. Red.TeamColor.Name
end)
Show("auto-assignable-type", function()
	return typeof(Red.AutoAssignable)
end)
-- a new team no player is assigned to
Show("get-players-empty", function()
	return P.num(#Red:GetPlayers())
end)

local Player = Players.LocalPlayer
if not Player then
	print("no local player")
	return
end
local Added = { [Red] = 0, [Blue] = 0 }
local Removed = { [Red] = 0, [Blue] = 0 }
local Mine = true
for _, Team in { Red, Blue } do
	Team.PlayerAdded:Connect(function(Who)
		Added[Team] += 1
		Mine = Mine and Who == Player
	end)
	Team.PlayerRemoved:Connect(function(Who)
		Removed[Team] += 1
		Mine = Mine and Who == Player
	end)
end
local function Counts()
	return `red +{Added[Red]} -{Removed[Red]} blue +{Added[Blue]} -{Removed[Blue]}`
end
local function Members(Team)
	local List = Team:GetPlayers()
	return P.num(#List) .. (if #List == 1 then " " .. tostring(List[1] == Player) else "")
end

-- "A Player is considered assigned if their Player.Team property is equal to the Team and Player.Neutral is false"
P.sync()
Player.Team = Red
Player.Neutral = false
P.sync()
print("assigned-red " .. Counts() .. " members " .. Members(Red) .. " " .. Members(Blue))
-- PlayerRemoved: "This can be due to ... Player.Neutral being set to true or the Player joining a different team"
Player.Neutral = true
P.sync()
print("neutral " .. Counts() .. " members " .. Members(Red))
Player.Neutral = false
P.sync()
print("not-neutral " .. Counts() .. " members " .. Members(Red))
Player.Team = Blue
P.sync()
print("joined-blue " .. Counts() .. " members " .. Members(Red) .. " " .. Members(Blue))
-- each handler was passed the client's own player
print("passed-own-player " .. tostring(Mine))
Player.Neutral = true
Player.Team = nil
for _, Team in { Red, Blue, Nested, Elsewhere } do
	Team:Destroy()
end
