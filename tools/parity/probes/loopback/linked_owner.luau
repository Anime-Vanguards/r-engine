-- parity: loopback physics=on seconds=45
-- parity-page: networking group="Replication"
-- Whose two loose parts of unequal size are that a script gives to the player or to the server, or the bigger one to nobody, while they are
-- welded together and once they are apart again: 400 studs from the player's character and beside it. Linked and unlinked in one Heartbeat;
-- with an owner set for the bigger one in between, in that Heartbeat or with three frames before it and after it, also with a welded model
-- of 30 parts coming into the Workspace somewhere else before they come apart. Each is read as its owner and whether a script set it
-- (GetNetworkOwnershipAuto), smaller / bigger: before, after each step, at the next Heartbeat and at the fifteenth. Last, a part a script
-- gave to the player is anchored while a hinge joins it to another loose one, the hinge is switched off or destroyed, and the part is let go
-- of in the next frame, with SetNetworkOwner for a part elsewhere in between or without.
-- members: BasePart:GetNetworkOwner, BasePart:GetNetworkOwnershipAuto, BasePart:SetNetworkOwner, BasePart:SetNetworkOwnershipAuto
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
local function Frames(Count)
	for _ = 1, Count do Heartbeat:Wait() end
end
local function Block(Size, Position)
	local Part = Instance.new("Part")
	Part.Size, Part.Position, Part.Parent = V(Size, Size, Size), Position + V(0, Size / 2, 0), workspace
	return Part
end
local function Give(Part, Whose)
	if Whose == "automatic" then Part:SetNetworkOwnershipAuto() else Part:SetNetworkOwner(if Whose == "player" then Player else nil) end
end
local function Read(Part)
	return `{if Part:GetNetworkOwner() == Player then "player" else "server"}{if Part:GetNetworkOwnershipAuto() then " automatic" else ""}`
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(1.5)
local CASES = {}
for _, Part in { "player", "server" } do
	for _, Bigger in { "player", "server", "automatic" } do
		table.insert(CASES, { Part, Bigger })
	end
end
for _, Set in { "player", "server", "automatic" } do
	for _, Wait in { 0, 3 } do
		table.insert(CASES, { "player", "player", Set = Set, Wait = Wait })
	end
end
table.insert(CASES, { "player", "player", Set = "server", Wait = 0, Model = true })
-- (400 studs away first: how far automatic ownership reaches grows with time)
for _, At in { "far", "near" } do
	for Index, Case in CASES do
		local Place = if At == "far" then V(400, 0, Index * 8 - 50) else V(9, 0, 0)
		local Part, Bigger = Block(2, Place), Block(4, Place + V(4, 0, 0))
		local Model, Last = Instance.new("Model"), nil
		for Each = 1, 30 do
			local Next = Instance.new("Part")
			Next.Position, Next.Parent = V(-300, 0.5, Each * 4), Model
			if Last then
				local Weld = Instance.new("WeldConstraint")
				Weld.Part0, Weld.Part1, Weld.Parent = Last, Next, Next
			end
			Last = Next
		end
		Give(Part, Case[1])
		if Case[2] ~= "automatic" then Give(Bigger, Case[2]) end
		Hold(0.5)
		local Said = {}
		local function Say(What)
			table.insert(Said, `{What} {Read(Part)} / {Read(Bigger)}`)
		end
		Say("before")
		local Link = Instance.new("WeldConstraint")
		Link.Part0, Link.Part1, Link.Parent = Part, Bigger, Part
		Say("linked")
		if Case.Set then
			Frames(Case.Wait)
			Give(Bigger, Case.Set)
			Say("set")
			Frames(Case.Wait)
		end
		if Case.Model then Model.Parent = workspace end
		Link:Destroy()
		Say("apart")
		Frames(1)
		Say("a frame later")
		Frames(14)
		Say("15 later")
		print(`{At}, {Case[1]} and {Case[2]}{if Case.Set then `, {Case.Set} set while linked{if Case.Wait > 0 then ", frames between" else ""}` else ""}{if Case.Model then ", another model comes" else ""}: {table.concat(Said, "; ")}`)
		Part:Destroy()
		Bigger:Destroy()
		Model:Destroy()
	end
	if At == "near" then break end
	for _, Off in { "switched off", "destroyed" } do
		for _, Call in { false, true } do
			local Part, Beside, Other = Block(2, V(400, 0, 80)), Block(2, V(405, 0, 80)), Block(1, V(400, 0, 100))
			local A, B, Hinge = Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("HingeConstraint")
			A.Position, B.Position, A.Parent, B.Parent = V(2.5, 0, 0), V(-2.5, 0, 0), Part, Beside
			Hinge.Attachment0, Hinge.Attachment1, Hinge.Parent = A, B, Part
			Hold(0.3)
			Part:SetNetworkOwner(Player)
			Hold(0.3)
			Part.Anchored = true
			Frames(5)
			if Off == "destroyed" then Hinge:Destroy() else Hinge.Enabled = false end
			if Call then Other:SetNetworkOwner(Player) end
			RunService.PreAnimation:Wait()
			Part.Anchored = false
			Frames(4)
			print(`held, its hinge {Off}, let go{if Call then ", a call about another part" else ""}: 4 frames on {Read(Part)}`)
			Part:Destroy()
			Beside:Destroy()
			Other:Destroy()
		end
	end
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
