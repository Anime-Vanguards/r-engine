-- parity: loopback physics=on seconds=60
-- parity-page: networking group="Replication"
-- Whose a part is that a script gives to the player, holds and lets go of within one frame: one 400 studs away, long at rest on the server
-- as it is given, held by its own Anchored or by a weld to an anchored part. All three in one callback, for each callback of a frame, and
-- spread over two or three. SetNetworkOwner(nil) on another part, which is the player's until then, comes before the hold, while it is
-- held, after it is let go, or not at all. The same for one that is given and left to SetNetworkOwnershipAuto and then held, let go in
-- that frame or the next, or left to it as it is let go, for one that is held and let go a second time in that frame's Heartbeat, and for
-- one 9 studs from the player that a frame after it was let go is given to them and left to SetNetworkOwnershipAuto. The same for one 9 to
-- 13 studs from the player that a script had left with the server, given and held in PreSimulation and let go later in that frame, whose
-- owner is read for twelve frames. A part 400 studs away that a script gave to the player a second before, or gives to them just before,
-- is held, linked to a bigger loose part by a second weld, let go of and unlinked, with the call before the link goes or without it, in
-- one Heartbeat or with the link there while a frame's physics runs; or it is linked and unlinked and never held. As controls, one is
-- given and never held, one is held and let go but not given, and one is given, held, let go and given to the server. The owner is read
-- before all of it, right after each call ("raises" where GetNetworkOwner does), and at the end of the frame's other callbacks and of
-- those of the next three or four; the other part's at the end.
-- Four sessions, the last three alike. In the first, the part of lines 23, 61 and 62 is the server's again a frame earlier.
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
	local Fine, Who = pcall(Part.GetNetworkOwner, Part)
	return if not Fine then "raises" elseif Who == Player then "player" elseif Who == nil then "server" else "other"
end
local FRAME = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
local CALLS = { "no call", "a call before the hold", "a call while held", "a call after" }
local CASES = {}
for _, Way in { "Anchored", "Weld" } do
	-- (the callbacks that give, hold and let go: 5 to 8 are those of the next frame)
	for _, When in { { 1, 1, 1 }, { 2, 2, 2 }, { 3, 3, 3 }, { 4, 4, 4 }, { 1, 2, 3 }, { 1, 1, 4 }, { 1, 3, 4 }, { 2, 4, 4 } } do
		for _, Call in CALLS do
			table.insert(CASES, { Way = Way, When = When, Call = Call })
		end
	end
	for _, When in { { 2, 2, 4 }, { 2, 2, 5 }, { 4, 4, 4 }, { 4, 4, 5 }, { 4, 4, 8 } } do
		table.insert(CASES, { Way = Way, When = When, Call = "no call", Kind = "and automatic" })
	end
	for _, When in { { 2, 2, 2 }, { 4, 4, 4 }, { 2, 4, 4 } } do
		table.insert(CASES, { Way = Way, When = When, Call = "no call", Kind = "automatic after" })
	end
	for _, Call in { "no call", "a call while held" } do
		table.insert(CASES, { Way = Way, When = { 1, 1, 2 }, Call = Call, Kind = "twice" })
	end
	for _, Again in { 5, 6 } do
		table.insert(CASES, { Way = Way, When = { 0, 2, 3 }, Call = "no call", Kind = "near", Again = Again })
	end
	for _, At in { 2, 4 } do
		table.insert(CASES, { Way = Way, When = { 0, At, At }, Call = "a call while held", Kind = "not given" })
		table.insert(CASES, { Way = Way, When = { At, At, At }, Call = "a call while held", Kind = "to the server after" })
	end
end
for _, Call in { "no call", "a call after" } do
	for _, At in { 2, 4 } do
		table.insert(CASES, { Way = "Nothing", When = { At, 0, At }, Call = Call, Kind = "never held" })
	end
end
for _, Way in { "Anchored", "Weld" } do
	for _, Free in { 3, 4 } do
		for _, Call in { "no call", "a call while held" } do
			table.insert(CASES, { Way = Way, When = { 2, 2, Free }, Call = Call, Kind = "near, the server's", Frames = 12 })
		end
	end
end
for _, Way in { "Anchored", "Weld", "Nothing" } do
	for _, At in { 4, 2 } do
		for _, Given in if Way == "Nothing" then { false } else { false, true } do
			for _, Call in { "no call", "a call while linked" } do
				table.insert(CASES, { Way = Way, When = { if Given then At else 0, if Way == "Nothing" then 0 else At, At }, Call = Call, Kind = "linked" })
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
	Part.Size, Part.Position, Part.Parent = V(2, 2, 2), if Case.Kind == "near" then V(9, 1, if Case.Way == "Weld" then Case.Again * 3 - 21 else 21 - Case.Again * 3) else V(400, 1, Index * 5 - 225), workspace
	Other.Size, Other.Position, Other.Parent = V(0.5, 0.5, 0.5), V(math.cos(Angle) * 16, 0.25, math.sin(Angle) * 16), workspace
	Case.Part, Case.Other = Part, Other
	if Case.Kind == "near, the server's" then
		local Place = Index % 8
		Part.Position = V(if Place < 4 then -9 else -12, 1, Place % 4 * 3 - 4.5)
	elseif Case.Kind == "linked" then
		local Bigger = Instance.new("Part")
		Bigger.Size, Bigger.Position, Bigger.Parent = V(4, 4, 4), Part.Position + V(4, 1, 0), workspace
		Case.Bigger = Bigger
	end
