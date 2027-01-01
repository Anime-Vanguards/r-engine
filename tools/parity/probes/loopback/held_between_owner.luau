-- parity: loopback physics=on seconds=60
-- parity-page: networking group="Replication"
-- Whose a player's part is once it was held for less than a frame, when automatic ownership gives it to the server: one 400 studs from the
-- player that a script gave them a second before, and one 14 studs from them that they have by themselves, whose player's character goes
-- 400 studs away as the part is held. It is held in one callback of a frame, by its own Anchored or by a weld to an anchored part, and let
-- go in that callback or a later one of the same frame. Right after the hold a script calls SetNetworkOwner(nil) on another part, or none
-- does. The owner is read before the hold, as the part is let go and in each callback from then on, to the end of the frame after the next.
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
for _, Given in { true, false } do
	for _, Way in { "Anchored", "Weld" } do
		-- (a part the player has by themselves: from the callbacks after the frame's first one, the character goes away in the same one)
		for From = if Given then 1 else 2, 4 do
			for To = From, 4 do
				for _, Call in { false, true } do
					table.insert(CASES, { Given = Given, Way = Way, From = From, To = To, Call = Call })
				end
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
local Root = Player.Character.HumanoidRootPart
local Home = Root.CFrame
-- (each case has two parts of its own: the one it holds, and one beside the player for the call)
for Index, Case in CASES do
	local Part, Other, Angle = Instance.new("Part"), Instance.new("Part"), Index * math.pi * 2 / #CASES
	local Around = V(math.cos(Angle), 0, math.sin(Angle))
	Part.Size, Part.Position, Part.Parent = V(1, 1, 1), if Case.Given then V(-400, 0.5, Index * 5 - 100) else Around * 14 + V(0, 0.5, 0), workspace
	Other.Size, Other.Position, Other.Parent = V(0.5, 0.5, 0.5), Around * 10 + V(0, 0.25, 0), workspace
	Case.Part, Case.Other = Part, Other
end
Hold(0.5)
for _, Case in CASES do
	if Case.Given then
		Case.Part:SetNetworkOwner(Player)
	end
end
Hold(1)
for _, Case in CASES do
	local Part, Post, Weld = Case.Part, Instance.new("Part"), Instance.new("Weld")
	Post.Size, Post.CanCollide, Post.Anchored, Post.CFrame, Post.Parent = V(1, 1, 1), false, true, Part.CFrame, workspace
	Weld.Part0, Weld.Part1 = Post, Part
	local Frames, Before = { {}, {}, {} }, Owner(Part)
	for Step = Case.From, 12 do
		RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
		if Step == Case.From then
			if Case.Way == "Anchored" then
				Part.Anchored = true
			else
				Weld.Parent = Post
			end
			if not Case.Given then
				Root.CFrame = Home + V(400, 0, 0)
			end
			if Case.Call then
				Case.Other:SetNetworkOwner(nil)
			end
		end
		if Step == Case.To then
			if Case.Way == "Anchored" then
				Part.Anchored = false
			else
				Weld:Destroy()
			end
		end
		if Step >= Case.To then
			table.insert(Frames[(Step - 1) // 4 + 1], Owner(Part))
		end
	end
	Post:Destroy()
	print(
		`{if Case.Given then "far, given" else "near, automatic"}, {if Case.Way == "Weld" then "welded" else "Anchored"} in {FRAME[Case.From]}, let go in {if Case.From == Case.To then "that callback" else FRAME[Case.To]}, `
			.. `{if Case.Call then "SetNetworkOwner(nil) on another part" else "no call"}: {Before}, {table.concat(Frames[1], " ")}; next frame {table.concat(Frames[2], " ")}; then {table.concat(Frames[3], " ")}`
	)
	if not Case.Given then
		Root.CFrame = Home
		Hold(0.7)
	end
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
