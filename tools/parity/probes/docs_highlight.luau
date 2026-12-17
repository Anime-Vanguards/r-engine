-- Highlight as Roblox's reference states it (expected/docs_highlight.txt names the page): FillTransparency's default of 0,
-- the type each property holds, the colors and transparencies the page shows written and read back, DepthMode's two
-- items, an Adornee read back and Enabled
-- members: Highlight.FillTransparency
-- not counted (only type, existence, no-error or a read-back): Highlight.Adornee, Highlight.DepthMode, Highlight.Enabled, Highlight.FillColor, Highlight.OutlineColor, Highlight.OutlineTransparency
local E = Instance.new("Highlight") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function C(Color)
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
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
-- "between the default value of 0 (opaque) and 1 (invisible)"
Line("default-FillTransparency", function()
	return F(E.FillTransparency)
end)
for _, Name in { "DepthMode", "Enabled", "FillColor", "FillTransparency", "OutlineColor", "OutlineTransparency" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
Line("enum-DepthMode", function()
	return tostring(E.DepthMode.EnumType == Enum.HighlightDepthMode)
end)
local Part = Instance.new("Part")
Line("set-Adornee", function()
	E.Adornee = Part
	return tostring(E.Adornee == Part)
end)
Line("set-Adornee nil", function()
	E.Adornee = nil
	return tostring(E.Adornee)
end)
for _, Name in { "Occluded", "AlwaysOnTop" } do
	Set("DepthMode", Name, (Enum.HighlightDepthMode :: any)[Name], function(Value)
		return Value.Name
	end)
end
Set("Enabled", "false", false, tostring)
Set("Enabled", "true", true, tostring)
-- the page's pictures: FillColor = [255, 100, 50], [0, 255, 125], [75, 150, 255]; the same for OutlineColor
for _, Name in { "FillColor", "OutlineColor" } do
	for _, RGB in { { 255, 100, 50 }, { 0, 255, 125 }, { 75, 150, 255 } } do
		Set(Name, table.concat(RGB, ","), Color3.fromRGB(RGB[1], RGB[2], RGB[3]), C)
	end
end
-- FillTransparency = 0, 0.5, 1; OutlineTransparency = 0, 1
for _, Value in { 0.5, 1, 0 } do
	Set("FillTransparency", P.num(Value), Value, F)
end
for _, Value in { 1, 0 } do
	Set("OutlineTransparency", P.num(Value), Value, F)
end
