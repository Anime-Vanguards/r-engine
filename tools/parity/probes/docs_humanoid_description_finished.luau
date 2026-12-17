-- Humanoid.ApplyDescriptionFinished fires once ApplyDescriptionAsync is done, with the description it applied.
local function Rig(Position)
	local Model = Instance.new("Model")
	local function Part(Name, Size, Offset, Collide)
		local Made = Instance.new("Part")
		Made.Name, Made.Size, Made.CFrame, Made.CanCollide = Name, Size, CFrame.new(Position + Offset), Collide
		Made.Parent = Model
		return Made
	end
	local Root = Part("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), false)
	local Torso = Part("Torso", Vector3.new(2, 2, 1), Vector3.new(0, 3, 0), true)
	local Head = Part("Head", Vector3.new(2, 1, 1), Vector3.new(0, 4.5, 0), true)
	local Left = Part("Left Leg", Vector3.new(1, 2, 1), Vector3.new(-0.5, 1, 0), false)
	local Right = Part("Right Leg", Vector3.new(1, 2, 1), Vector3.new(0.5, 1, 0), false)
	for Name, Pair in { RootJoint = { Root, Torso }, Neck = { Torso, Head }, ["Left Hip"] = { Torso, Left }, ["Right Hip"] = { Torso, Right } } do
		local Joint = Instance.new("Motor6D")
		Joint.Name, Joint.Part0, Joint.Part1 = Name, Pair[1], Pair[2]
		Joint.C0 = Pair[1].CFrame:ToObjectSpace(Pair[2].CFrame)
		Joint.Parent = Pair[1]
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Model
	local Floor = Instance.new("Part")
	Floor.Size, Floor.CFrame, Floor.Anchored = Vector3.new(60, 2, 60), CFrame.new(Position - Vector3.yAxis), true
	Floor.Parent = workspace
	Model.PrimaryPart = Root
	Model.Parent = workspace
	return Humanoid, Model
end

local Humanoid = Rig(Vector3.new(0, 50, 0))
local Seen = {}
Humanoid.ApplyDescriptionFinished:Connect(function(...)
	table.insert(Seen, { ... })
end)
local Description = Instance.new("HumanoidDescription")
Description.HeadColor = Color3.new(1, 0, 0)
Humanoid:ApplyDescriptionAsync(Description)
game:GetService("RunService").Heartbeat:Wait()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#ApplyDescriptionFinished: "Fires when the Humanoid finishes applying a HumanoidDescription to the character, at the end of Humanoid:ApplyDescriptionAsync() or Humanoid:ApplyDescriptionResetAsync()."
print("fired", #Seen)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#ApplyDescriptionFinished: "The description parameter is the HumanoidDescription that was applied."
local Applied = Seen[1] and Seen[1][1]
print("with a HumanoidDescription:", typeof(Applied) == "Instance" and Applied:IsA("HumanoidDescription"), "of the colour applied:", Applied ~= nil and Applied.HeadColor == Description.HeadColor)
