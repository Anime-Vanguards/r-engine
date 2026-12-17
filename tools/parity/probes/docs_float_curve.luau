-- FloatCurve as Roblox's reference states it (expected/docs_float_curve.txt names the pages): Length counts the keys and
-- refuses a write, InsertKey's {added, index} pair and its replacing a key at the same time, GetKeyIndicesAtTime's
-- bracketing indices and its fallbacks (1 or the length below the first key, the length past the last, on an empty
-- curve too), GetKeyAtIndex returning a copy, GetKeys in ascending time, GetValueAtTime on Constant and Linear segments
-- (KeyInterpolationMode's items), SetKeys sorting, dropping keys at duplicated times and replacing the old keys, and
-- RemoveKeyAtIndex's count (1 by default)
-- members: FloatCurve.Length, FloatCurve:GetKeyAtIndex, FloatCurve:GetKeyIndicesAtTime, FloatCurve:GetKeys
-- members: FloatCurve:GetValueAtTime, FloatCurve:InsertKey, FloatCurve:RemoveKeyAtIndex, FloatCurve:SetKeys
local Linear = Enum.KeyInterpolationMode.Linear
local Constant = Enum.KeyInterpolationMode.Constant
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

local Curve = Instance.new("FloatCurve")
print("length-new " .. P.num(Curve.Length))
-- an empty curve: "the lesser of either 1 or the curve length" (0) and "the curve length" (0)
print("indices-empty " .. Pair(Curve:GetKeyIndicesAtTime(0)))
print("keys-empty " .. P.num(#Curve:GetKeys()))

-- "the first value is true if a key was added or false if a previous key was replaced; the second value is the index"
print("insert-first " .. Pair(Curve:InsertKey(FloatCurveKey.new(2, 10, Linear))))
print("insert-before " .. Pair(Curve:InsertKey(FloatCurveKey.new(0, 0, Linear))))
print("insert-between " .. Pair(Curve:InsertKey(FloatCurveKey.new(1, 4, Constant))))
print("insert-replace " .. Pair(Curve:InsertKey(FloatCurveKey.new(1, 6, Linear))))
print("length-three " .. P.num(Curve.Length))
-- a copy of all the keys, sorted by time
print("keys-times " .. Times(Curve:GetKeys()))
print("key-at-2 " .. P.num(Curve:GetKeyAtIndex(2).Time) .. " " .. P.num(Curve:GetKeyAtIndex(2).Value))
-- GetKeyAtIndex returns a copy: changing it leaves the curve's key alone
local Copy = Curve:GetKeyAtIndex(3)
Copy.Value = 99
print("key-copy " .. P.num(Curve:GetKeyAtIndex(3).Value))

-- last key at or before time, first key at or after it
print("indices-between " .. Pair(Curve:GetKeyIndicesAtTime(1.5)))
print("indices-on-key " .. Pair(Curve:GetKeyIndicesAtTime(1)))
print("indices-first-key " .. Pair(Curve:GetKeyIndicesAtTime(0)))
-- before the first key: no key at or before, so "the lesser of either 1 or the curve length" (1)
print("indices-before " .. Pair(Curve:GetKeyIndicesAtTime(-1)))
-- past the last key: no key at or after, so "the curve length" (3)
print("indices-after " .. Pair(Curve:GetKeyIndicesAtTime(5)))

-- on a key, the curve evaluates to the key's value; a Linear segment interpolates linearly to the next key
print("value-on-key " .. P.num(Curve:GetValueAtTime(0)))
print("value-linear " .. P.num(Curve:GetValueAtTime(0.5)))
print("value-linear-2 " .. P.num(Curve:GetValueAtTime(1.5)))
local Steps = Instance.new("FloatCurve")
Steps:InsertKey(FloatCurveKey.new(0, 3, Constant))
Steps:InsertKey(FloatCurveKey.new(1, 7, Constant))
-- "The segment starting at this key will constantly evaluate to the value set at this key."
print("value-constant " .. P.num(Steps:GetValueAtTime(0.5)))
print("value-constant-end " .. P.num(Steps:GetValueAtTime(1)))

-- Length is read-only
print("length-write " .. (if pcall(function()
	(Curve :: any).Length = 7
end) then "ok" else "error") .. " " .. P.num(Curve.Length))

-- SetKeys sorts the keys, drops keys at duplicated times, returns how many it inserted, and removes the old keys first
local Count = Curve:SetKeys({
	FloatCurveKey.new(3, 1, Linear),
	FloatCurveKey.new(-1, 2, Linear),
	FloatCurveKey.new(3, 5, Linear),
	FloatCurveKey.new(0.5, 8, Linear),
})
print("setkeys-count " .. P.num(Count))
print("setkeys-length " .. P.num(Curve.Length))
print("setkeys-times " .. Times(Curve:GetKeys()))
print("setkeys-empty " .. P.num(Curve:SetKeys({})) .. " " .. P.num(Curve.Length))

-- RemoveKeyAtIndex removes count keys (1 by default) from startingIndex and returns how many it removed
Curve:SetKeys({
	FloatCurveKey.new(0, 0, Linear),
	FloatCurveKey.new(1, 1, Linear),
	FloatCurveKey.new(2, 2, Linear),
	FloatCurveKey.new(3, 3, Linear),
	FloatCurveKey.new(4, 4, Linear),
})
print("remove-default " .. P.num(Curve:RemoveKeyAtIndex(1)) .. " " .. Times(Curve:GetKeys()))
print("remove-two " .. P.num(Curve:RemoveKeyAtIndex(2, 2)) .. " " .. Times(Curve:GetKeys()))
print("remove-past-end " .. P.num(Curve:RemoveKeyAtIndex(1, 10)) .. " " .. P.num(Curve.Length))
