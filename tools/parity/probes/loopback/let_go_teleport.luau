-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A CFrame the server writes in the frame it lets go of a body that hung on another part. The player's own character doesn't take it
-- where that part was the root of the assembly, anchored or loose: its client goes on from where it held its copy, and the server's
-- copy comes back there. It arrives a frame later, where it was written before the weld went, where the body's root was its own all
-- along, where the server takes the character in that frame, and for an NPC or a part near the player, given to the player in that frame
-- too. A second line for each says whether the other part moved with it.
-- members: BasePart.CFrame, BasePart:SetNetworkOwner
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- { what the body hangs on, what the server does in the frame, the body where it isn't the character }
local CASES = {
	{ "anchored part", "weld destroyed, CFrame" },
	{ "anchored part", "weld destroyed, Position" },
	{ "anchored part", "weld destroyed, PivotTo" },
	{ "anchored part", "weld off, CFrame" },
	{ "anchored part", "part loose, CFrame" },
	{ "anchored part", "weld destroyed, a frame, CFrame" },
	{ "anchored part", "CFrame, weld destroyed" },
	{ "two welds to an anchored part", "one destroyed, CFrame" },
	{ "loose part, the root", "weld destroyed, CFrame" },
	{ "loose part, not the root", "weld destroyed, CFrame" },
	{ "seat", "weld destroyed, CFrame" },
	{ "nothing, anchored itself", "loose, CFrame" },
	{ "anchored part", "weld destroyed, CFrame", "NPC" },
	{ "anchored part", "weld destroyed, CFrame", "part" },
	{ "anchored part", "weld destroyed, given to the player, CFrame" },
	{ "anchored part", "weld destroyed, taken, CFrame" },
	{ "anchored part", "weld destroyed, CFrame, taken" },
	{ "loose part, the root", "weld destroyed, taken, CFrame" },
	{ "loose part, the root", "weld destroyed, CFrame, taken" },
	{ "anchored part", "weld destroyed, given to the player, CFrame", "NPC" },
	{ "anchored part", "weld destroyed, given to the player, CFrame", "part" },
}
local function Title(Case)
	return `{Case[3] or "character"} on {Case[1]}: {Case[2]}`
end
-- What this side sees of a case: Root since it was at From, and the part it hung on, if there is one, since that was at OtherFrom
local function Report(Case, Root, From, Other, OtherFrom)
	print(`{Title(Case)}: arrives {Root.Position.Z - From > 5}`)
	if Other then
		print(`{Title(Case)}: the other part moves {Other.Position.Z - OtherFrom > 5}`)
	end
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
	local On, What = Case[1], Case[2]
	local Root = if Case[3] == "NPC" then Npc.HumanoidRootPart elseif Case[3] then Part else Character.HumanoidRootPart
	local Box, Other, Weld = Instance.new("Folder"), Instance.new(if On == "seat" then "Seat" else "Part"), Instance.new("Weld")
	Other.Name, Other.Size, Other.CanCollide, Other.Anchored = "Other", V(1, 1, 1), false, not On:find("loose")
	Other.CFrame = Root.CFrame - V(0, if On == "seat" then 2 else 0, 0)
	Other.RootPriority = if On:find("not the root") then -100 elseif On:find("loose") then 100 else 0
	if On == "seat" then
		Other.Parent, Box.Parent = Box, workspace
		Other:Sit(Character.Humanoid)
		Weld = Other:WaitForChild("SeatWeld")
	elseif On:find("itself") then
		Root.Anchored = true
	else
		Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent = Other, Root, Box, Box
		if On:find("two") then
			Weld:Clone().Parent = Box
		end
		Box.Parent = workspace
	end
	Hold(0.4)
	P.meet("held " .. Index)
	P.meet("read " .. Index)
	Heartbeat:Wait()
	local From, OtherFrom = Root.Position.Z, Other.Position.Z
	local function Write()
		if What:find("PivotTo") then
			Character:PivotTo(Character:GetPivot() + V(0, 0, 10))
		elseif What:find("Position") then
			Root.Position += V(0, 0, 10)
		else
			Root.CFrame += V(0, 0, 10)
		end
	end
	if What:find("^CFrame") then
		Write()
		Weld:Destroy()
	else
		if What:find("^weld off") then
			Weld.Enabled = false
		elseif What:find("^part loose") then
			Other.Anchored = false
		elseif What:find("^loose") then
			Root.Anchored = false
		else
			Weld:Destroy()
		end
		if What:find("a frame") then
			Heartbeat:Wait()
		elseif What:find("given") then
			Root:SetNetworkOwner(Player)
		elseif What:find("taken, CFrame") then
			Root:SetNetworkOwner(nil)
		end
		Write()
		if What:find("CFrame, taken") then
			Root:SetNetworkOwner(nil)
		end
	end
	Hold(0.5)
	Report(Case, Root, From, if Other.Parent then Other else nil, OtherFrom)
	P.meet("seen " .. Index)
	if Root:CanSetNetworkOwnership() then
		Root:SetNetworkOwnershipAuto()
	end
	Box:Destroy()
	Hold(0.2)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("made")
local Character = game:GetService("Players").LocalPlayer.Character
local Npc, Part = workspace:WaitForChild("Npc"), workspace:WaitForChild("Loose")
for Index, Case in CASES do
	local Root = if Case[3] == "NPC" then Npc:WaitForChild("HumanoidRootPart") elseif Case[3] then Part else Character:WaitForChild("HumanoidRootPart")
	P.meet("held " .. Index)
	local Other = workspace:FindFirstChild("Other", true)
	local From, OtherFrom = Root.Position.Z, Other and Other.Position.Z
	P.meet("read " .. Index)
	P.meet("seen " .. Index)
	Report(Case, Root, From, Other, OtherFrom)
end
P.meet("end")
