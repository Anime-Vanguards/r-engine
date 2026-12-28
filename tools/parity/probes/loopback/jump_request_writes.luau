-- parity: loopback
-- UserInputService.JumpRequest without a key: how often it fires on a playing client as a Humanoid's Jump is written, by the client
-- (once, again while it is on, on and off within a frame, off and on, with the root anchored, another model's Humanoid, a character
-- the client gives its player itself, one out of the Workspace) and by the server, whose write of the player's own Humanoid the
-- client may receive.
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
--- server
local Player = P.player()
local Character = Player.Character or Player.CharacterAdded:Wait()
local Root = Character:WaitForChild("HumanoidRootPart", 10)
local Humanoid = Character:WaitForChild("Humanoid", 10)
local Floor = Instance.new("Part")
Floor.Name = "JumpFloor"
Floor.Anchored = true
Floor.Size = Vector3.new(200, 4, 200)
Floor.CFrame = CFrame.new(0, 40, 0)
Floor.Parent = workspace
Character:PivotTo(CFrame.new(0, 46, 0))
P.meet("made")
P.meet("server writes")
Humanoid.Jump = true
P.meet("server wrote")
P.meet("done")
print("server done")
--- client
local UIS = game:GetService("UserInputService")
local Player = P.player()
P.meet("made")
local Character = Player.Character or Player.CharacterAdded:Wait()
local Humanoid = Character:WaitForChild("Humanoid", 10)
local Root = Character:WaitForChild("HumanoidRootPart", 10)
workspace:WaitForChild("JumpFloor", 10)
Frames(60)
local Fires, Arguments, Changes = 0, 0, 0
UIS.JumpRequest:Connect(function(...)
	Fires += 1
	Arguments += select("#", ...)
end)
Humanoid:GetPropertyChangedSignal("Jump"):Connect(function()
	Changes += 1
end)
local function Settle()
	local Deadline = os.clock() + 4
	repeat task.wait() until Humanoid.FloorMaterial ~= Enum.Material.Air or os.clock() > Deadline
	Frames(20)
end
local function Step(Name, Run)
	Settle()
	Humanoid.Jump = false
	Frames(3)
	Fires, Arguments = 0, 0
	Run()
	Frames(10)
	print(`{Name}: fires {Fires}, arguments {Arguments}`)
end
Step("on", function() Humanoid.Jump = true end)
Step("on twice", function()
	Humanoid.Jump = true
	Humanoid.Jump = true
end)
Step("on and off", function()
	Humanoid.Jump = true
	Humanoid.Jump = false
end)
Step("on, off, on", function()
	Humanoid.Jump = true
	Humanoid.Jump = false
	Humanoid.Jump = true
end)
Step("off", function() Humanoid.Jump = false end)
Step("jumping state", function() Humanoid:ChangeState(Enum.HumanoidStateType.Jumping) end)
Step("anchored", function()
	Root.Anchored = true
	Humanoid.Jump = true
	Frames(5)
	Humanoid.Jump = false
	Root.Anchored = false
end)
local function Rig(Parent)
	local Model = Instance.new("Model")
	local Made = Instance.new("Humanoid")
	Made.Parent = Model
	Model.Parent = Parent
	return Model, Made
end
Step("another model", function()
	local Model, Made = Rig(workspace)
	Made.Jump = true
	Frames(5)
	Model:Destroy()
end)
Step("own model as the character", function()
	local Model, Made = Rig(workspace)
	Player.Character = Model
	Made.Jump = true
	Frames(5)
	Player.Character = Character
	Model:Destroy()
end)
Step("own model, not in the Workspace", function()
	local Model, Made = Rig(nil)
	Player.Character = Model
	Made.Jump = true
	Frames(5)
	Player.Character = Character
	Model:Destroy()
end)
Step("no character", function()
	Player.Character = nil
	Humanoid.Jump = true
	Frames(5)
	Player.Character = Character
end)
Step("server", function()
	Changes = 0
	P.meet("server writes")
	P.meet("server wrote")
	Frames(30)
	print("Jump came to the client " .. tostring(Changes > 0))
end)
P.meet("done")
