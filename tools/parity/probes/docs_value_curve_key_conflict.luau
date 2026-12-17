-- A ValueCurveKey's Time and Value in a ValueCurve, as Roblox's reference states them (expected/docs_value_curve_key_conflict.txt
-- names the pages), kept apart because r-engine keeps an older measurement that disagrees, until Studio is recorded
-- members: ValueCurveKey.Time, ValueCurveKey.Value
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Linear = Enum.KeyInterpolationMode.Linear
Show("value", function()
	local Curve = Instance.new("ValueCurve")
	Curve:SetKeys({ ValueCurveKey.new(2, 10, Linear), ValueCurveKey.new(0.5, 4, Linear) })
	local First = Curve:GetKeyAtIndex(1)
	return `first {P.num(First.Time)} {P.num(First.Value)}, at 0.5 {P.num(Curve:GetValueAtTime(0.5))}, at 2 {P.num(Curve:GetValueAtTime(2))}`
end)
