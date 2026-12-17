-- Explosion as Roblox's reference states it (expected/docs_explosion.txt names the page), on an Explosion never
-- parented (parented while running, it sets off): the type each property holds, BlastRadius across 0 to 100,
-- DestroyJointRadiusPercent's example of 0.5 and its ends, a BlastPressure of 0, ExplosionType's items, a Position read
-- back, TimeScale's named values and Visible
-- not counted (only type, existence, no-error or a read-back): Explosion.BlastPressure, Explosion.BlastRadius, Explosion.DestroyJointRadiusPercent, Explosion.ExplosionType, Explosion.Position, Explosion.TimeScale, Explosion.Visible
local E = Instance.new("Explosion") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Set(Name, Label, Value, Show)
	Line("set-" .. Name .. (if Label then " " .. Label else ""), function()
		E[Name] = Value
		return Show(E[Name])
	end)
end
for _, Name in { "BlastPressure", "BlastRadius", "DestroyJointRadiusPercent", "ExplosionType", "Position", "TimeScale", "Visible" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
Line("enum-ExplosionType", function()
	return tostring(E.ExplosionType.EnumType == Enum.ExplosionType)
end)
-- "Setting BlastPressure to 0 eliminates the effect of the explosion"
Set("BlastPressure", "0", 0, F)
Set("BlastPressure", "500000", 500000, F)
-- "This property accepts any value between 0 and 100"
for _, Value in { 0, 4, 100 } do
	Set("BlastRadius", P.num(Value), Value, F)
end
-- "between 0 and 1"; "if BlastRadius is set to 100 and DestroyJointRadiusPercent is set to 0.5"
for _, Value in { 0, 0.5, 1 } do
	Set("DestroyJointRadiusPercent", P.num(Value), Value, F)
end
-- "NoCraters - Explosions will not damage Terrain"; "Craters - Explosions will create craters in Terrain"
for _, Name in { "Craters", "NoCraters" } do
	Set("ExplosionType", Name, (Enum.ExplosionType :: any)[Name], function(Value)
		return Value.Name
	end)
end
Set("Position", nil, Vector3.new(10, 20, -30), function(Value)
	return F(Value.X) .. " " .. F(Value.Y) .. " " .. F(Value.Z)
end)
-- "At 1 it runs at normal speed, at 0.5 it runs at half speed, and at 0 it freezes time"
for _, Value in { 0, 0.5, 1 } do
	Set("TimeScale", P.num(Value), Value, F)
end
Set("Visible", "false", false, tostring)
Set("Visible", "true", true, tostring)
