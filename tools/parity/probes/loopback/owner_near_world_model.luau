-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A player's character goes into a WorldModel in the Workspace and back, loose and anchored, and is moved to another of three places far
-- apart there. Whose new loose parts of the Workspace are 3 s after each step, one 14 studs from each place, and whose the character is:
-- the one beside the character is its player's in the WorldModel too
-- members: BasePart:GetNetworkOwner, BasePart.Anchored
--- server
local Players, Heartbeat = game:GetService("Players"), game:GetService("RunService").Heartbeat
local V = Vector3.new
local PLACES = { 0, 3000, 6000 }
Players.CharacterAutoLoads = false
local Player = P.player()
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local function Owner(Part)
	local Ok, Who = pcall(Part.GetNetworkOwner, Part)
	return if not Ok then "none" elseif Who == Player then "player" elseif Who == nil then "server" else "other"
end
for _, X in PLACES do
	local Floor = Instance.new("Part")
	Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(60, 1, 60), V(X, -0.5, 0), workspace
end
local Spawn, World = Instance.new("SpawnLocation"), Instance.new("WorldModel")
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
World.Parent = workspace
P.meet("ready")
Player:LoadCharacter()
Hold(2)
local Character = Player.Character
local Root = Character.HumanoidRootPart
local Height = Root.Position.Y
local function Into(Parent)
	return function()
		Character.Parent = Parent
	end
end
local function To(Place)
	return function()
		Character:PivotTo(CFrame.new(PLACES[Place], Height, 0))
	end
end
for _, Step in {
	{ "loose in the Workspace", function() end },
	{ "into the WorldModel", Into(World) },
	{ "moved to the second place", To(2) },
	{ "back into the Workspace", Into(workspace) },
	{ "anchored", function()
		Root.Anchored = true
	end },
	{ "into the WorldModel", Into(World) },
	{ "moved to the third place", To(3) },
	{ "back into the Workspace", Into(workspace) },
	{ "let go", function()
		Root.Anchored = false
	end },
} do
	Step[2]()
	local Parts, Owners = {}, {}
	for Place, X in PLACES do
		local Part = Instance.new("Part")
		Part.Size, Part.Position, Part.Parent = V(2, 2, 2), V(X + 14, 1, 0), workspace
		Parts[Place] = Part
	end
	Hold(3)
	for Place, Part in Parts do
		Owners[Place] = Owner(Part)
		Part:Destroy()
	end
	print(`{Step[1]}: the parts {table.concat(Owners, ", ")}, the character {Owner(Root)}`)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
