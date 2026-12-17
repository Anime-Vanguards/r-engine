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
local Curve = Instance.new("RotationCurve")
-- "Empty rotation curves are evaluated as CFrame.identity."
print("value-empty " .. tostring(Curve:GetValueAtTime(0) == CFrame.identity))
print("value-empty-later " .. tostring(Curve:GetValueAtTime(3.5) == CFrame.identity))
print("insert-first " .. Pair(Curve:InsertKey(RotationCurveKey.new(2, Tilt, Constant))))
print("insert-before " .. Pair(Curve:InsertKey(RotationCurveKey.new(0, Turn, Constant))))
print("insert-between " .. Pair(Curve:InsertKey(RotationCurveKey.new(1, CFrame.identity, Constant))))
print("insert-replace " .. Pair(Curve:InsertKey(RotationCurveKey.new(1, Tilt, Constant))))
print("indices-on-key " .. Pair(Curve:GetKeyIndicesAtTime(2)))
print("indices-before " .. Pair(Curve:GetKeyIndicesAtTime(-3)))
print("indices-after " .. Pair(Curve:GetKeyIndicesAtTime(10)))
local Count = Curve:SetKeys({
	RotationCurveKey.new(4, Turn, Constant),
	RotationCurveKey.new(1, Tilt, Constant),
	RotationCurveKey.new(4, Tilt, Constant),
})
print("setkeys-count " .. P.num(Count))
print("setkeys-times " .. Times(Curve:GetKeys()))
print("remove-default " .. P.num(Curve:RemoveKeyAtIndex(1)) .. " " .. Times(Curve:GetKeys()))
print("remove-past-end " .. P.num(Curve:RemoveKeyAtIndex(1, 5)) .. " " .. P.num(Curve.Length))
