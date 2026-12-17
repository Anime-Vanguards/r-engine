-- parity: physics=on
-- What a VehicleSeat's Throttle and Steer read after a write of ThrottleFloat and SteerFloat, and the other way.
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 2) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local Seat = Instance.new("VehicleSeat")
Seat.Anchored, Seat.Position, Seat.Parent = true, Vector3.new(0, 300, 0), workspace
for _, Names in { { "ThrottleFloat", "Throttle" }, { "SteerFloat", "Steer" } } do
	for _, Value in { 1, 0.5, 0.4, 0, -0.4, -0.5, -0.9, -1, 2 } do
		Seat[Names[1]] = Value
		print(`{Names[1]} = {Value}: {Names[1]} reads {Num(Seat[Names[1]], 2)}, {Names[2]} {Seat[Names[2]]}`)
	end
	for _, Value in { 1, 0, -1, 3 } do
		Seat[Names[2]] = Value
		print(`{Names[2]} = {Value}: {Names[2]} reads {Seat[Names[2]]}, {Names[1]} {Num(Seat[Names[1]], 2)}`)
	end
end
print("done")
