-- RotationCurve as Roblox's reference states it (expected/docs_rotation_curve.txt names the pages): an empty curve
-- evaluates to CFrame.identity, Length counts the keys and refuses a write, InsertKey's {added, index} pair and its
-- replacing a key at the same time, GetKeyIndicesAtTime's bracketing indices and fallbacks, GetKeyAtIndex returning a
-- copy, GetKeys in ascending time, a Constant segment evaluating to its key's rotation, SetKeys sorting and dropping
-- keys at duplicated times, and RemoveKeyAtIndex's count (1 by default)
-- (an empty curve's value, the index InsertKey returns, GetKeyIndicesAtTime on a key and past the ends, and SetKeys:
-- docs_rotation_curve_conflict.luau)
-- members: RotationCurve.Length, RotationCurve:GetKeyAtIndex, RotationCurve:GetKeys
-- members: RotationCurve:RemoveKeyAtIndex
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
-- the same rotation to within float rounding
local function Same(A, B)
	return (A.LookVector - B.LookVector).Magnitude < 1e-4
		and (A.UpVector - B.UpVector).Magnitude < 1e-4
		and A.Position.Magnitude < 1e-4
end

-- one line a step: what it gives, or the error it raises (a refused step ends its own line, not the probe)
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then Value else "error " .. P.err(Value)))
end

local Curve = Instance.new("RotationCurve")
Show("length-new", function()
	return P.num(Curve.Length)
end)
Show("indices-empty", function()
	return Pair(Curve:GetKeyIndicesAtTime(0))
end)

Curve:InsertKey(RotationCurveKey.new(2, Tilt, Constant))
Curve:InsertKey(RotationCurveKey.new(0, Turn, Constant))
Curve:InsertKey(RotationCurveKey.new(1, CFrame.identity, Constant))
Curve:InsertKey(RotationCurveKey.new(1, Tilt, Constant))
Show("length-three", function()
	return P.num(Curve.Length)
end)
Show("keys-times", function()
	return Times(Curve:GetKeys())
end)
Show("key-at-1", function()
	return P.num(Curve:GetKeyAtIndex(1).Time) .. " " .. tostring(Same(Curve:GetKeyAtIndex(1).Value, Turn))
end)
-- the replaced key holds the new rotation
Show("key-replaced", function()
	return tostring(Same(Curve:GetKeyAtIndex(2).Value, Tilt))
end)
Show("key-copy", function()
	local Copy = Curve:GetKeyAtIndex(1)
	Copy.Time = 9
	return P.num(Curve:GetKeyAtIndex(1).Time)
end)
-- which key each index names, past both ends
for Index = 0, 5 do
	Show("key-time-at-" .. Index, function()
		return P.num(Curve:GetKeyAtIndex(Index).Time)
	end)
end

Show("indices-between", function()
	return Pair(Curve:GetKeyIndicesAtTime(0.5))
end)

-- a Constant segment evaluates to the rotation at its key
Show("value-on-key", function()
	return tostring(Same(Curve:GetValueAtTime(0), Turn))
end)
Show("value-constant", function()
	return tostring(Same(Curve:GetValueAtTime(0.5), Turn))
end)
Show("value-constant-2", function()
	return tostring(Same(Curve:GetValueAtTime(1.5), Tilt))
end)
Show("value-type", function()
	return typeof(Curve:GetValueAtTime(0.5))
end)

print("length-write " .. (if pcall(function()
	(Curve :: any).Length = 7
end) then "ok" else "error") .. " " .. P.num(Curve.Length))

-- RemoveKeyAtIndex removes count keys (1 by default) from startingIndex and returns how many it removed
Show("remove-first", function()
	return P.num(Curve:RemoveKeyAtIndex(1)) .. " " .. Times(Curve:GetKeys())
end)
Show("remove-more-than-left", function()
	return P.num(Curve:RemoveKeyAtIndex(1, 5)) .. " " .. P.num(Curve.Length)
end)
