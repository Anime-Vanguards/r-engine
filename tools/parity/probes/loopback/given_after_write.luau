-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A loose part near the player, the player's own by automatic ownership, that the server takes back with a velocity it writes. A moment
-- later the server gives it to the player, keeps it (SetNetworkOwner(nil)), gives it back to automatic ownership or does nothing, holds
-- it still for a while (its own Anchored, or a weld to an anchored part in a Folder) and lets it go, all within the three seconds the
-- write keeps an automatic part from the player: whose it is after the write, after the call, in the frame it is loose again, a moment
-- later and once those seconds are over.
-- members: BasePart:SetNetworkOwner, BasePart:SetNetworkOwnershipAuto, BasePart:GetNetworkOwner
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local CALLS = {
	{ "nothing", function() end },
	{ "given to the player", function(Part) Part:SetNetworkOwner(Player) end },
	{ "kept", function(Part) Part:SetNetworkOwner(nil) end },
	{ "automatic", function(Part) Part:SetNetworkOwnershipAuto() end },
	{ "kept, given to the player", function(Part)
		Part:SetNetworkOwner(nil)
		Part:SetNetworkOwner(Player)
	end },
	{ "given to the player, automatic", function(Part)
		Part:SetNetworkOwner(Player)
		Part:SetNetworkOwnershipAuto()
	end },
}
local function Owner(Part)
	return (if Part:GetNetworkOwner() == Player then "player" else "server") .. (if Part:GetNetworkOwnershipAuto() then " (automatic)" else "")
end
-- Holds Part still, and returns what lets it go
local function Still(Part, Way)
	if Way == "Anchored" then
		Part.Anchored = true
		return function()
			Part.Anchored = false
		end
	end
	local Box, Other, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
	Other.Size, Other.CanCollide, Other.Anchored, Other.CFrame = V(1, 1, 1), false, true, Part.CFrame
	Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Part, Box, Box, workspace
	return function()
		Box:Destroy()
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(3)
for _, Way in { "Anchored", "Folder" } do
	local Parts, Lines, Free = {}, {}, {}
	for Index in CALLS do
		local Part = Instance.new("Part")
		Part.Size, Part.Position, Part.Parent = V(2, 2, 2), V((Index - 3.5) * 3, 1, 6), workspace
		Parts[Index] = Part
	end
	Hold(2)
	for Index, Part in Parts do
		Lines[Index] = `{Way}, {CALLS[Index][1]}: {Owner(Part)}`
		Part.AssemblyLinearVelocity = V(0, 1, 0)
	end
	Hold(0.4)
	for Index, Part in Parts do
		Lines[Index] ..= `, written {Owner(Part)}`
		CALLS[Index][2](Part)
	end
	Hold(0.4)
	for Index, Part in Parts do
		Lines[Index] ..= `, after the call {Owner(Part)}`
		Free[Index] = Still(Part, Way)
	end
	Hold(0.4)
	for Index, Part in Parts do
		Free[Index]()
		Lines[Index] ..= `, loose {Owner(Part)}`
	end
	Hold(0.4)
	for Index, Part in Parts do
		Lines[Index] ..= `, then {Owner(Part)}`
	end
	Hold(4)
	for Index, Part in Parts do
		print(`{Lines[Index]}, at last {Owner(Part)}`)
		Part:Destroy()
	end
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
