-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A body the server anchors stays its owner's: its player's client goes on simulating the copy it has as long as that copy is
-- loose there. Three ways to hold one still: its own Anchored, a weld to an anchored part in a Folder, which the client gets,
-- and the same in a Camera the server made, whose descendants no client gets. First the player's character, with a loose part
-- beside it: whether the client walks it, whether the server's copy goes along or its Humanoid hears of the walk, who has the
-- part meanwhile, where a CFrame the server writes arrives, whose the character is in the frame it is loose again, the server's
-- copy once the client walks on, and a CFrame written in the frame it is loose again. Then parts, held in the frame they are
-- given to the player (or the server), 400 studs away and near the character, where they were the player's before: whether the
-- client's velocity write moves its copy, and whose each is in the frame it is loose again and 0.3 s later, also after a server's
-- write; of the near ones it was given also whether the server had them in between. Last a part held by the Camera that the client
-- throws at one of its loose parts, given to it before or after, and at an anchored one: whether the server hears that they touch.
-- members: BasePart.Anchored, BasePart:SetNetworkOwner, BasePart:GetNetworkOwner, BasePart:GetNetworkOwnershipAuto
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local WAYS = { "Anchored", "Folder", "Camera" }
-- { how it is held, who it is given to, whether the server writes its CFrame before it is loose, whether it is near }
local PARTS = {}
for _, Way in WAYS do
	table.insert(PARTS, { Way, "player", false })
	table.insert(PARTS, { Way, "player", true })
	table.insert(PARTS, { Way, "server", false })
	table.insert(PARTS, { Way, "player", false, true })
	table.insert(PARTS, { Way, "server", false, true })
end
local OTHERS = { "loose, given last", "loose, given first", "anchored" }
local function Title(Case)
	return `{if Case[4] then "near part" else "part"}, {Case[1]}, the {Case[2]}'s{if Case[3] then ", written" else ""}`
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local function Owner(Part)
	local Ok, Who = pcall(Part.GetNetworkOwner, Part)
	if not Ok then
		return "none"
	end
	return (if Who == Player then "player" elseif Who == nil then "server" else "other") .. (if Part:GetNetworkOwnershipAuto() then " (automatic)" else "")
