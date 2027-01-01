-- parity: loopback physics=on seconds=90
-- parity-page: networking group="Replication"
-- Whose LocalPlayer.Character decides which body's CFrame a player's client leaves out as a script of the server lets go of that body and
-- moves it by 10 studs in one frame: the client writes the property itself, with an NPC of the server's or with nil, before the server
-- lets go. The player's character and the NPC hang on an anchored part, and the server anchors the body itself in that frame, or doesn't.
-- Each line has what the property says on that side as the body still hangs, how far the CFrame moved the side's copy after 0.3 s and
-- after 0.5 s, and 0.4 s after the body is loose.
-- members: Player.Character, BasePart.CFrame, BasePart.Anchored
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local ORDERS = {
	"let go, anchored, CFrame",
	"let go, CFrame, anchored",
	"CFrame, let go, anchored",
	"let go, CFrame",
}
local CASES = {}
for _, Body in { "character", "NPC" } do
	for _, Written in { "not written", "the NPC", "nil" } do
		for _, Order in ORDERS do
			table.insert(CASES, { Body, Written, Order })
		end
	end
end
-- (without the sign of a zero)
local function Moved(Root, From)
	return math.round(Root.Position.Z - From) + 0
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, -150), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(1)
local Character = Player.Character
Character.Archivable = true
local Npc = Character:Clone()
for _, Script in Npc:GetDescendants() do
	if Script:IsA("LuaSourceContainer") then
		Script:Destroy()
	end
end
Npc.Name = "Npc"
Npc:PivotTo(Character:GetPivot() + V(12, 0, 20))
Npc.Parent = workspace
-- (it is the player's by then)
Hold(1)
P.meet("made")
for Index, Case in CASES do
	local Root = (if Case[1] == "NPC" then Npc else Character).HumanoidRootPart
	local Box, Other, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
	Other.Size, Other.CanCollide, Other.Anchored, Other.CFrame = V(1, 1, 1), false, true, Root.CFrame
	Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Root, Box, Box, workspace
	Hold(0.4)
	P.meet("held " .. Index)
	P.meet("read " .. Index)
	Heartbeat:Wait()
	local From, Says = Root.Position.Z, if Player.Character == Character then "the character" else "another"
	for _, Act in Case[3]:split(", ") do
		if Act == "anchored" then
			Root.Anchored = true
		elseif Act == "CFrame" then
			Root.CFrame += V(0, 0, 10)
		else
			Weld:Destroy()
		end
	end
	Hold(0.3)
	local First = Moved(Root, From)
	P.meet("seen " .. Index)
	Hold(0.2)
	local Second = Moved(Root, From)
	P.meet("again " .. Index)
	Root.Anchored = false
	Box:Destroy()
	Hold(0.4)
	print(`{Case[1]}, written on the client: {Case[2]} (here it is {Says}), {Case[3]}: {First}, {Second}, loose {Moved(Root, From)}`)
	P.meet("loose " .. Index)
	Hold(0.2)
end
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
P.meet("made")
local Character, Npc = Player.Character, workspace:WaitForChild("Npc")
for Index, Case in CASES do
	local Root = (if Case[1] == "NPC" then Npc else Character):WaitForChild("HumanoidRootPart")
	if Case[2] == "the NPC" then
		Player.Character = Npc
	elseif Case[2] == "nil" then
		Player.Character = nil
	end
	P.meet("held " .. Index)
	Hold(0.1)
	local From, Now = Root.Position.Z, Player.Character
	P.meet("read " .. Index)
	P.meet("seen " .. Index)
	local First = Moved(Root, From)
	P.meet("again " .. Index)
	local Second = Moved(Root, From)
	P.meet("loose " .. Index)
	print(
		`{Case[1]}, written on the client: {Case[2]} (here it is {if Now == Character then "the character" elseif Now == Npc then "the NPC" elseif Now then "another" else "nil"}), {Case[3]}: `
			.. `{First}, {Second}, loose {Moved(Root, From)}`
	)
	Player.Character = Character
end
P.meet("end")
