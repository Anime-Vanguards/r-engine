-- parity: loopback physics=on clients=2 seconds=90
-- parity-page: networking group="Replication"
-- The first player's character held still by the server (its own Anchored, a weld to an anchored part in a Folder, the same in a server's
-- Camera, which no client gets), kept by that player, or given to the second one or to the server (SetNetworkOwner(nil)) a while before:
-- whether the server's Humanoid hears the first player's Move, whose copy walks on it, and whose the character is in the frame it is
-- loose again and a second later. Then the first player's character let go by an anchored part, given a CFrame and anchored in one
-- frame: how far each copy moved.
-- members: BasePart:SetNetworkOwner, BasePart:GetNetworkOwner, BasePart.Anchored, BasePart.CFrame, Player:Move
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local WAYS = { "Anchored", "Folder", "Camera" }
local CASES = {}
for _, Whose in { "first", "second", "server" } do
	for _, Way in WAYS do
		table.insert(CASES, { Whose, Way })
	end
end
local ORDERS = { "let go, CFrame", "let go, anchored, CFrame", "let go, CFrame, anchored" }
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Both = P.players()
local One, Two = Both[1], Both[2]
local function Owner(Part)
	local Ok, Who = pcall(Part.GetNetworkOwner, Part)
	if not Ok then
		return "none"
	end
	return (if Who == One then "first" elseif Who == Two then "second" else "server") .. (if Part:GetNetworkOwnershipAuto() then " (automatic)" else "")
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
	Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Part, Box, Box, workspace
	return function()
		Box:Destroy()
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
One:LoadCharacter()
Hold(1)
Two:LoadCharacter()
Hold(1)
Two.Character:PivotTo(CFrame.new(0, 3, 60))
-- (the windows run smoothly by then)
Hold(8)
local Character = One.Character
local Root, Humanoid = Character.HumanoidRootPart, Character.Humanoid
P.meet("made")
for Index, Case in CASES do
	Character:PivotTo(CFrame.new(0, 3, 0))
	Hold(1)
	if Case[1] ~= "first" then
		Root:SetNetworkOwner(if Case[1] == "second" then Two else nil)
	end
	Hold(1.5)
	local Given = Owner(Root)
	local Free = Still(Root, Case[2])
	Hold(0.5)
	local From, Heard = Root.Position, false
	local Listen = Heartbeat:Connect(function()
		Heard = Heard or Humanoid.MoveDirection.X > 0.9
	end)
	P.meet("held " .. Index)
	P.meet("walked " .. Index)
	Listen:Disconnect()
	local Moved = (Root.Position - From).Magnitude > 1
	Free()
	local Line = Owner(Root)
	Hold(1)
	print(`{Case[2]}, {Given}: the server's Humanoid hears the first player's walk {Heard}, its copy moved {Moved}, loose {Line}, then {Owner(Root)}`)
end
for Index, Order in ORDERS do
	Character:PivotTo(CFrame.new(0, 3, 0))
	Hold(1)
	local Box, Other, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
	Other.Size, Other.CanCollide, Other.Anchored, Other.CFrame = V(1, 1, 1), false, true, Root.CFrame
	Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Root, Box, Box, workspace
	Hold(1)
	P.meet("hung " .. Index)
	P.meet("read " .. Index)
	Heartbeat:Wait()
	local From = Root.Position.Z
	for _, Act in Order:split(", ") do
		if Act == "anchored" then
			Root.Anchored = true
		elseif Act == "CFrame" then
			Root.CFrame += V(0, 0, 10)
		else
			Weld:Destroy()
		end
	end
	Hold(1)
	print(`{Order}: moved {math.round(Root.Position.Z - From)}`)
	P.meet("seen " .. Index)
	Root.Anchored = false
	Box:Destroy()
	Hold(0.5)
end
P.meet("end")
--- client
local Players = P.players()
local Me, One = Players[P.client], Players[1]
local PreAnimation = game:GetService("RunService").PreAnimation
P.meet("ready")
P.meet("made")
local Root = One.Character:WaitForChild("HumanoidRootPart")
for Index, Case in CASES do
	P.meet("held " .. Index)
	local From, Time = Root.Position.X, 0
	while Time < 0.6 do
		-- (after PreRender, where the player's own control script says to stand still)
		Time += PreAnimation:Wait()
		if P.client == 1 then
			Me:Move(V(1, 0, 0), false)
		end
	end
	if P.client == 1 then
		Me:Move(Vector3.zero, false)
	end
	Hold(0.5)
	print(`{Case[2]}, the {Case[1]}'s: this copy walked {Root.Position.X - From > 4}`)
	P.meet("walked " .. Index)
end
for Index, Order in ORDERS do
	P.meet("hung " .. Index)
	local From = Root.Position.Z
	P.meet("read " .. Index)
	P.meet("seen " .. Index)
	print(`{Order}: moved {math.round(Root.Position.Z - From)}`)
end
P.meet("end")
