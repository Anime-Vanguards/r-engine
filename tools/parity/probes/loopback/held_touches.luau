-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- Touches of a player's part that the server holds still for a while: by a weld to an anchored part in a Camera the server made, which
-- the client doesn't get, so its copy stays loose, by the same in a Folder, or by its own Anchored. It lies in another of the player's
-- parts, given to them before it or after, or in an anchored one. The client moves it in before or while it is held, and out again
-- while it is held or once it is loose, and then in and out once more. Each line has Touched and TouchEnded of the other part, by
-- what was done last: the server hears nothing of a part it holds and an anchored one, and goes on from what it had heard.
-- members: BasePart.Touched, BasePart.TouchEnded
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- { how it is held, the other part, when it goes in, when it comes out }
local CASES = {
	{ "Camera", "loose, given first", "loose", "loose" },
	{ "Camera", "loose, given last", "loose", "loose" },
	{ "Camera", "loose, given first", "loose", "held" },
	{ "Camera", "loose, given last", "loose", "held" },
	{ "Camera", "loose, given first", "held", "loose" },
	{ "Camera", "loose, given last", "held", "loose" },
	{ "Camera", "anchored", "loose", "loose" },
	{ "Camera", "anchored", "loose", "held" },
	{ "Camera", "anchored", "held", "loose" },
	{ "Camera", "anchored", "held", "held" },
	{ "Folder", "anchored", "loose", "loose" },
	{ "Anchored", "anchored", "loose", "loose" },
}
-- { what is done, whether a case takes part, how fast the client moves it }
local STEPS = {
	{ "in", function(Case) return Case[3] == "loose" end, -20 },
	{ "held" },
	{ "in", function(Case) return Case[3] == "held" end, -20 },
	{ "out", function(Case) return Case[4] == "held" end, 20 },
	{ "let go" },
	{ "out", function(Case) return Case[4] == "loose" end, 20 },
	{ "in again", function() return true end, -20 },
	{ "out again", function() return true end, 20 },
}
local Movers, Others, Heard = {}, {}, {}
local function Listen(Index)
	Heard[Index] = {}
	for _, Event in { "Touched", "TouchEnded" } do
		Others[Index][Event]:Connect(function(Hit)
			if Hit == Movers[Index] then
				table.insert(Heard[Index], Event)
			end
		end)
	end
end
local Lines = table.create(#CASES, "")
-- (most of what the client hears is at the server 0.1 to 0.2 seconds later, but now and then it takes longer)
local function Note(Step)
	Hold(1)
	for Index in CASES do
		if Heard[Index][1] then
			Lines[Index] ..= `; {Step} {table.concat(Heard[Index], " ")}`
			table.clear(Heard[Index])
		end
	end
end
local function Print()
	for Index, Case in CASES do
		print(`{Case[1]}, one {Case[2]}, in while {Case[3]}, out while {Case[4]}{Lines[Index]}`)
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
-- Holds Part still, and returns what lets it go
local function Still(Part, Way)
	if Way == "Anchored" then
		Part.Anchored = true
		return function()
			Part.Anchored = false
		end
	end
	local Box, Other, Weld = Instance.new(Way), Instance.new("Part"), Instance.new("Weld")
	Other.Size, Other.CanCollide, Other.CanTouch, Other.Anchored, Other.CFrame = V(1, 1, 1), false, false, true, Part.CFrame
	Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Part, Box, Box, Part
	return function()
		Box:Destroy()
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
-- (the character keeps the parts near it the player's)
Player:LoadCharacter()
Hold(1)
workspace.Gravity = 0
for Index, Case in CASES do
	local At = V((Index - 1) % 6 * 7 - 17.5, 8, if Index > 6 then 9 else -9)
	local Mover, Other = Instance.new("Part"), Instance.new("Part")
	Other.Name, Other.Size, Other.Position, Other.CanCollide, Other.Anchored, Other.Parent = "Other" .. Index, V(4, 4, 4), At, false, Case[2] == "anchored", workspace
	Mover.Name, Mover.Size, Mover.Position, Mover.CanCollide, Mover.Parent = "Mover" .. Index, V(2, 2, 2), At + V(0, 6, 0), false, workspace
	Movers[Index], Others[Index] = Mover, Other
	Listen(Index)
end
for _, When in { "first", "mover", "last" } do
	for Index, Case in CASES do
		if When == "mover" then
			Movers[Index]:SetNetworkOwner(Player)
		elseif Case[2]:find(When) then
			Others[Index]:SetNetworkOwner(Player)
		end
	end
	Hold(0.2)
end
local Free = {}
for At, Step in STEPS do
	P.meet(`before {At}`)
	for Index, Case in CASES do
		if Step[1] == "held" then
			Free[Index] = Still(Movers[Index], Case[1])
		elseif Step[1] == "let go" then
			Free[Index]()
		end
	end
	P.meet(`after {At}`)
	Note(Step[1])
end
Print()
P.meet("end")
--- client
P.player()
P.meet("ready")
for Index in CASES do
	Movers[Index], Others[Index] = workspace:WaitForChild("Mover" .. Index), workspace:WaitForChild("Other" .. Index)
	Listen(Index)
end
for At, Step in STEPS do
	P.meet(`before {At}`)
	for Index, Case in CASES do
		if Step[2] and Step[2](Case) then
			Movers[Index].AssemblyLinearVelocity = V(0, Step[3], 0)
		end
	end
	Hold(0.3)
	for Index, Case in CASES do
		if Step[2] and Step[2](Case) then
			Movers[Index].AssemblyLinearVelocity = Vector3.zero
		end
	end
	Hold(0.2)
	P.meet(`after {At}`)
	Note(Step[1])
end
P.meet("end")
Print()
