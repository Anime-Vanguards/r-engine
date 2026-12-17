-- What Roblox's reference states of the index InsertKey returns, and GetKeyIndicesAtTime on a key and past the ends
-- (expected/docs_float_curve_conflict.txt names the page), kept apart from docs_float_curve.luau: an older measurement
-- kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: FloatCurve:InsertKey, FloatCurve:GetKeyIndicesAtTime
local Linear = Enum.KeyInterpolationMode.Linear
local Constant = Enum.KeyInterpolationMode.Constant
local function Pair(Result)
	return tostring(Result[1]) .. " " .. P.num(Result[2])
end
local Curve = Instance.new("FloatCurve")
-- "the first value is true if a key was added or false if a previous key was replaced; the second value is the index"
print("insert-first " .. Pair(Curve:InsertKey(FloatCurveKey.new(2, 10, Linear))))
print("insert-before " .. Pair(Curve:InsertKey(FloatCurveKey.new(0, 0, Linear))))
print("insert-between " .. Pair(Curve:InsertKey(FloatCurveKey.new(1, 4, Constant))))
print("insert-replace " .. Pair(Curve:InsertKey(FloatCurveKey.new(1, 6, Linear))))
-- last key at or before time, first key at or after it
print("indices-on-key " .. Pair(Curve:GetKeyIndicesAtTime(1)))
print("indices-first-key " .. Pair(Curve:GetKeyIndicesAtTime(0)))
-- before the first key: no key at or before, so "the lesser of either 1 or the curve length" (1)
print("indices-before " .. Pair(Curve:GetKeyIndicesAtTime(-1)))
-- past the last key: no key at or after, so "the curve length" (3)
print("indices-after " .. Pair(Curve:GetKeyIndicesAtTime(5)))
