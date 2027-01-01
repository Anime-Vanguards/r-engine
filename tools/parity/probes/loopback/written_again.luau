-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- An automatic part 14 studs from the player's character, which is the server's by SetNetworkOwner(nil), that a script of the server's writes
-- to once, or twice two seconds apart: a velocity, another one, the same one, a CFrame. First with nothing else the player owns, then with a
-- part 180 studs away that a script gave the player. Whose the part is, and whether that is automatic, right after the first write and 1.5 s,
-- 2.5 s, 3.5 s, 4.5 s and 5.5 s later
-- members: BasePart:SetNetworkOwner, BasePart:GetNetworkOwner, BasePart:GetNetworkOwnershipAuto
--- server
local Players, Heartbeat = game:GetService("Players"), game:GetService("RunService").Heartbeat
local V = Vector3.new
Players.CharacterAutoLoads = false
local Player = P.player()
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local function Owner(Part)
	local Ok, Who = pcall(Part.GetNetworkOwner, Part)
	if not Ok then
		return "none"
	end
	return (if Who == Player then "player" elseif Who == nil then "server" else "other") .. (if Part:GetNetworkOwnershipAuto() then " (automatic)" else "")
end
local function Velocity(Y)
	return function(Part)
		Part.AssemblyLinearVelocity = V(0, Y, 0)
	end
end
local function Move(Part)
	Part.CFrame += V(0, 1, 0)
end
local CASES = {
	{ "a velocity", Velocity(5) },
	{ "a velocity, another", Velocity(5), Velocity(6) },
	{ "a velocity, the same", Velocity(5), Velocity(5) },
	{ "a CFrame", Move },
	{ "a CFrame, another", Move, Move },
	{ "a velocity, a CFrame", Velocity(5), Move },
	{ "a CFrame, a velocity", Move, Velocity(5) },
}
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(400, 1, 400), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(2)
local Root = Player.Character:WaitForChild("HumanoidRootPart")
Root:SetNetworkOwner(nil)
Hold(1)
print(`the character: {Owner(Root)}`)
local function Written(Case, Angle)
	local Part = Instance.new("Part")
	Part.Size, Part.Position, Part.Parent = V(1, 1, 1), V(math.cos(Angle) * 14, 0.5, math.sin(Angle) * 14), workspace
	Hold(2)
	local Seen = { Owner(Part) }
	local Time, Next, Again = 0, 1, Case[3]
	Case[2](Part)
	table.insert(Seen, Owner(Part))
	while Next < 6 do
		Time += Heartbeat:Wait()
		if Again and Time >= 2 then
			Again(Part)
			Again = nil
		end
		if Time >= Next + 0.5 then
			table.insert(Seen, Owner(Part))
			Next += 1
		end
	end
	Part:Destroy()
	return `{Case[1]}: {table.concat(Seen, ", ")}`
end
for _, Index in { 1, 2, 5 } do
	print(`nothing else is the player's, {Written(CASES[Index], 0)}`)
end
local Far = Instance.new("Part")
Far.Size, Far.Position, Far.Parent = V(1, 1, 1), V(180, 0.5, 0), workspace
Far:SetNetworkOwner(Player)
Hold(1)
local Lines, Left = {}, #CASES
for Index, Case in CASES do
	task.spawn(function()
		Lines[Index] = Written(Case, Index * math.pi * 2 / #CASES)
		Left -= 1
	end)
end
while Left > 0 do
	Heartbeat:Wait()
end
for _, Line in Lines do
	print(`a part far away is, {Line}`)
end
print(`the part far away: {Owner(Far)}`)
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
