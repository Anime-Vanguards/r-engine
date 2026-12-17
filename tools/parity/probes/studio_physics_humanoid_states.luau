-- parity: physics=on
-- What state a standing character is in after ChangeState, which of its parts collide, and how high it stands.
local function Try(Name, Work)
	local Good, Why = pcall(Work)
	if not Good then
		print(Name, "error:", Why)
	end
end
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 2) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Block(Place, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = if typeof(Place) == "CFrame" then Place else CFrame.new(Place)
	Made.Anchored = Anchored ~= false
	Made.Parent = workspace
	return Made
end
Block(Vector3.new(0, 99, 0), Vector3.new(4000, 2, 400))
local Players = game:GetService("Players")
local Column = 0
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	for _, State in { Enum.HumanoidStateType.None, Enum.HumanoidStateType.Flying, Enum.HumanoidStateType.RunningNoPhysics, Enum.HumanoidStateType.StrafingNoPhysics, Enum.HumanoidStateType.PlatformStanding, Enum.HumanoidStateType.Physics } do
		Try(`{Kind.Name} {State.Name}`, function()
			Column += 1
			local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Kind)
			Model:PivotTo(CFrame.new(Column * 20, 106, 0))
			Model.Parent = workspace
			local Humanoid = Model:FindFirstChildOfClass("Humanoid")
			task.wait(2)
			local Before = Humanoid:GetState().Name
			Humanoid:ChangeState(State)
			task.wait(1)
			local Solid = {}
			for _, Part in Model:GetDescendants() do
				if Part:IsA("BasePart") and Part.CanCollide then
					table.insert(Solid, Part.Name)
				end
			end
			table.sort(Solid)
			print(`{Kind.Name} {Before}, ChangeState({State.Name}): {Humanoid:GetState().Name}, its root {Num(Model:FindFirstChild("HumanoidRootPart").Position.Y - 100, 1)} up, solid {table.concat(Solid, " ")}`)
		end)
	end
end
print("done")
