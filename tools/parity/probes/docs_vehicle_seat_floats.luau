-- parity: physics=on
-- VehicleSeat.SteerFloat and ThrottleFloat stay between -1 and 1, and go back to 0 unless constantly set.
local Seat = Instance.new("VehicleSeat")
Seat.Anchored = true
Seat.CFrame = CFrame.new(0, 100, 0)
Seat.Parent = workspace
for _, Name in { "SteerFloat", "ThrottleFloat" } do
	local In = true
	for _, Value in { 5, -5 } do
		pcall(function()
			Seat[Name] = Value
		end)
		In = In and math.abs(Seat[Name]) <= 1
	end
	-- docs: https://create.roblox.com/docs/reference/engine/classes/VehicleSeat#SteerFloat: "Can range between 1 (right) and -1 (left)."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/VehicleSeat#ThrottleFloat: "Can range between 1 (forward) and -1 (reverse)."
	print(Name, "stays in range:", In)
end