end
-- Holds Part still, and returns what lets it go
local function Still(Part, Way)
	if Way == "Anchored" then
		Part.Anchored = true
		return function()
			Part.Anchored = false
		end
	end
	local Box, Other, Weld = Instance.new(Way), Instance.new("Part"), Instance.new("Weld")
	Box.Name, Other.Name, Other.Size, Other.CanCollide, Other.Anchored, Other.CFrame = "Box", "Other", V(1, 1, 1), false, true, Part.CFrame
	Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Part, Box, Box, Part
	return function()
		Box:Destroy()
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
for _, Way in WAYS do
	Player:LoadCharacter()
	local Root = Player.Character:WaitForChild("HumanoidRootPart")
	local Near = Instance.new("Part")
	Near.Name, Near.Size, Near.Position, Near.Parent = "Near", V(2, 2, 2), V(0, 1, -8), workspace
	P.meet("loaded " .. Way)
	-- (standing on the client, and the part beside it the player's)
	Hold(1.5)
	while Owner(Near) ~= "player (automatic)" or Owner(Root) ~= "player (automatic)" do
		Heartbeat:Wait()
	end
	local From = Root.Position
	local Free = Still(Root, Way)
	local Humanoid, Heard = Player.Character.Humanoid, false
	local Listen = Heartbeat:Connect(function()
		Heard = Heard or Humanoid.MoveDirection.X > 0.9
	end)
	P.meet("held " .. Way)
	P.meet("walked " .. Way)
	Listen:Disconnect()
	print(`character, {Way}: the server's copy moved {(Root.Position - From).Magnitude > 1}, its Humanoid hears of the walk {Heard}, owner {Owner(Root)}, the part beside it {Owner(Near)}`)
	Root.CFrame += V(0, 0, 20)
	Hold(0.3)
	P.meet("written " .. Way)
	P.meet("seen " .. Way)
	Free()
	local Line = Owner(Root)
	Hold(0.3)
	print(`character, {Way}: loose {Line}, then {Owner(Root)}, written {Root.Position.Z - From.Z > 10}`)
	P.meet("loose " .. Way)
	P.meet("done " .. Way)
	Hold(0.3)
	print(`character, {Way}: walked on, x over 6 {Root.Position.X - From.X > 6}, written {Root.Position.Z - From.Z > 10}`)
	Free = Still(Root, Way)
	Hold(0.5)
	From = Root.Position
	P.meet("again " .. Way)
	Free()
	Root.CFrame += V(0, 0, 20)
	Hold(0.5)
	print(`character, {Way}: teleported as it is loose, {Owner(Root)}, there {Root.Position.Z - From.Z > 10}`)
	P.meet("teleported " .. Way)
	P.meet("next " .. Way)
	Near:Destroy()
end
local Parts, Free, Lines, Left = {}, {}, {}, {}
for Index, Case in PARTS do
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.Position, Part.Parent = "Part" .. Index, V(2, 2, 2), V(if Case[4] then -8 else 400, 1, Index * 6 - 40), workspace
	Parts[Index] = Part
end
-- (the server has stepped them, they lie still, and the near ones are the player's)
Hold(1)
for Index, Case in PARTS do
	while Case[4] and Owner(Parts[Index]) ~= "player (automatic)" do
		Heartbeat:Wait()
	end
end
for Index, Case in PARTS do
	Parts[Index]:SetNetworkOwner(if Case[2] == "player" then Player else nil)
	Free[Index] = Still(Parts[Index], Case[1])
end
Hold(0.5)
P.meet("parts held")
P.meet("parts pushed")
for Index, Case in PARTS do
	if Case[3] then
		Parts[Index].CFrame += V(0, 0, 1)
	end
	Free[Index]()
	Lines[Index] = `{Title(Case)}: loose {Owner(Parts[Index])}`
end
local Time, Owners = 0, {}
while Time < 0.3 do
	Time += Heartbeat:Wait()
	for Index in PARTS do
		Owners[Index] = Owner(Parts[Index])
		Left[Index] = Left[Index] or Owners[Index] ~= "player (automatic)"
	end
end
for Index, Case in PARTS do
	Parts[Index]:Destroy()
	print(`{Lines[Index]}, {if Case[4] and Case[2] == "player" then `the server's in between {Left[Index]}, ` else ""}then {Owners[Index]}`)
end
local Heard = {}
for Index, Other in OTHERS do
	local Thrown, Target = Instance.new("Part"), Instance.new("Part")
	Thrown.Name, Thrown.Size, Thrown.Position, Thrown.Parent = "Thrown" .. Index, V(2, 2, 2), V(-20, 1, Index * 12 - 24), workspace
	Target.Name, Target.Size, Target.Position, Target.Anchored, Target.Parent = "Target" .. Index, V(2, 4, 4), V(-14, 2, Index * 12 - 24), Other == "anchored", workspace
	Target.Touched:Connect(function(Hit)
		Heard[Index] = Heard[Index] or Hit == Thrown
	end)
	if Other == "loose, given first" then
		Target:SetNetworkOwner(Player)
	end
	Hold(0.1)
	Thrown:SetNetworkOwner(Player)
	Hold(0.1)
	if Other == "loose, given last" then
		Target:SetNetworkOwner(Player)
	end
	Hold(0.3)
	Still(Thrown, "Camera")
end
Hold(0.3)
P.meet("throw")
P.meet("thrown")
Hold(0.3)
for Index, Other in OTHERS do
	print(`thrown at one {Other}: the server hears a touch {Heard[Index] == true}`)
end
P.meet("end")
--- client
local Player = P.player()
local PreAnimation = game:GetService("RunService").PreAnimation
local function Walk(Seconds)
	local Time = 0
	while Time < Seconds do
		-- (after PreRender, where the player's own control script says to stand still)
		Time += PreAnimation:Wait()
		Player:Move(V(1, 0, 0), false)
	end
	Player:Move(Vector3.zero, false)
	Hold(0.3)
end
P.meet("ready")
for _, Way in WAYS do
	P.meet("loaded " .. Way)
	P.meet("held " .. Way)
	-- (what holds it still has arrived)
	Hold(0.3)
	local Root = Player.Character:WaitForChild("HumanoidRootPart")
	local From = Root.Position
	Walk(0.6)
	print(`character, {Way}: the client's copy walked {Root.Position.X - From.X > 4}, grounded {Root:IsGrounded()}`)
	P.meet("walked " .. Way)
	P.meet("written " .. Way)
	print(`character, {Way}: the server's CFrame arrived {Root.Position.Z - From.Z > 10}`)
	P.meet("seen " .. Way)
	P.meet("loose " .. Way)
	From = Root.Position
	Walk(0.6)
	print(`character, {Way}: walked on {Root.Position.X - From.X > 4}`)
	P.meet("done " .. Way)
	From = Root.Position
	P.meet("again " .. Way)
	P.meet("teleported " .. Way)
	print(`character, {Way}: teleported as it is loose, there {Root.Position.Z - From.Z > 10}`)
	P.meet("next " .. Way)
end
P.meet("parts held")
local Parts = {}
for Index in PARTS do
	Parts[Index] = workspace:WaitForChild("Part" .. Index)
	Parts[Index].AssemblyLinearVelocity = V(0, 30, 0)
end
Hold(0.15)
for Index, Case in PARTS do
	print(`{Title(Case)}: the client's push lifts its copy {Parts[Index].Position.Y > 1.5}`)
end
Hold(0.6)
P.meet("parts pushed")
P.meet("throw")
local Met = {}
for Index in OTHERS do
	local Thrown = workspace:WaitForChild("Thrown" .. Index)
	workspace:WaitForChild("Target" .. Index).Touched:Connect(function(Hit)
		Met[Index] = Met[Index] or Hit == Thrown
	end)
	Thrown.AssemblyLinearVelocity = V(60, 10, 0)
end
Hold(0.7)
for Index, Other in OTHERS do
	print(`thrown at one {Other}: the client's copies touch {Met[Index] == true}`)
end
P.meet("thrown")
P.meet("end")
