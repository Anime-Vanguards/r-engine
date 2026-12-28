-- parity: loopback
-- Whose Jump fires UserInputService.JumpRequest on a playing client, as the client writes it: its player's own character, that one
-- once the player has no character or another, a copy of it the client made (its player's character or not), a model the client made
-- with a root part and without, one the server made (its root the server's or given to the player), and the character out of the
-- Workspace.
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
local function Rig(Name, Place, Rooted)
	local Model = Instance.new("Model")
	Model.Name = Name
	if Rooted then
		local Root = Instance.new("Part")
		Root.Name = "HumanoidRootPart"
		Root.Size = Vector3.new(2, 2, 1)
		Root.CFrame = CFrame.new(Place)
		Root.Parent = Model
		Model.PrimaryPart = Root
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RequiresNeck = false
	Humanoid.Parent = Model
	return Model, Humanoid
end
-- (both sides meet at each case: a slow session takes longer over all of them than one meeting waits)
local CASES = 16
--- server
local Player = P.player()
local Character = Player.Character or Player.CharacterAdded:Wait()
Character:WaitForChild("HumanoidRootPart", 10)
local Floor = Instance.new("Part")
Floor.Name = "JumpFloor"
Floor.Anchored = true
Floor.Size = Vector3.new(200, 4, 200)
Floor.CFrame = CFrame.new(0, 40, 0)
Floor.Parent = workspace
Character:PivotTo(CFrame.new(0, 46, 0))
local Kept = Rig("ServerKept", Vector3.new(20, 46, 0), true)
Kept.Parent = workspace
Kept.PrimaryPart:SetNetworkOwner(nil)
local Given = Rig("ServerGiven", Vector3.new(30, 46, 0), true)
Given.Parent = workspace
Given.PrimaryPart:SetNetworkOwner(Player)
P.meet("made")
for Case = 1, CASES do
	P.meet("case " .. Case)
end
P.meet("done")
print("server done")
--- client
local UIS = game:GetService("UserInputService")
local Player = P.player()
P.meet("made")
local Character = Player.Character or Player.CharacterAdded:Wait()
local Humanoid = Character:WaitForChild("Humanoid", 10)
Character:WaitForChild("HumanoidRootPart", 10)
workspace:WaitForChild("JumpFloor", 10)
Frames(60)
local Fires, Case = 0, 0
UIS.JumpRequest:Connect(function()
	Fires += 1
end)
local function Jump(Name, Whose)
	Case += 1
	P.meet("case " .. Case)
	Whose.Jump = false
	Frames(10)
	Fires = 0
	Whose.Jump = true
	Frames(10)
	print(`{Name}: fires {Fires}`)
	Whose.Jump = false
end
Jump("the character", Humanoid)
for _, Name in { "ServerKept", "ServerGiven" } do
	local Model = workspace:WaitForChild(Name, 10)
	Jump(Name, Model:WaitForChild("Humanoid", 10))
end
local Rooted, RootedHumanoid = Rig("Rooted", Vector3.new(-20, 46, 0), true)
Rooted.Parent = workspace
Jump("a client's model with a root", RootedHumanoid)
Player.Character = Rooted
Jump("that model as the character", RootedHumanoid)
Jump("the first character then", Humanoid)
Player.Character = nil
Jump("the first character, none set", Humanoid)
Jump("that model, none set", RootedHumanoid)
local Bare, BareHumanoid = Rig("Bare", Vector3.zero, false)
Bare.Parent = workspace
Jump("a client's model without a root", BareHumanoid)
Player.Character = Bare
Jump("that one as the character", BareHumanoid)
Character.Archivable = true
local Copy = Character:Clone()
Copy.Name = "Copy"
Copy:PivotTo(CFrame.new(-30, 46, 0))
Copy.Parent = workspace
local CopyHumanoid = Copy:FindFirstChildOfClass("Humanoid")
Jump("a client's copy", CopyHumanoid)
Player.Character = Copy
Jump("the copy as the character", CopyHumanoid)
Player.Character = Character
Jump("the first character again", Humanoid)
Jump("the copy, no longer the character", CopyHumanoid)
Character.Parent = nil
Jump("the character out of the Workspace", Humanoid)
Character.Parent = workspace
Jump("the character back in it", Humanoid)
P.meet("done")
