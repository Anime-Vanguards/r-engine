-- parity: loopback physics=on seconds=90
-- parity-page: networking group="Replication"
-- A character that hung on another part and that the server anchors itself, lets go of and gives a CFrame in one frame, in each order.
-- The player's client takes the CFrame only where it was written after the character was let go and before it was anchored. Otherwise its
-- copy stays where it held it, the server's stands where it was written, and that one comes back to the client's once the character is
-- loose again. Where the client never got the part it hung on (one in a server's Camera), only a CFrame written before both is lost. An
-- NPC and a part take it in every order. Each line has how far the CFrame of 10 studs moved the copy after 0.3 s and after 0.5 s, and
-- 0.4 s after the body is loose.
-- members: BasePart.CFrame, BasePart.Anchored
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
	"anchored, let go, CFrame",
	"anchored, CFrame, let go",
	"CFrame, anchored, let go",
	"CFrame, let go, anchored",
}
local BODIES = {
	"character on an anchored part",
	"character on a loose part",
	"character on a seat",
	"character on an anchored part, weld off",
	"character on an anchored part in a Camera",
	"NPC on an anchored part",
	"part on an anchored part",
	"the player's part on an anchored part",
}
local CASES = {}
for _, Body in BODIES do
	for _, Order in ORDERS do
		table.insert(CASES, { Body, Order })
	end
end
table.insert(CASES, { BODIES[1], "anchored, CFrame" })
table.insert(CASES, { BODIES[1], "CFrame, anchored" })
table.insert(CASES, { BODIES[1], "let go, taken, CFrame, anchored" })
table.insert(CASES, { BODIES[1], "let go, taken, anchored, CFrame" })
table.insert(CASES, { BODIES[1], "let go, CFrame, anchored, CFrame" })
table.insert(CASES, { BODIES[1], "let go, PivotTo, anchored" })
local function Moved(Root, From)
	return math.round(Root.Position.Z - From)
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
local Npc, Part = Character:Clone(), Instance.new("Part")
for _, Script in Npc:GetDescendants() do
	if Script:IsA("LuaSourceContainer") then
		Script:Destroy()
	end
end
Npc.Name, Part.Name, Part.Size, Part.Position, Part.Parent = "Npc", "Loose", V(2, 2, 2), V(-12, 1, -130), workspace
Npc:PivotTo(Character:GetPivot() + V(12, 0, 20))
Npc.Parent = workspace
-- (both are the player's by then)
Hold(1)
P.meet("made")
for Index, Case in CASES do
	local Body = Case[1]
	local Root = if Body:find("^NPC") then Npc.HumanoidRootPart elseif Body:find("^character") then Character.HumanoidRootPart else Part
	if Body:find("^the player's") then
		Root:SetNetworkOwner(Player)
		Hold(0.2)
	end
	local Loose, Seat = Body:find("loose") ~= nil, Body:find("seat") ~= nil
	local Box, Other, Weld = Instance.new(if Body:find("Camera") then "Camera" else "Folder"), Instance.new(if Seat then "Seat" else "Part"), Instance.new("Weld")
	Other.Size, Other.CanCollide, Other.Anchored, Other.RootPriority = V(1, 1, 1), false, not Loose, if Loose then 100 else 0
	Other.CFrame = Root.CFrame - V(0, if Seat then 2 else 0, 0)
	if Seat then
		Other.Parent, Box.Parent = Box, workspace
		Other:Sit(Character.Humanoid)
		Weld = Other:WaitForChild("SeatWeld")
	else
		Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Root, Box, Box, workspace
	end
	Hold(0.4)
	P.meet("held " .. Index)
	P.meet("read " .. Index)
	Heartbeat:Wait()
	local From = Root.Position.Z
	for _, Act in Case[2]:split(", ") do
		if Act == "anchored" then
			Root.Anchored = true
		elseif Act == "CFrame" then
			Root.CFrame += V(0, 0, 10)
		elseif Act == "PivotTo" then
			Character:PivotTo(Character:GetPivot() + V(0, 0, 10))
		elseif Act == "taken" then
			Root:SetNetworkOwner(nil)
		elseif Body:find("weld off") then
			Weld.Enabled = false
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
	print(`{Body}, {Case[2]}: {First}, {Second}, loose {Moved(Root, From)}`)
	P.meet("loose " .. Index)
	if Root:CanSetNetworkOwnership() then
		Root:SetNetworkOwnershipAuto()
	end
	Hold(0.1)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("made")
local Character = game:GetService("Players").LocalPlayer.Character
local Npc, Part = workspace:WaitForChild("Npc"), workspace:WaitForChild("Loose")
for Index, Case in CASES do
	local Body = Case[1]
	local Root = if Body:find("^NPC") then Npc:WaitForChild("HumanoidRootPart") elseif Body:find("^character") then Character:WaitForChild("HumanoidRootPart") else Part
	P.meet("held " .. Index)
	local From = Root.Position.Z
	P.meet("read " .. Index)
	P.meet("seen " .. Index)
	local First = Moved(Root, From)
	P.meet("again " .. Index)
	local Second = Moved(Root, From)
	P.meet("loose " .. Index)
	print(`{Body}, {Case[2]}: {First}, {Second}, loose {Moved(Root, From)}`)
end
P.meet("end")
