-- FloatCurveKey, RotationCurveKey and ValueCurveKey as Roblox's reference states them: the constructors' time, value
-- and default interpolation (Cubic for float and rotation keys, Constant for value keys), tangents left unset (nil)
-- on float and value keys, RightTangent settable only on a cubic key (a runtime error otherwise) and cleared when the
-- interpolation leaves Cubic, and LeftTangent settable on a key of any interpolation
-- members: FloatCurveKey.new, FloatCurveKey.Interpolation
-- members: FloatCurveKey.LeftTangent, FloatCurveKey.RightTangent
-- members: RotationCurveKey.new, RotationCurveKey.Interpolation
-- members: RotationCurveKey.LeftTangent, RotationCurveKey.RightTangent
-- members: ValueCurveKey.new, ValueCurveKey.Interpolation
-- members: ValueCurveKey.LeftTangent, ValueCurveKey.RightTangent
-- not counted (only type, existence, no-error or a read-back): FloatCurveKey.Time, FloatCurveKey.Value, RotationCurveKey.Time, RotationCurveKey.Value, ValueCurveKey.Time, ValueCurveKey.Value
local function Tangents(Key)
	return tostring(Key.LeftTangent) .. " " .. tostring(Key.RightTangent)
end
local function TrySet(Key, Name, Value)
	local Ok = pcall(function()
		Key[Name] = Value
	end)
	return if Ok then "ok " .. tostring(Key[Name]) else "error " .. tostring(Key[Name])
end

-- FloatCurveKey: interpolation defaults to Cubic; LeftTangent and RightTangent default to nil
local Float = FloatCurveKey.new(1.5, 4)
print("float-new " .. P.num(Float.Time) .. " " .. P.num(Float.Value) .. " " .. Float.Interpolation.Name)
print("float-tangents-default " .. Tangents(Float))
print("float-type " .. typeof(Float))
local FloatLinear = FloatCurveKey.new(2, -3, Enum.KeyInterpolationMode.Linear)
print("float-new-linear " .. P.num(FloatLinear.Time) .. " " .. P.num(FloatLinear.Value) .. " " .. FloatLinear.Interpolation.Name)
-- RightTangent "can only be set when Interpolation is Cubic"
print("float-right-on-cubic " .. TrySet(Float, "RightTangent", 0.5))
print("float-left-on-cubic " .. TrySet(Float, "LeftTangent", -2))
print("float-right-on-linear " .. TrySet(FloatLinear, "RightTangent", 0.5))
print("float-right-on-constant " .. TrySet(FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Constant), "RightTangent", 1))
-- LeftTangent "can be set on a key with any interpolation mode"
print("float-left-on-linear " .. TrySet(FloatLinear, "LeftTangent", 0.25))
print("float-left-on-constant " .. TrySet(FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Constant), "LeftTangent", 3))
-- "Changing this property to a non-cubic mode automatically clears the RightTangent of this key"
local FloatCleared = FloatCurveKey.new(0, 1)
FloatCleared.RightTangent = 2
FloatCleared.LeftTangent = 1
FloatCleared.Interpolation = Enum.KeyInterpolationMode.Linear
print("float-interp-clears-right " .. FloatCleared.Interpolation.Name .. " " .. Tangents(FloatCleared))

-- RotationCurveKey: interpolation defaults to Cubic, Value is the given CFrame's rotation (compared within 1e-5)
local function Near(A, B)
	local X, Y = { A:GetComponents() }, { B:GetComponents() }
	for Index = 1, 12 do
		if math.abs(X[Index] - Y[Index]) > 1e-5 then
			return false
		end
	end
	return true
end
local Rotation = CFrame.fromMatrix(Vector3.zero, Vector3.zAxis, Vector3.yAxis, -Vector3.xAxis)
local RotationKey = RotationCurveKey.new(2, Rotation)
print("rotation-new " .. P.num(RotationKey.Time) .. " " .. RotationKey.Interpolation.Name .. " " .. typeof(RotationKey.Value))
print("rotation-value " .. tostring(Near(RotationKey.Value, Rotation)))
local RotationConstant = RotationCurveKey.new(0.5, CFrame.identity, Enum.KeyInterpolationMode.Constant)
print("rotation-new-constant " .. P.num(RotationConstant.Time) .. " " .. RotationConstant.Interpolation.Name .. " " .. tostring(Near(RotationConstant.Value, CFrame.identity)))
print("rotation-type " .. typeof(RotationKey))
-- (unassigned tangents: the page says both "Defaults to 0" and "Returns nil if the tangent has not been explicitly
-- assigned", so no line reads them)
print("rotation-right-on-cubic " .. TrySet(RotationKey, "RightTangent", 0.5))
print("rotation-right-on-constant " .. (TrySet(RotationConstant, "RightTangent", 0.5):match("^%a+")))
print("rotation-left-on-constant " .. TrySet(RotationConstant, "LeftTangent", 0.75))
local RotationCleared = RotationCurveKey.new(0, CFrame.identity)
RotationCleared.RightTangent = 2
RotationCleared.Interpolation = Enum.KeyInterpolationMode.Constant
print("rotation-interp-clears-right " .. RotationCleared.Interpolation.Name .. " " .. tostring(RotationCleared.RightTangent))

-- ValueCurveKey: interpolation defaults to Constant; tangents default to nil
local Value = ValueCurveKey.new(3, "text")
print("value-new " .. P.num(Value.Time) .. " " .. tostring(Value.Value) .. " " .. Value.Interpolation.Name)
print("value-tangents-default " .. Tangents(Value))
print("value-type " .. typeof(Value))
local ValueVector = ValueCurveKey.new(0.25, Vector2.new(1, 2), Enum.KeyInterpolationMode.Cubic)
print("value-new-cubic " .. P.num(ValueVector.Time) .. " " .. typeof(ValueVector.Value) .. " " .. P.nums(ValueVector.Value.X, ValueVector.Value.Y) .. " " .. ValueVector.Interpolation.Name)
print("value-new-number " .. P.num(ValueCurveKey.new(1, 42).Value) .. " " .. tostring(ValueCurveKey.new(1, true).Value))
print("value-right-on-constant " .. TrySet(Value, "RightTangent", 1))
print("value-left-on-constant " .. TrySet(Value, "LeftTangent", 1))
print("value-right-on-cubic " .. TrySet(ValueVector, "RightTangent", 0.5))
ValueVector.Interpolation = Enum.KeyInterpolationMode.Linear
print("value-interp-clears-right " .. ValueVector.Interpolation.Name .. " " .. tostring(ValueVector.RightTangent))
