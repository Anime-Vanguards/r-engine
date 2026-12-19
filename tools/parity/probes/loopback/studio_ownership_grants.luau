-- parity: loopback physics=on seconds=60
-- When a server script's ownership calls show in GetNetworkOwner and in the server's GetNumAwakeParts (no expected file:
-- Studio records it; the reference gives the calls, not when they take effect). No character (CharacterAutoLoads off), Gravity
-- 0, one free part far from the spawn, moving at 4 studs/s so it stays awake. Each step: the owner, GetNetworkOwnershipAuto and
-- the server's awake parts less those before the part existed, read in the call's own frame and again half a second of game
-- time later (summed Heartbeat steps; no line counts frames). The owner prints as "server" or "player1".
-- members: BasePart:SetNetworkOwner, BasePart:GetNetworkOwner, BasePart:SetNetworkOwnershipAuto, BasePart:GetNetworkOwnershipAuto
-- members: Workspace:GetNumAwakeParts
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
P.meet("ready")
workspace.Gravity = 0
local function Owner(Part)
	local Who = Part:GetNetworkOwner()
	return if Who == nil then "server" elseif Who == Player then "player1" else "another"
end
local Before = workspace:GetNumAwakeParts()
local function Awake()
	return workspace:GetNumAwakeParts() - Before
end
local Part = Instance.new("Part")
Part.Name = "OwnershipGrants"
Part.Size = Vector3.new(2, 2, 2)
Part.Position = Vector3.new(4000, 500, 0)
Part.Parent = workspace
Part.AssemblyLinearVelocity = Vector3.new(4, 0, 0)
local function Hold(Seconds)
	local Stop = Now() + Seconds
	while Now() < Stop do
		Step()
	end
end
local function Report(Label)
	local Line = { Label, "owner " .. Owner(Part), "auto " .. tostring(Part:GetNetworkOwnershipAuto()), "awake now " .. Awake() }
	Hold(0.5)
	table.insert(Line, "half a second later: owner " .. Owner(Part) .. ", awake " .. Awake())
	print(table.concat(Line, ", "))
end
Report("made")
Hold(0.2)
Part:SetNetworkOwner(Player)
Report("SetNetworkOwner(player)")
Hold(0.2)
Part:SetNetworkOwner(nil)
Report("SetNetworkOwner(nil)")
Hold(0.2)
Part:SetNetworkOwner(Player)
Hold(0.2)
Part:SetNetworkOwnershipAuto()
Report("SetNetworkOwnershipAuto from player1, no character")
-- (with no character, automatic ownership has no player to give it to: is it still the server's two seconds on?)
Hold(2)
print("auto, no character, two seconds on: owner " .. Owner(Part))
Part:Destroy()
workspace.Gravity = 196.2
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
