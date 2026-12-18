-- parity: loopback physics=on seconds=150
-- Automatic ownership with a character (no expected file: Studio records it; physics/network-ownership says only that parts
-- close to a player's character are more likely to become the player's). The server loads the character on a 512-stud floor
-- (CharacterAutoLoads off until then). Read with GetNetworkOwner on the server, the owner printed as "server" or "player1":
-- - the character's root when LoadCharacter returns, and whether it is the player's within half a second;
-- - eight free 2x1x2 parts made in one frame on the floor at 10 to 100 studs from the standing character, each in its own
--   direction: whether each is the player's within half a second and within ten seconds;
-- - a server write to one the player has: velocity, CFrame (a move of 0.5 stud) or Color, the owner in the write's own frame
--   and the game time until it is the player's again, to the nearest half second (within ten seconds);
-- - the character under SetNetworkOwner(nil): whether the client's Player:Move walks it on the server, and whether a client
--   velocity write of (0, 48, 24) reads back on the client and lifts it on the server; then the same write once automatic
--   ownership has given it back.
-- Times are game time (summed Heartbeat steps); no line counts frames. What varies between takes: how far automatic ownership
-- reaches, which grows while the player stays (the reference: proximity and the client's hardware).
-- members: BasePart:GetNetworkOwner, BasePart:SetNetworkOwner, BasePart:SetNetworkOwnershipAuto, Player:Move
--- server
local Players = game:GetService("Players")
local Heartbeat = game:GetService("RunService").Heartbeat
-- (this side's own game time, summed from each Heartbeat's step: no clock of the other side, no frame count)
local Elapsed = 0
local function Step()
	Elapsed += Heartbeat:Wait()
end
local function Now()
	return Elapsed
end
Players.CharacterAutoLoads = false
local Player = P.player()
local function Owner(Part)
	local Who = Part:GetNetworkOwner()
	return if Who == nil then "server" elseif Who == Player then "player1" else "another"
end
-- (game seconds until `Check` holds, at most `Limit`, and whether it held)
local function Until(Check, Limit)
	local Start = Now()
	while not Check() and Now() - Start < Limit do
		Step()
	end
	return Now() - Start, Check()
end
local function Hold(Seconds)
	Until(function() return false end, Seconds)
end
local Floor = Instance.new("Part")
Floor.Name = "OwnershipFloor"
Floor.Anchored = true
Floor.Size = Vector3.new(512, 1, 512)
Floor.Position = Vector3.new(0, -0.5, 0)
Floor.Parent = workspace
P.meet("ready")
Player:LoadCharacter()
local Character = Player.Character
local Root = Character:WaitForChild("HumanoidRootPart")
print("root when LoadCharacter returns: owner " .. Owner(Root) .. ", auto " .. tostring(Root:GetNetworkOwnershipAuto()))
local Took, Done = Until(function() return Owner(Root) == "player1" end, 5)
print("root is the player's within half a second: " .. tostring(Done and Took < 0.5))
Until(function() return Root.Position.Y < 4 and Root.AssemblyLinearVelocity.Magnitude < 0.1 end, 10)
Hold(0.5)
P.meet("loaded")

local Centre = Root.Position
local Parts = {}
for Index, Distance in { 10, 15, 20, 25, 30, 40, 60, 100 } do
	local Angle = (Index - 1) * math.pi / 4
	local Made = Instance.new("Part")
	Made.Name = "Auto" .. Distance
	Made.Size = Vector3.new(2, 1, 2)
	Made.Position = Vector3.new(Centre.X + Distance * math.cos(Angle), 0.5, Centre.Z + Distance * math.sin(Angle))
	Made.Parent = workspace
	Parts[Index] = { Distance, Made, nil }
end
local Made = Now()
while Now() - Made < 10 do
	Step()
	for _, Entry in Parts do
		if Entry[3] == nil and Owner(Entry[2]) == "player1" then
			Entry[3] = Now() - Made
		end
	end
end
for _, Entry in Parts do
	print(string.format("part %d studs away: the player's within half a second %s, within ten seconds %s", Entry[1],
		tostring(Entry[3] ~= nil and Entry[3] < 0.5), tostring(Entry[3] ~= nil)))
end
P.meet("parts")

local function Write(Label, Entry, Change)
	if Owner(Entry[2]) ~= "player1" then
		print(Label .. ": the part was not the player's")
		return
	end
	Change(Entry[2])
	local Now = Owner(Entry[2])
	local Back, Held = Until(function() return Owner(Entry[2]) == "player1" end, 10)
	print(Label .. ": owner in the write's frame " .. Now .. ", the player's again " .. (if Held then "after about " .. (math.floor(Back * 2 + 0.5) / 2) .. " s" else "not within ten seconds"))
end
Write("server velocity write", Parts[1], function(Part) Part.AssemblyLinearVelocity = Vector3.new(0, 5, 0) end)
P.meet("velocity written")
Write("server CFrame write", Parts[2], function(Part) Part.CFrame = Part.CFrame + Vector3.new(0.5, 0, 0) end)
P.meet("cframe written")
Write("server Color write", Parts[3], function(Part) Part.Color = Color3.new(1, 0, 0) end)
for _, Entry in Parts do
	Entry[2]:Destroy()
end

Root:SetNetworkOwner(nil)
local Start = Root.Position
P.meet("move")
Hold(1)
local Moved = Root.Position - Start
print(string.format("server-owned character after the client's Move: moved along +X %s, speed about WalkSpeed %s",
	tostring(Moved.X > 4), tostring(math.abs(Root.AssemblyLinearVelocity.X - Character.Humanoid.WalkSpeed) < 1)))
P.meet("stop")
Hold(1)
P.meet("server-owned write")
local Highest = Root.Position.Y
Until(function() Highest = math.max(Highest, Root.Position.Y) return false end, 1.5)
print("server-owned character after the client's velocity write: above Y=8 on the server " .. tostring(Highest > 8))
Root:SetNetworkOwnershipAuto()
Took, Done = Until(function() return Owner(Root) == "player1" end, 5)
print("after SetNetworkOwnershipAuto the root is the player's: " .. tostring(Done))
P.meet("auto write")
Highest = Root.Position.Y
Until(function() Highest = math.max(Highest, Root.Position.Y) return false end, 1.5)
print("automatic character after the client's velocity write: above Y=8 on the server " .. tostring(Highest > 8))
P.meet("done")
Floor:Destroy()
--- client
local Heartbeat = game:GetService("RunService").Heartbeat
-- (this side's own game time, summed from each Heartbeat's step: no clock of the other side, no frame count)
local Elapsed = 0
local function Step()
	Elapsed += Heartbeat:Wait()
end
local function Now()
	return Elapsed
end
local Local = game:GetService("Players").LocalPlayer
P.meet("ready")
P.meet("loaded")
P.meet("parts")
P.meet("velocity written")
P.meet("cframe written")
P.meet("move")
Local:Move(Vector3.new(1, 0, 0), false)
P.meet("stop")
Local:Move(Vector3.zero, false)
P.meet("server-owned write")
local Root = Local.Character:WaitForChild("HumanoidRootPart")
local function Highest(Seconds)
	local Top, Start = Root.Position.Y, Now()
	while Now() - Start < Seconds do
		Step()
		Top = math.max(Top, Root.Position.Y)
	end
	return Top
end
Root.AssemblyLinearVelocity = Vector3.new(0, 48, 24)
local Same = Root.AssemblyLinearVelocity
Step()
local Next = Root.AssemblyLinearVelocity
print("client velocity write on a server-owned root reads back in its frame: " .. tostring(Same.Y == 48) .. ", a Heartbeat later: " .. tostring(Next.Y == 48))
print("server-owned character after its velocity write: above Y=8 on the client " .. tostring(Highest(1.5) > 8))
P.meet("auto write")
Root.AssemblyLinearVelocity = Vector3.new(0, 48, 24)
print("automatic character after its velocity write: above Y=8 on the client " .. tostring(Highest(1.5) > 8))
P.meet("done")
