-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- A character that a weld to an anchored part holds is let go in one callback and written to (its root's CFrame) in the same one, a later
-- one of that frame or one of the next frame, and in that frame the server takes it (SetNetworkOwner(nil)) before the write, after it or
-- not at all. The character was its player's or already the server's before it was held; in the last cases it was loose until that frame.
-- Where each side has it half a second later, and whether the part it hung on moved there.
-- members: BasePart.CFrame, BasePart:SetNetworkOwner
local RunService = game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- What happens in which callback, in that order: after a Heartbeat comes the next frame's callback. In LEFT the character is written to in the
-- frame it is let go in and never taken. (Where it was the server's before, that arrives in some of Studio's sessions and not in others.)
local LEFT = {
	"PreSimulation let go, CFrame",
	"PreSimulation let go; PostSimulation CFrame",
	"PreSimulation let go; Heartbeat CFrame",
	"PostSimulation let go; Heartbeat CFrame",
	"Heartbeat let go, CFrame",
	"PreAnimation let go; Heartbeat CFrame",
}
local PLANS = {
	"PreSimulation let go, taken, CFrame",
	"PreSimulation let go, CFrame, taken",
	"PreSimulation let go, taken; PostSimulation CFrame",
	"PreSimulation let go, CFrame; PostSimulation taken",
	"PreSimulation let go; PostSimulation taken, CFrame",
	"PreSimulation let go; PostSimulation CFrame, taken",
	"PreSimulation let go, taken; Heartbeat CFrame",
	"PreSimulation let go, CFrame; Heartbeat taken",
	"PreSimulation let go; PostSimulation taken; Heartbeat CFrame",
	"PreSimulation let go; PostSimulation CFrame; Heartbeat taken",
	"PreSimulation let go; Heartbeat taken, CFrame",
	"PostSimulation let go, taken, CFrame",
	"PostSimulation let go, CFrame, taken",
	"PostSimulation let go, taken; Heartbeat CFrame",
	"PostSimulation let go, CFrame; Heartbeat taken",
	"Heartbeat let go, taken, CFrame",
	"Heartbeat let go, CFrame, taken",
	"PreAnimation let go, taken; PreSimulation CFrame",
	"PreAnimation let go, CFrame; Heartbeat taken",
	"PreSimulation CFrame; PostSimulation let go",
	"PreSimulation CFrame; PostSimulation let go, taken",
	"PreSimulation CFrame; Heartbeat let go, taken",
	"Heartbeat let go; PreAnimation CFrame",
	"Heartbeat let go; PreAnimation taken, CFrame",
	"Heartbeat let go, taken; PreAnimation CFrame",
	"Heartbeat let go; PreSimulation CFrame",
	"Heartbeat let go; Heartbeat CFrame",
}
local CASES = {}
for _, Plan in LEFT do
	table.insert(CASES, { Whose = "the player's", Plan = Plan })
end
for _, Whose in { "the player's", "the server's" } do
	for _, Plan in PLANS do
		table.insert(CASES, { Whose = Whose, Plan = Plan })
	end
end
for _, Plan in { "PreSimulation held; PostSimulation let go, CFrame", "PreSimulation held; Heartbeat let go, CFrame", "PreSimulation held; Heartbeat let go, taken, CFrame", "PreSimulation held; Heartbeat let go, CFrame, taken" } do
	table.insert(CASES, { Whose = "the player's, loose before", Plan = Plan })
end
local function Report(Case, Root, From, Other, OtherFrom)
	print(`{Case.Whose}: {Case.Plan}: arrives {Root.Position.Z - From > 5}{if Other then `, the anchored part moves {math.abs(Other.Position.Z - OtherFrom) > 1}` else ""}`)
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1800, 1, 1800), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, -400), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(1.5)
P.meet("made")
local Root = Player.Character.HumanoidRootPart
for Index, Case in CASES do
	if Case.Whose == "the server's" then
		Root:SetNetworkOwner(nil)
		Hold(0.2)
	end
	local Box, Other, Weld = Instance.new("Folder"), Instance.new("Part"), Instance.new("Weld")
	local function Join()
		Other.CFrame = Root.CFrame
		Weld.Part0, Weld.Part1, Weld.Parent = Other, Root, Box
	end
	Other.Name, Other.Size, Other.CanCollide, Other.Anchored = "Other", V(1, 1, 1), false, true
	if not Case.Whose:find("loose") then
		Join()
	end
	Other.Parent, Box.Parent = Box, workspace
	Hold(0.3)
	P.meet("held " .. Index)
	P.meet("read " .. Index)
	Heartbeat:Wait()
	local From, OtherFrom = Root.Position.Z, Other.Position.Z
	for Step in Case.Plan:gmatch("[^;]+") do
		local Callback, Doing = Step:match("^ ?(%a+) (.+)$")
		RunService[Callback]:Wait()
		for What in Doing:gmatch("[^,]+") do
			if What:find("held") then
				Join()
			elseif What:find("let go") then
				Weld:Destroy()
			elseif What:find("taken") then
				Root:SetNetworkOwner(nil)
			else
				Root.CFrame += V(0, 0, 10)
			end
		end
	end
	Hold(0.5)
	Report(Case, Root, From, if Case.Whose:find("loose") then nil else Other, OtherFrom)
	P.meet("seen " .. Index)
	Root:SetNetworkOwnershipAuto()
	Box:Destroy()
	Hold(0.2)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("made")
local Root = game:GetService("Players").LocalPlayer.Character:WaitForChild("HumanoidRootPart")
for Index, Case in CASES do
	P.meet("held " .. Index)
	local Other = workspace:FindFirstChild("Other", true)
	local From, OtherFrom = Root.Position.Z, Other.Position.Z
	P.meet("read " .. Index)
	P.meet("seen " .. Index)
	Report(Case, Root, From, if Case.Whose:find("loose") then nil else Other, OtherFrom)
end
P.meet("end")
