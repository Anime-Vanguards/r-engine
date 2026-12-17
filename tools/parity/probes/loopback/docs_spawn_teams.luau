-- parity: loopback physics=on
-- Where a player spawns and which team they join, as Roblox's reference states it (expected/loopback/docs_spawn_teams.txt names the
-- pages): a joining player goes to the AutoAssignable team "that has the fewest players"; a SpawnLocation that is not Neutral takes
-- only players of its TeamColor, a disabled one takes nobody; AllowTeamChangeOnTouch gives the touching player its TeamColor and
-- Neutral, not while the spawn is disabled
-- members: SpawnLocation.Neutral, SpawnLocation.TeamColor, SpawnLocation.Enabled
-- members: SpawnLocation.AllowTeamChangeOnTouch, Team.AutoAssignable
--- server
local Teams = game:GetService("Teams")
local function Group(Name, Color, Auto)
	local Team = Instance.new("Team")
	Team.Name = Name
	Team.TeamColor = BrickColor.new(Color)
	Team.AutoAssignable = Auto
	Team.Parent = Teams
	return Team
end
local Red, Blue = Group("DocsRed", "Really red", false), Group("DocsBlue", "Really blue", true)
game:GetService("Players").CharacterAutoLoads = false
local Player = P.player()
P.meet("ready")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Found in workspace:GetDescendants() do
	if Found:IsA("SpawnLocation") then
		Found:Destroy()
	end
end
local function Spawn(Name, X, Color)
	local Pad = Instance.new("SpawnLocation")
	Pad.Name = Name
	Pad.Anchored = true
	Pad.Size = Vector3.new(12, 1, 12)
	Pad.Position = Vector3.new(X, 100, 0)
	Pad.Neutral = Color == nil
	Pad.Duration = 0
	if Color then
		Pad.TeamColor = BrickColor.new(Color)
	end
	Pad.Parent = workspace
	return Pad
end
local RedPad, BluePad, AnyPad = Spawn("Red", 0, "Really red"), Spawn("Blue", 200, "Really blue"), Spawn("Any", 400)
local function Load()
	Player:LoadCharacterAsync()
	local Root = Player.Character:WaitForChild("HumanoidRootPart")
	for _, Pad in { RedPad, BluePad, AnyPad } do
		if math.abs(Root.Position.X - Pad.Position.X) < 20 then
			return Pad.Name
		end
	end
	return `elsewhere {Root.Position}`
end
Show("auto-assign", function()
	return `{Player.Team} neutral {Player.Neutral}`
end)
Show("team-spawn", function()
	AnyPad.Enabled = false
	local First = Load()
	Player.Team = Red
	return `{First}, then {Load()}`
end)
Show("disabled-spawn", function()
	AnyPad.Enabled = true
	RedPad.Enabled = false
	return Load()
end)
Show("neutral-player", function()
	AnyPad.Enabled, RedPad.Enabled = true, true
	Player.Neutral = true
	return Load()
end)
Show("touch", function()
	RedPad.AllowTeamChangeOnTouch, BluePad.AllowTeamChangeOnTouch = true, true
	BluePad.Enabled = false
	local function Touch(Pad)
		Player.Character:PivotTo(Pad.CFrame + Vector3.new(0, 4, 0))
		task.wait(1.5)
		return `{Pad.Name} {Player.TeamColor} neutral {Player.Neutral}`
	end
	return `{Touch(RedPad)}, disabled {Touch(BluePad)}`
end)
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
