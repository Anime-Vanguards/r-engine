-- Player:Move and Player:GetMouse as Roblox's reference states them (expected/docs_player_input.txt names the pages): Move makes
-- the character "walk in the given direction", in world coordinates or, with its second argument true, the camera's, "until
-- stopped"; GetMouse returns "the Mouse being used by the client"
-- members: Player:Move, Player:GetMouse
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
-- a character of the local player's, made here: a Humanoid, a HumanoidRootPart, a Head, a Torso and a right arm
local Player = game:GetService("Players").LocalPlayer
local function Rig()
	local Model = Instance.new("Model")
	Model.Name = "DocsRig"
	local Joined = {}
	for Name, Place in { HumanoidRootPart = Vector3.new(0, 500, 0), Torso = Vector3.new(0, 500, 0), Head = Vector3.new(0, 501.5, 0), ["Right Arm"] = Vector3.new(1.5, 500, 0) } do
		local Part = Instance.new("Part")
		Part.Name = Name
		Part.Size = if Name == "Head" or Name == "Right Arm" then Vector3.one else Vector3.new(2, 2, 1)
		Part.Position = Place
		Part.Anchored = true
		Part.Parent = Model
		Joined[Name] = Part
	end
	Model.PrimaryPart = Joined.HumanoidRootPart
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Model
	local Shoulder = Instance.new("Motor6D")
	Shoulder.Name = "Right Shoulder"
	Shoulder.Part0, Shoulder.Part1 = Joined.Torso, Joined["Right Arm"]
	Shoulder.C0 = CFrame.new(1.5, 0, 0)
	Shoulder.Parent = Joined.Torso
	Model.Parent = workspace
	return Model, Humanoid, Joined
end
local Character, Humanoid = Rig()
Player.Character = Character
local Camera = workspace.CurrentCamera
Camera.CameraType = Enum.CameraType.Scriptable
Camera.CFrame = CFrame.lookAt(Vector3.new(0, 510, 0), Vector3.new(10, 510, 0))
task.wait()
local function Direction()
	local Way = Humanoid.MoveDirection
	return `{math.round(Way.X)} {math.round(Way.Y)} {math.round(Way.Z)}`
end
Show("move-world", function()
	Player:Move(Vector3.new(0, 0, -1))
	return Direction()
end)
Show("move-camera", function()
	Player:Move(Vector3.new(0, 0, -1), true)
	return Direction()
end)
Show("move-stopped", function()
	Player:Move(Vector3.zero)
	return Direction()
end)
Show("mouse", function()
	local Mouse = Player:GetMouse()
	return `a Mouse {Mouse:IsA("Mouse")}, the same each time {Player:GetMouse() == Mouse}`
end)
