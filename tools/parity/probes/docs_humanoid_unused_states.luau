-- parity: physics=on
-- The states the reference calls unused: ChangeState cannot set StrafingNoPhysics, nor keep PlatformStanding.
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
local Strafed = 0
Humanoid.Strafing:Connect(function()
	Strafed += 1
end)
Humanoid:Move(Vector3.xAxis)
Simulate(0.3)
Humanoid:Move(Vector3.zero)
Simulate(0.3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#Strafing: "This event does not fire when the Humanoid is strafing and should not be used by developers"
print("Strafing while it moves sideways:", Strafed)
Humanoid:ChangeState(Enum.HumanoidStateType.StrafingNoPhysics)
Simulate(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/enums/HumanoidStateType#StrafingNoPhysics: "Not currently used with default Humanoid. Cannot be set with Humanoid:ChangeState()."
print("in StrafingNoPhysics:", Humanoid:GetState() == Enum.HumanoidStateType.StrafingNoPhysics)
Humanoid:ChangeState(Enum.HumanoidStateType.PlatformStanding)
Simulate(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#ChangeState: "As it is unused, setting the state to Enum.HumanoidStateType.PlatformStanding will cause the humanoid state to be automatically set to Enum.HumanoidStateType.Running."
print("PlatformStanding becomes", Humanoid:GetState().Name)
