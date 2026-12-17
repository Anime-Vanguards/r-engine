-- RotationCurve as Roblox's reference states it (expected/docs_rotation_curve.txt names the pages): an empty curve
-- evaluates to CFrame.identity, Length counts the keys and refuses a write, InsertKey's {added, index} pair and its
-- replacing a key at the same time, GetKeyIndicesAtTime's bracketing indices and fallbacks, GetKeyAtIndex returning a
-- copy, GetKeys in ascending time, a Constant segment evaluating to its key's rotation, SetKeys sorting and dropping
-- keys at duplicated times, and RemoveKeyAtIndex's count (1 by default)
-- members: RotationCurve.Length, RotationCurve:GetKeyAtIndex, RotationCurve:GetKeyIndicesAtTime, RotationCurve:GetKeys
-- members: RotationCurve:GetValueAtTime, RotationCurve:InsertKey, RotationCurve:RemoveKeyAtIndex, RotationCurve:SetKeys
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

local Curve = Instance.new("RotationCurve")
print("length-new " .. P.num(Curve.Length))
-- "Empty rotation curves are evaluated as CFrame.identity."
print("value-empty " .. tostring(Curve:GetValueAtTime(0) == CFrame.identity))
print("value-empty-later " .. tostring(Curve:GetValueAtTime(3.5) == CFrame.identity))
print("indices-empty " .. Pair(Curve:GetKeyIndicesAtTime(0)))

print("insert-first " .. Pair(Curve:InsertKey(RotationCurveKey.new(2, Tilt, Constant))))
print("insert-before " .. Pair(Curve:InsertKey(RotationCurveKey.new(0, Turn, Constant))))
print("insert-between " .. Pair(Curve:InsertKey(RotationCurveKey.new(1, CFrame.identity, Constant))))
print("insert-replace " .. Pair(Curve:InsertKey(RotationCurveKey.new(1, Tilt, Constant))))
print("length-three " .. P.num(Curve.Length))
print("keys-times " .. Times(Curve:GetKeys()))
print("key-at-1 " .. P.num(Curve:GetKeyAtIndex(1).Time) .. " " .. tostring(Same(Curve:GetKeyAtIndex(1).Value, Turn)))
-- the replaced key holds the new rotation
print("key-replaced " .. tostring(Same(Curve:GetKeyAtIndex(2).Value, Tilt)))
local Copy = Curve:GetKeyAtIndex(1)
Copy.Time = 9
print("key-copy " .. P.num(Curve:GetKeyAtIndex(1).Time))

print("indices-between " .. Pair(Curve:GetKeyIndicesAtTime(0.5)))
print("indices-on-key " .. Pair(Curve:GetKeyIndicesAtTime(2)))
print("indices-before " .. Pair(Curve:GetKeyIndicesAtTime(-3)))
print("indices-after " .. Pair(Curve:GetKeyIndicesAtTime(10)))

-- a Constant segment evaluates to the rotation at its key
print("value-on-key " .. tostring(Same(Curve:GetValueAtTime(0), Turn)))
print("value-constant " .. tostring(Same(Curve:GetValueAtTime(0.5), Turn)))
print("value-constant-2 " .. tostring(Same(Curve:GetValueAtTime(1.5), Tilt)))
print("value-type " .. typeof(Curve:GetValueAtTime(0.5)))

print("length-write " .. (if pcall(function()
	(Curve :: any).Length = 7
end) then "ok" else "error") .. " " .. P.num(Curve.Length))

local Count = Curve:SetKeys({
	RotationCurveKey.new(4, Turn, Constant),
	RotationCurveKey.new(1, Tilt, Constant),
	RotationCurveKey.new(4, Tilt, Constant),
})
print("setkeys-count " .. P.num(Count))
print("setkeys-times " .. Times(Curve:GetKeys()))
print("remove-default " .. P.num(Curve:RemoveKeyAtIndex(1)) .. " " .. Times(Curve:GetKeys()))
print("remove-past-end " .. P.num(Curve:RemoveKeyAtIndex(1, 5)) .. " " .. P.num(Curve.Length))
