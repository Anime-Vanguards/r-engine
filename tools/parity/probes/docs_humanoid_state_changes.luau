-- parity: physics=on
-- What Humanoid:ChangeState and PlatformStand lead to on a rig that stands on a floor: PlatformStanding by its
-- property, Swimming out of the water, PlatformStanding by ChangeState, FallingDown.
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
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
Simulate(1.5)
print("stands", Humanoid:GetState().Name)
Humanoid.PlatformStand = true
Simulate(0.3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#PlatformStand: "Determines whether the Humanoid is currently in the Enum.HumanoidStateType.PlatformStanding state."
print("PlatformStand on:", Humanoid:GetState() == Enum.HumanoidStateType.PlatformStanding)
Humanoid.PlatformStand = false
Simulate(0.5)
print("PlatformStand off, in PlatformStanding:", Humanoid:GetState() == Enum.HumanoidStateType.PlatformStanding)
local Other = Rig(Vector3.new(80, 50, 0))
Simulate(1.5)
local Seen = {}
Other.StateChanged:Connect(function(_, New)
	table.insert(Seen, New)
end)
Other:ChangeState(Enum.HumanoidStateType.Swimming)
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#ChangeState: "Setting the state to Enum.HumanoidStateType.Swimming when the humanoid is not in the water will cause it to be automatically set to Enum.HumanoidStateType.GettingUp"
print("Swimming out of the water becomes GettingUp:", table.find(Seen, Enum.HumanoidStateType.GettingUp) ~= nil, "still in Swimming:", Other:GetState() == Enum.HumanoidStateType.Swimming)
Simulate(1)
table.clear(Seen)
Other:ChangeState(Enum.HumanoidStateType.FallingDown)
Simulate(0.1)
local Fell = Other:GetState() == Enum.HumanoidStateType.FallingDown or table.find(Seen, Enum.HumanoidStateType.FallingDown) ~= nil
Simulate(4)
-- docs: https://create.roblox.com/docs/reference/engine/enums/HumanoidStateType#FallingDown: "The Humanoid has been tripped, and will attempt to get up in a few moments."
print("FallingDown", Fell, "then GettingUp:", table.find(Seen, Enum.HumanoidStateType.GettingUp) ~= nil)
