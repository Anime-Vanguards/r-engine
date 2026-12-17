-- Vector3Curve as Roblox's reference states it (expected/docs_vector3_curve.txt names the pages): X, Y and Z return
-- the first FloatCurve child of that name, and an empty FloatCurve when there is none; GetValueAtTime samples the
-- three channels as an array, nil for a missing channel or one with no keys
-- members: Vector3Curve:GetValueAtTime, Vector3Curve:X, Vector3Curve:Y, Vector3Curve:Z
local Constant = Enum.KeyInterpolationMode.Constant
local Linear = Enum.KeyInterpolationMode.Linear
local function Show(Values)
	return tostring(Values[1]) .. " " .. tostring(Values[2]) .. " " .. tostring(Values[3])
end

local Curve = Instance.new("Vector3Curve")
-- "If a channel curve is missing or no key is found in the curve, the channel is evaluated as nil."
print("value-no-channels " .. Show(Curve:GetValueAtTime(0)))
print("value-type " .. typeof(Curve:GetValueAtTime(0)))

-- "the first child instance of type FloatCurve named X"
local XCurve = Instance.new("FloatCurve")
XCurve.Name = "X"
XCurve.Parent = Curve
local Decoy = Instance.new("Folder")
Decoy.Name = "Y"
Decoy.Parent = Curve
local YCurve = Instance.new("FloatCurve")
YCurve.Name = "Y"
YCurve.Parent = Curve
print("x-child " .. tostring(Curve:X() == XCurve))
print("y-skips-folder " .. tostring(Curve:Y() == YCurve))
-- "If none is found, an empty FloatCurve is created."
local ZCurve = Curve:Z()
print("z-created " .. ZCurve.ClassName .. " " .. P.num(ZCurve.Length))

-- X has keys, Y has none: X is sampled and Y evaluates to nil
XCurve:InsertKey(FloatCurveKey.new(0, 3, Constant))
XCurve:InsertKey(FloatCurveKey.new(1, 5, Constant))
local Sample = Curve:GetValueAtTime(0.5)
print("value-x-only " .. P.num(Sample[1]) .. " " .. tostring(Sample[2]))
YCurve:InsertKey(FloatCurveKey.new(0, 0, Linear))
YCurve:InsertKey(FloatCurveKey.new(2, 8, Linear))
Sample = Curve:GetValueAtTime(1)
print("value-xy " .. P.num(Sample[1]) .. " " .. P.num(Sample[2]))
