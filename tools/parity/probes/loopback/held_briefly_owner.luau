-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A part whose owner a script set, held still for a moment by a weld to an anchored part or by its own Anchored: in no physics step (held
-- and let go in one PreSimulation), in one (let go in that frame's PostSimulation), in those from one Heartbeat to the next, or for half a
-- second. Whose it is, and whether that is automatic, before it is held, as it is let go and 8 s later. Parts 400 studs from the
-- player, given to them, and parts 14 studs from them that the server keeps, so automatic ownership has each go the other way. The
-- parts lie still, or were thrown up a moment before.
-- members: BasePart:SetNetworkOwner, BasePart:GetNetworkOwner, BasePart:GetNetworkOwnershipAuto, BasePart.Anchored
--- server
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local Heartbeat, PreSimulation, PostSimulation = RunService.Heartbeat, RunService.PreSimulation, RunService.PostSimulation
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
local TIMES = {
	{ "no step", function(Part, Way)
		PreSimulation:Wait()
		Still(Part, Way)()
	end },
	{ "one step", function(Part, Way)
		PreSimulation:Wait()
		local Free = Still(Part, Way)
		PostSimulation:Wait()
		Free()
	end },
	{ "a Heartbeat to the next", function(Part, Way)
		Heartbeat:Wait()
		local Free = Still(Part, Way)
		Heartbeat:Wait()
		Free()
	end },
	{ "half a second", function(Part, Way)
		local Free = Still(Part, Way)
		Hold(0.5)
		Free()
	end },
}
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(2)
local Lines, Left = {}, 0
for _, Near in { false, true } do
	for _, Way in { "Weld", "Anchored" } do
		for _, Moving in { false, true } do
			for _, Time in TIMES do
				Left += 1
				local Index = Left
				task.spawn(function()
					local Part = Instance.new("Part")
					local Angle = Index * math.pi / 8
					Part.Size, Part.Position, Part.Parent = V(2, 2, 2), if Near then V(math.cos(Angle) * 14, 1, math.sin(Angle) * 14) else V(400, 1, Index * 5 - 40), workspace
					Hold(1)
					Part:SetNetworkOwner(if Near then nil else Player)
					Hold(1)
					if Moving then
						Part.AssemblyLinearVelocity = V(0, 60, 0)
						Hold(0.2)
					end
					local Seen = { Owner(Part) }
					Time[2](Part, Way)
					table.insert(Seen, Owner(Part))
					Hold(8)
					table.insert(Seen, Owner(Part))
					Lines[Index] = `{if Near then "near, the server's" else "far, the player's"}, {Way}, {if Moving then "thrown" else "lies still"}, {Time[1]}: {table.concat(Seen, ", ")}`
					Left -= 1
				end)
			end
		end
	end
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
