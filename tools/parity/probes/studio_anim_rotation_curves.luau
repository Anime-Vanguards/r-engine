-- What RotationCurve:GetValueAtTime and EulerRotationCurve:GetRotationAtTime / GetAnglesAtTime give between keys. Roblox's
-- reference: a Linear segment goes "using spherical linear interpolation", a Cubic one "uses a cubic hermite spline shaped by"
-- the keys' tangents (RotationCurveKey.Interpolation), and the Euler curve's three FloatCurves give the angles of a turn "according
-- to the specified rotation order"; no page gives a precision. What each block decides:
--   key: the turns given; linear: the turns of studio_anim_rotations' kinds between keys at 0 and 1 (the digits)
--   later: the same between keys at 0.4 and 1.9 s (how the part of the way is worked out)
--   cubic: no tangents, and tangents on either side; outside: before the first key and after the last
--   euler: the six orders, with Linear and Cubic channels
-- (every third turn, by its number, was set aside before the recording: a formula has to give those too)
-- members: RotationCurve:GetValueAtTime, RotationCurveKey.Interpolation, RotationCurveKey.LeftTangent
-- members: RotationCurveKey.RightTangent
local Linear, Cubic = Enum.KeyInterpolationMode.Linear, Enum.KeyInterpolationMode.Cubic
local function Step(Label, Function)
	local Ok, Message = pcall(Function)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
local function Turn(Value)
	return P.nums(select(4, Value:GetComponents()))
end
local Rng = P.rng(512)
local function Any(Most)
	local X, Y, Z = Rng.real(-Most, Most), Rng.real(-Most, Most), Rng.real(-Most, Most)
	return CFrame.Angles(X, Y, Z)
end
local One = CFrame.identity
local Pairs = {
	{ One, CFrame.Angles(0.004, 0, 0) },
	{ One, CFrame.Angles(0, 0.06, 0) },
	{ One, CFrame.Angles(0, 0, 0.4) },
	{ One, CFrame.Angles(1.3, 0, 0) },
	{ One, CFrame.Angles(0, 2.6, 0) },
	{ One, CFrame.Angles(0, 0, math.pi) },
	{ CFrame.Angles(0, 0, -2), CFrame.Angles(0, 0, 2) },
	{ CFrame.Angles(0, -0.4, 0), CFrame.Angles(0, 0.9, 0) },
}
for _, Most in { 0.003, 0.02, 0.09, 0.25, 0.7 } do
	local First = Any(3)
	table.insert(Pairs, { First, First * Any(Most) })
end
for _ = 1, 8 do
	local First = Any(3)
	table.insert(Pairs, { First, Any(3) })
end
local Same = Any(3)
table.insert(Pairs, { Same, Same })
local function Curve(Pair, From, To, Mode, Right, Left)
	local Made = Instance.new("RotationCurve")
	local First, Last = RotationCurveKey.new(From, Pair[1], Mode), RotationCurveKey.new(To, Pair[2], Mode)
	if Right then
		First.RightTangent = Right
	end
	if Left then
		Last.LeftTangent = Left
	end
	Made:InsertKey(First)
	Made:InsertKey(Last)
	return Made
end
for Index, Pair in Pairs do
	print(string.format("key %02d 1 ", Index) .. Turn(Pair[1]))
	print(string.format("key %02d 2 ", Index) .. Turn(Pair[2]))
end
for Index, Pair in Pairs do
	Step(`linear {Index}`, function()
		local Made = Curve(Pair, 0, 1, Linear)
		for _, Time in { 0, 0.1, 0.25, 0.5, 0.7, 0.95, 1 } do
			print(string.format("linear %02d at %g ", Index, Time) .. Turn(Made:GetValueAtTime(Time)))
		end
	end)
	Step(`later {Index}`, function()
		local Made = Curve(Pair, 0.4, 1.9, Linear)
		for _, Time in { 0.7, 1.3 } do
			print(string.format("later %02d at %g ", Index, Time) .. Turn(Made:GetValueAtTime(Time)))
		end
	end)
	Step(`cubic {Index}`, function()
		local Plain = Curve(Pair, 0, 1, Cubic)
		local Bent = Curve(Pair, 0, 1.5, Cubic, 0.8, -0.5)
		for _, Time in { 0.1, 0.5, 0.7 } do
			print(string.format("cubic %02d at %g ", Index, Time) .. Turn(Plain:GetValueAtTime(Time)))
			print(string.format("cubic-tangents %02d at %g ", Index, Time) .. Turn(Bent:GetValueAtTime(Time)))
		end
	end)
end
Step("outside", function()
	local Made = Curve(Pairs[14], 0.4, 1.9, Linear)
	for _, Time in { -1, 0, 2, 50 } do
		print(`outside at {Time} ` .. Turn(Made:GetValueAtTime(Time)))
	end
end)
for _, Order in { "XYZ", "XZY", "YZX", "YXZ", "ZXY", "ZYX" } do
	for _, Mode in { Linear, Cubic } do
		Step(`euler {Order} {Mode.Name}`, function()
			local Made = Instance.new("EulerRotationCurve")
			Made.RotationOrder = Enum.RotationOrder[Order]
			for Channel, Ends in { X = { 0.2, 1.3 }, Y = { -0.7, 0.9 }, Z = { 2, -1 } } do
				local Keys = (Made :: any)[Channel](Made)
				Keys:SetKeys({ FloatCurveKey.new(0, Ends[1], Mode), FloatCurveKey.new(1, Ends[2], Mode) })
			end
			for _, Time in { 0, 0.3, 0.5, 0.85, 1 } do
				print(`euler {Order} {Mode.Name} at {Time} ` .. Turn(Made:GetRotationAtTime(Time)))
				local Angles = Made:GetAnglesAtTime(Time)
				print(`angles {Order} {Mode.Name} at {Time} ` .. P.nums(Angles.X, Angles.Y, Angles.Z))
			end
		end)
	end
end
