-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- Whose a part 400 studs from the player is that a script gives to the player and holds in one callback, by its own Anchored or by a weld to an
-- anchored part, and lets go in a callback of the next frame, where it calls SetNetworkOwner(nil) on another part or not. The owner is read
-- before all that, and in each callback from the one that lets go to the end of the frame after the next.
-- members: BasePart:GetNetworkOwner, BasePart:SetNetworkOwner, BasePart.Anchored
--- server
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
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
	local Who = Part:GetNetworkOwner()
	return if Who == Player then "player" elseif Who == nil then "server" else "other"
end
local FRAME = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
local CASES = {}
for _, Way in { "Anchored", "Weld" } do
	for Give = 1, 4 do
		for Free = 1, 4 do
			for Call = 0, 1 do
				table.insert(CASES, { Way = Way, Give = Give, Free = Free, Call = Call })
			end
		end
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(1.5)
for Index, Case in CASES do
	local Part, Other, Angle = Instance.new("Part"), Instance.new("Part"), Index * math.pi * 2 / #CASES
	Part.Size, Part.Position, Part.Parent = V(2, 2, 2), V(400, 1, Index * 5 - 160), workspace
	Other.Size, Other.Position, Other.Parent = V(1, 1, 1), V(math.cos(Angle) * 14, 0.5, math.sin(Angle) * 14), workspace
	Case.Part, Case.Other = Part, Other
end
Hold(1)
for _, Case in CASES do
	local Part, Post, Weld = Case.Part, Instance.new("Part"), Instance.new("Weld")
	Post.Size, Post.CanCollide, Post.Anchored, Post.CFrame, Post.Parent = V(1, 1, 1), false, true, Part.CFrame, workspace
	Hold(0.1)
	local Before = Owner(Part)
	RunService[FRAME[Case.Give]]:Wait()
	Part:SetNetworkOwner(Player)
	if Case.Way == "Anchored" then
		Part.Anchored = true
	else
		Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
	end
	for Step = Case.Give + 1, 4 do RunService[FRAME[Step]]:Wait() end
	local Frames = { {}, {}, {} }
	for Step = 1, 12 do
		RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
		if Step == Case.Free then
			if Case.Way == "Anchored" then Part.Anchored = false else Weld:Destroy() end
			if Case.Call == 1 then Case.Other:SetNetworkOwner(nil) end
		end
		if Step >= Case.Free then table.insert(Frames[(Step - 1) // 4 + 1], Owner(Part)) end
	end
	Post:Destroy()
	print(`{Case.Way}, given in {FRAME[Case.Give]}, let go in the next {FRAME[Case.Free]}, {if Case.Call == 1 then "a call" else "no call"}: before {Before}; {table.concat(Frames[1], " ")}; next frame {table.concat(Frames[2], " ")}; then {table.concat(Frames[3], " ")}`)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
