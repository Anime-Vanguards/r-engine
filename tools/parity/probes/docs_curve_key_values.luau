-- What a curve key's Time and Value do in a curve, as Roblox's reference states them (expected/docs_curve_key_values.txt names
-- the pages): the curve reads the key's Value at its Time, keys are ordered by Time, and the highest Time is the curve's Length
-- members: FloatCurveKey.Time, FloatCurveKey.Value, RotationCurveKey.Time, RotationCurveKey.Value
-- (a ValueCurveKey in a ValueCurve: docs_value_curve_key_conflict.luau)
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Linear = Enum.KeyInterpolationMode.Linear
Show("float", function()
	local Curve = Instance.new("FloatCurve")
	Curve:SetKeys({ FloatCurveKey.new(2, -3, Linear), FloatCurveKey.new(0.5, 4, Linear) })
	local First = Curve:GetKeyAtIndex(1)
	return `first {P.num(First.Time)} {P.num(First.Value)}, at 0.5 {P.num(Curve:GetValueAtTime(0.5))}, at 2 {P.num(Curve:GetValueAtTime(2))}`
end)
Show("rotation", function()
	local Curve = Instance.new("RotationCurve")
	local Turned = CFrame.fromMatrix(Vector3.zero, Vector3.zAxis, Vector3.yAxis, -Vector3.xAxis)
	Curve:InsertKey(RotationCurveKey.new(2, Turned, Linear))
	Curve:InsertKey(RotationCurveKey.new(0.5, CFrame.identity, Linear))
	local function Is(Frame, Other)
		return Frame:FuzzyEq(Other, 1e-4)
	end
	local First = Curve:GetKeyAtIndex(1)
	return `first {P.num(First.Time)} {Is(First.Value, CFrame.identity)}, at 0.5 {Is(Curve:GetValueAtTime(0.5), CFrame.identity)}, at 2 {Is(Curve:GetValueAtTime(2), Turned)}`
end)
