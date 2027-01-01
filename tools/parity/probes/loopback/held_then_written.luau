-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A part 14 studs from the player, whose owner a script set, that a script of the server's holds still by a weld to an anchored part or by its
-- own Anchored, lets go again and writes to, all in one callback and in every order. Or it makes the owner automatic and writes to it, or sets
-- the other owner first. Whose the part is, and whether that is automatic, right after that, 0.2 s, 1.5 s and 5 s later
-- members: BasePart:SetNetworkOwner, BasePart:SetNetworkOwnershipAuto, BasePart:GetNetworkOwner, BasePart:GetNetworkOwnershipAuto, BasePart.Anchored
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
-- Holds Part still, and returns what lets it go
local function Still(Part, Way)
	if Way == "Anchored" then
		Part.Anchored = true
		return function()
			Part.Anchored = false
		end
	end
	local Post, Weld = Instance.new("Part"), Instance.new("Weld")
	Post.Size, Post.CanCollide, Post.Anchored, Post.CFrame, Post.Parent = V(1, 1, 1), false, true, Part.CFrame, workspace
	Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
	return function()
		Weld:Destroy()
		Post:Destroy()
	end
end
local WRITES = {
	{ "velocity", function(Part)
		Part.AssemblyLinearVelocity = V(0, 5, 0)
	end },
	{ "CFrame", function(Part)
		Part.CFrame += V(0, 1, 0)
	end },
}
local ORDERS = {
	{ "held, let go, written", function(Part, Way, Write)
		Still(Part, Way)()
		Write(Part)
	end },
	{ "held, written, let go", function(Part, Way, Write)
		local Free = Still(Part, Way)
		Write(Part)
		Free()
	end },
	{ "written, held, let go", function(Part, Way, Write)
		Write(Part)
		Still(Part, Way)()
	end },
}
local Cases = {}
for _, Set in { "player", "server" } do
	for _, Way in { "Weld", "Anchored" } do
		table.insert(Cases, { `the {Set}'s, {Way}, held, let go`, Set, function(Part)
			Still(Part, Way)()
		end })
		for _, Order in ORDERS do
			for _, Write in WRITES do
				table.insert(Cases, { `the {Set}'s, {Way}, {Order[1]}, {Write[1]}`, Set, function(Part)
					Order[2](Part, Way, Write[2])
				end })
			end
		end
	end
	for _, Write in WRITES do
		table.insert(Cases, { `the {Set}'s, automatic, written, {Write[1]}`, Set, function(Part)
			Part:SetNetworkOwnershipAuto()
			Write[2](Part)
		end })
		table.insert(Cases, { `the {Set}'s, written, automatic, {Write[1]}`, Set, function(Part)
			Write[2](Part)
			Part:SetNetworkOwnershipAuto()
		end })
		table.insert(Cases, { `the {Set}'s, only written, {Write[1]}`, Set, Write[2] })
	end
	local Other = if Set == "player" then "server" else "player"
	for _, Way in { "Weld", "Anchored", "automatic" } do
		table.insert(Cases, { `the {Set}'s, set to the {Other}, {Way}, written, velocity`, Set, function(Part)
			Part:SetNetworkOwner(if Other == "player" then Player else nil)
			if Way == "automatic" then
				Part:SetNetworkOwnershipAuto()
			else
				Still(Part, Way)()
			end
			WRITES[1][2](Part)
		end })
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(400, 1, 400), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(2)
local Lines, Left = {}, #Cases
for Index, Case in Cases do
	task.spawn(function()
		local Part, Angle = Instance.new("Part"), Index * math.pi * 2 / #Cases
		Part.Size, Part.Position, Part.Parent = V(1, 1, 1), V(math.cos(Angle) * 14, 0.5, math.sin(Angle) * 14), workspace
		Hold(1)
		Part:SetNetworkOwner(if Case[2] == "player" then Player else nil)
		Hold(1)
		local Seen = { Owner(Part) }
		Case[3](Part)
		table.insert(Seen, Owner(Part))
		Hold(0.2)
		table.insert(Seen, Owner(Part))
		Hold(1.3)
		table.insert(Seen, Owner(Part))
		Hold(3.5)
		table.insert(Seen, Owner(Part))
		Lines[Index] = `{Case[1]}: {table.concat(Seen, ", ")}`
		Left -= 1
	end)
end
while Left > 0 do
	Heartbeat:Wait()
end
for _, Line in Lines do
	print(Line)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