end
Hold(1)
for _, Case in CASES do
	Case.Other:SetNetworkOwner(Player)
	if Case.Kind == "near, the server's" then
		Case.Part:SetNetworkOwner(nil)
	elseif Case.Kind == "linked" and Case.When[1] == 0 then
		Case.Part:SetNetworkOwner(Player)
	end
end
Hold(1)
for _, Case in CASES do
	local Part, Post, Weld = Case.Part, Instance.new("Part"), Instance.new("Weld")
	Post.Size, Post.CanCollide, Post.Anchored, Post.CFrame, Post.Parent = V(1, 1, 1), false, true, Part.CFrame, workspace
	Weld.Part0, Weld.Part1 = Post, Part
	Hold(0.05)
	local Give, Take, Free = Case.When[1], Case.When[2], Case.When[3]
	local Before, OtherBefore = Owner(Part), Owner(Case.Other)
	local Calls, Frames = {}, {}
	for Frame = 1, Case.Frames or 5 do Frames[Frame] = {} end
	local Link
	if Case.Kind == "linked" then
		Link = Instance.new("Weld")
		Link.C0, Link.Part0, Link.Part1 = Part.CFrame:ToObjectSpace(Case.Bigger.CFrame), Part, Case.Bigger
	end
	local function Call(When)
		if Case.Call == When then
			Case.Other:SetNetworkOwner(nil)
			table.insert(Calls, `call {Owner(Part)}`)
		end
	end
	for Step = 1, #Frames * 4 do
		RunService[FRAME[(Step - 1) % 4 + 1]]:Wait()
		if Step == Give or Step == Case.Again then
			Part:SetNetworkOwner(Player)
			table.insert(Calls, `given {Owner(Part)}`)
			if Case.Kind == "and automatic" or Step == Case.Again then
				Part:SetNetworkOwnershipAuto()
				table.insert(Calls, `automatic {Owner(Part)}`)
			end
		end
		if Step == Take then
			Call("a call before the hold")
			if Case.Way == "Anchored" then Part.Anchored = true else Weld.Parent = Post end
			table.insert(Calls, `held {Owner(Part)}`)
			Call("a call while held")
		end
		if Link and Step == Free then
			Link.Parent = Part
			table.insert(Calls, `linked {Owner(Part)}`)
		end
		if Step == Free then
			if Case.Way == "Anchored" then Part.Anchored = false elseif Case.Way == "Weld" then Weld.Parent = nil end
			if Take > 0 then table.insert(Calls, `let go {Owner(Part)}`) end
			Call("a call after")
			if Case.Kind == "automatic after" then
				Part:SetNetworkOwnershipAuto()
				table.insert(Calls, `automatic {Owner(Part)}`)
			end
			if Case.Kind == "to the server after" then
				Part:SetNetworkOwner(nil)
				table.insert(Calls, `to the server {Owner(Part)}`)
			end
		end
		if Link and Step == 4 then
			Call("a call while linked")
			Link:Destroy()
			table.insert(Calls, `unlinked {Owner(Part)}`)
		end
		if Case.Kind == "twice" and Step == 4 then
			if Case.Way == "Anchored" then
				Part.Anchored = true
				Part.Anchored = false
			else
				Weld.Parent = Post
				Weld.Parent = nil
			end
			table.insert(Calls, `held and let go {Owner(Part)}`)
		end
		if Step >= math.max(Give, Take) then table.insert(Frames[(Step - 1) // 4 + 1], Owner(Part)) end
	end
	Weld:Destroy()
	Post:Destroy()
	local function Name(Step)
		return FRAME[(Step - 1) % 4 + 1] .. (if Step > 4 then " of the next frame" else "")
	end
	local What = {}
	if Case.Kind == "near" then table.insert(What, "beside the player") end
	if Case.Kind == "near, the server's" then table.insert(What, "beside the player, the server's before") end
	if Case.Kind == "linked" and Give == 0 then table.insert(What, "given a second before") end
	if Give > 0 then table.insert(What, `given {if Case.Kind == "and automatic" then "and automatic " else ""}in {Name(Give)}`) end
	if Take > 0 then
		table.insert(What, `held {if Link then "and linked " else ""}in {Name(Take)}`)
		table.insert(What, `let go in {Name(Free)}`)
	end
	if Case.Again then table.insert(What, `given and automatic in {Name(Case.Again)}`) end
	if Link then table.insert(What, `{if Take == 0 then `linked in {Name(Free)}, ` else ""}unlinked in Heartbeat`) end
	if Case.Kind == "twice" then table.insert(What, "held and let go once more in Heartbeat") end
	if Case.Kind == "automatic after" then table.insert(What, "then automatic") end
	if Case.Kind == "to the server after" then table.insert(What, "then the server's") end
	local Said = {}
	for _, Frame in Frames do table.insert(Said, table.concat(Frame, " ")) end
	if Case.Frames then
		-- (how many reads in a row say the same)
		local Row, Count = nil, 0
		Said = {}
		for _, Frame in Frames do
			for _, Who in Frame do
				if Who ~= Row then
					if Row then table.insert(Said, `{Row} {Count}`) end
					Row, Count = Who, 0
				end
				Count += 1
			end
		end
		table.insert(Said, `{Row} {Count}`)
	end
	print(`{Case.Way}, {table.concat(What, ", ")}, {Case.Call}: before {Before}; {table.concat(Calls, ", ")}; frames {table.concat(Said, " | ")}; the other part {OtherBefore}, then {Owner(Case.Other)}`)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
