-- What Roblox's reference states of an empty curve's value, the index InsertKey returns, GetKeyIndicesAtTime on a key
-- and past the ends, and SetKeys (expected/docs_rotation_curve_conflict.txt names the page), kept apart from
-- docs_rotation_curve.luau: an older measurement kept by r-engine's tests disagrees, so r-engine stays as it is until
-- Studio is recorded.
-- members: RotationCurve:GetValueAtTime, RotationCurve:InsertKey, RotationCurve:GetKeyIndicesAtTime
-- members: RotationCurve:SetKeys
local Constant = Enum.KeyInterpolationMode.Constant
local Turn = CFrame.Angles(0, math.pi / 2, 0)
local Tilt = CFrame.Angles(math.pi / 2, 0, 0)
local function Pair(Result)
	return tostring(Result[1]) .. " " .. P.num(Result[2])
end
local function Times(Keys)
	local Parts = {}
	for _, Key in Keys do
		table.insert(Parts, P.num(Key.Time))
	end
	return table.concat(Parts, " ")
end
-- one line a step: what it gives, or the error it raises (a refused step ends its own line, not the probe)
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then Value else "error " .. P.err(Value)))
end

local Curve = Instance.new("RotationCurve")
-- "Empty rotation curves are evaluated as CFrame.identity."
Show("value-empty", function()
	return tostring(Curve:GetValueAtTime(0) == CFrame.identity)
end)
Show("value-empty-later", function()
	return tostring(Curve:GetValueAtTime(3.5) == CFrame.identity)
end)
Show("insert-first", function()
	return Pair(Curve:InsertKey(RotationCurveKey.new(2, Tilt, Constant)))
end)
Show("insert-before", function()
	return Pair(Curve:InsertKey(RotationCurveKey.new(0, Turn, Constant)))
end)
Show("insert-between", function()
	return Pair(Curve:InsertKey(RotationCurveKey.new(1, CFrame.identity, Constant)))
end)
Show("insert-replace", function()
	return Pair(Curve:InsertKey(RotationCurveKey.new(1, Tilt, Constant)))
end)
Show("indices-on-key", function()
	return Pair(Curve:GetKeyIndicesAtTime(2))
end)
Show("indices-before", function()
	return Pair(Curve:GetKeyIndicesAtTime(-3))
end)
Show("indices-after", function()
	return Pair(Curve:GetKeyIndicesAtTime(10))
end)
Show("setkeys-count", function()
	return P.num(Curve:SetKeys({
		RotationCurveKey.new(4, Turn, Constant),
		RotationCurveKey.new(1, Tilt, Constant),
		RotationCurveKey.new(4, Tilt, Constant),
	}))
end)
Show("setkeys-times", function()
	return Times(Curve:GetKeys())
end)
Show("remove-default", function()
	return P.num(Curve:RemoveKeyAtIndex(1)) .. " " .. Times(Curve:GetKeys())
end)
Show("remove-past-end", function()
	return P.num(Curve:RemoveKeyAtIndex(1, 5)) .. " " .. P.num(Curve.Length)
end)
