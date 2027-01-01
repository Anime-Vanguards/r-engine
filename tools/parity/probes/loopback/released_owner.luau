-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- Whose a part 400 studs from the player is once it is let go of: the player's, who had it, or the server's, whom automatic ownership
-- gives it to. It is held for half a second, by its own Anchored or by a weld to an anchored part, and let go in one callback of a frame; in
-- that callback or the next one a script calls SetNetworkOwner or SetNetworkOwnershipAuto on another part, or none. The owner is read in
-- each callback from then on, after the call, to the end of the frame after the next.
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
local CALLS = {
	{ "SetNetworkOwner(nil)", function(Other)
		Other:SetNetworkOwner(nil)
	end },
	{ "SetNetworkOwner(player)", function(Other)
		Other:SetNetworkOwner(Player)
	end },
	{ "SetNetworkOwnershipAuto()", function(Other)
		Other:SetNetworkOwnershipAuto()
	end },
}
local CASES = {}
for _, Way in { "Anchored", "Weld" } do
	for Callback = 1, 4 do
		table.insert(CASES, { Way = Way, Callback = Callback })
		for _, Call in CALLS do
			for Later = 0, 1 do
				table.insert(CASES, { Way = Way, Callback = Callback, Call = Call, Later = Later })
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
-- (each case has two parts of its own: the one it holds, and one beside the player for the call)
for Index, Case in CASES do
	local Part, Other, Angle = Instance.new("Part"), Instance.new("Part"), Index * math.pi * 2 / #CASES
	Part.Size, Part.Position, Part.Parent = V(2, 2, 2), V(400, 1, Index * 5 - 140), workspace
	Other.Size, Other.Position, Other.Parent = V(1, 1, 1), V(math.cos(Angle) * 10, 0.5, math.sin(Angle) * 10), workspace
	Case.Part, Case.Other = Part, Other
end
Hold(0.5)
for _, Case in CASES do
	Case.Part:SetNetworkOwner(Player)
	if Case.Call and Case.Call[1]:find("Auto") then
		Case.Other:SetNetworkOwner(nil)
	end
end
Hold(1)
for _, Case in CASES do
	local Part, Post, Weld = Case.Part, Instance.new("Part"), Instance.new("Weld")
	if Case.Way == "Anchored" then
		Part.Anchored = true
	else
		Post.Size, Post.CanCollide, Post.Anchored, Post.CFrame, Post.Parent = V(1, 1, 1), false, true, Part.CFrame, workspace
		Weld.Part0, Weld.Part1, Weld.Parent = Post, Part, Post
	end
	Hold(0.5)
	local Frames = { {}, {}, {} }
	for Step = Case.Callback, 12 do
		RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
		if Step == Case.Callback then
			if Case.Way == "Anchored" then
				Part.Anchored = false
			else
				Weld:Destroy()
			end
		end
		if Case.Later == Step - Case.Callback then
			Case.Call[2](Case.Other)
		end
		table.insert(Frames[(Step - 1) // 4 + 1], Owner(Part))
	end
	Post:Destroy()
	local Call = if Case.Call then `{Case.Call[1]} on another part in {if Case.Later == 0 then "that callback" else "the next one"}` else "no call"
	print(`{if Case.Way == "Weld" then "weld destroyed" else "Anchored off"} in {FRAME[Case.Callback]}, {Call}: {table.concat(Frames[1], " ")}; next frame {table.concat(Frames[2], " ")}; then {table.concat(Frames[3], " ")}`)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
