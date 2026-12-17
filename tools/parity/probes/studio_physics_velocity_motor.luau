-- parity: physics=on
-- A VelocityMotor built in a script: what it reads, and that it neither turns nor holds its Part1.
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 2) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Vec(Value, Digits)
	return Num(Value.X, Digits) .. " " .. Num(Value.Y, Digits) .. " " .. Num(Value.Z, Digits)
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
local Base, Arm = Block(Vector3.new(0, 300, 0), Vector3.new(2, 2, 2)), Block(Vector3.new(0, 300, -2), Vector3.new(2, 2, 2), false)
local Motor = Instance.new("VelocityMotor")
print("a new one: CurrentAngle", Motor.CurrentAngle, "DesiredAngle", Motor.DesiredAngle, "MaxVelocity", Motor.MaxVelocity)
local Hole = Instance.new("Hole")
Hole.FaceId, Hole.Parent = Enum.NormalId.Front, Base
Motor.Part0, Motor.Part1 = Base, Arm
Motor.C0, Motor.C1 = CFrame.new(0, 0, -1), CFrame.new(0, 0, 1)
Motor.Hole = Hole
Motor.MaxVelocity, Motor.DesiredAngle = 0.05, 1
Motor.Parent = Base
Wait(1)
print(`MaxVelocity 0.05 DesiredAngle 1, a second on: CurrentAngle {Num(Motor.CurrentAngle, 2)}, its Part1 has fallen {Arm.Position.Y < 250}, its up vector {Vec(Arm.CFrame.UpVector, 2)}`)
print("done")
