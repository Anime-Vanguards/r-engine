-- Humanoid state rules the docs fix: HumanoidStateType's items and values, SetStateEnabled read back by GetStateEnabled,
-- StateEnabledChanged's arguments, and a disabled state never entered through ChangeState. A fresh Humanoid in a Model
-- with an anchored HumanoidRootPart.
local States = {
	"FallingDown", "Ragdoll", "GettingUp", "Jumping", "Swimming", "Freefall", "Flying", "Landed", "Running",
	"RunningNoPhysics", "StrafingNoPhysics", "Climbing", "Seated", "PlatformStanding", "Dead", "Physics", "None",
}
-- docs: https://create.roblox.com/docs/reference/engine/enums/HumanoidStateType: "FallingDown 0, Ragdoll 1, GettingUp 2, ... Physics 16, None 18"
for _, Name in States do
	local Ok, Item = pcall(function()
		return Enum.HumanoidStateType[Name]
	end)
	print(Name, if Ok then Item.Value else "missing")
end

local Model = Instance.new("Model")
local Root = Instance.new("Part")
Root.Name = "HumanoidRootPart"
Root.Size = Vector3.new(2, 2, 1)
Root.Anchored = true
Root.CanCollide = false
Root.CFrame = CFrame.new(1100, 200, 0)
Root.Parent = Model
local Humanoid = Instance.new("Humanoid")
Humanoid.Parent = Model
Model.PrimaryPart = Root
Model.Parent = workspace

local Seen = {}
Humanoid.StateEnabledChanged:Connect(function(State, Enabled)
	table.insert(Seen, State.Name .. " " .. tostring(Enabled))
end)

-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#GetStateEnabled: "The GetStateEnabled method returns whether a HumanoidStateType is enabled for the Humanoid."
Humanoid:SetStateEnabled(Enum.HumanoidStateType.Jumping, false)
print("Jumping enabled after disabling:", Humanoid:GetStateEnabled(Enum.HumanoidStateType.Jumping))
Humanoid:SetStateEnabled(Enum.HumanoidStateType.Climbing, false)
print("Climbing enabled after disabling:", Humanoid:GetStateEnabled(Enum.HumanoidStateType.Climbing))
Humanoid:SetStateEnabled(Enum.HumanoidStateType.Climbing, true)
print("Climbing enabled after enabling:", Humanoid:GetStateEnabled(Enum.HumanoidStateType.Climbing))

-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#SetStateEnabled: "When a particular HumanoidStateType is disabled, the Humanoid can never enter that state. This is true regardless if the attempt to change state is made using Humanoid:ChangeState()"
local Entered = false
Humanoid.StateChanged:Connect(function(_, New)
	if New == Enum.HumanoidStateType.Jumping then
		Entered = true
	end
end)
pcall(function()
	Humanoid:ChangeState(Enum.HumanoidStateType.Jumping)
end)
local Now = Humanoid:GetState() ~= Enum.HumanoidStateType.Jumping
task.wait()
task.wait()
print("disabled Jumping not entered:", Now, Humanoid:GetState() ~= Enum.HumanoidStateType.Jumping, not Entered)

-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#StateEnabledChanged: "Parameters include the HumanoidStateType in question along with a bool indicating if this state is now enabled."
print("StateEnabledChanged:", table.concat(Seen, ", "))

Model:Destroy()
