-- parity: physics=on
-- Whether a VehicleSeat's ThrottleFloat and SteerFloat turn a wheel on a hinge, by MaxSpeed and TurnSpeed, and what its own input properties read.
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
for Index, Case in { { "MaxSpeed", 5 }, { "MaxSpeed", 25 }, { "TurnSpeed", 1 }, { "TurnSpeed", 3 } } do
	local Seat = Instance.new("VehicleSeat")
	Seat.Size = Vector3.new(4, 1, 8)
	Seat.CFrame = CFrame.new(Index * 20, 200, 100)
	Seat.Anchored = true
	Seat[Case[1]] = Case[2]
	Seat.Parent = workspace
	local Wheel = Instance.new("Part")
	Wheel.Shape = Enum.PartType.Cylinder
	Wheel.Size = Vector3.new(1, 3, 3)
	Wheel.CFrame = Seat.CFrame * CFrame.new(3, 0, 0)
	Wheel.CanCollide = false
	Wheel.Parent = workspace
	local First, Second, Hinge = Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("HingeConstraint")
	First.CFrame, First.Parent, Second.Parent = CFrame.new(3, 0, 0), Seat, Wheel
	Hinge.Attachment0, Hinge.Attachment1 = First, Second
	Hinge.Parent = Seat
	Seat.ThrottleFloat, Seat.SteerFloat = 1, 1
	Wait(1)
	print(`VehicleSeat.{Case[1]} {Seat[Case[1]]}: ThrottleFloat {Seat.ThrottleFloat} Throttle {Seat.Throttle} SteerFloat {Seat.SteerFloat} Steer {Seat.Steer}, the wheel turns at {Num(Wheel.AssemblyAngularVelocity.Magnitude, 1)}, AreHingesDetected {Seat.AreHingesDetected}`)
end
print("done")
