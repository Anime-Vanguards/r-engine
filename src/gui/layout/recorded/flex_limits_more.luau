local All = {}
local function Put(class, props, parent)
	local made = Instance.new(class)
	for key, value in props do made[key] = value end
	made.Parent = parent
	return made
end
local function Box(parent, name, size, props, class)
	local box = Put(class or "Frame", { Name = name, Size = size }, nil)
	for key, value in props or {} do box[key] = value end
	box.Parent = parent
	return box
end
local Flex, Line, Mode, Fill, Auto = Enum.UIFlexAlignment, Enum.ItemLineAlignment, Enum.UIFlexMode, Enum.FillDirection, Enum.AutomaticSize
local Face = Font.new("rbxasset://fonts/families/SourceSansPro.json")
local function Ratio(h, r, props)
	local made = Put("UIAspectRatioConstraint", { AspectRatio = r or 1 }, nil)
	for key, value in props or {} do made[key] = value end
	made.Parent = h
	return h
end
local function Limit(h, least, most) Put("UISizeConstraint", { MinSize = least or Vector2.zero, MaxSize = most or Vector2.new(math.huge, math.huge) }, h) return h end
local function Grow(h, props) Put("UIFlexItem", props or { FlexMode = Mode.Grow }, h) return h end
local Holders = {
	{ "Box", function(root) return Box(root, "H", UDim2.fromOffset(300, 120)) end },
	{ "Padded", function(root) local h = Box(root, "H", UDim2.fromOffset(300, 120)) Put("UIPadding", { PaddingLeft = UDim.new(0, 10), PaddingTop = UDim.new(0, 20) }, h) return h end },
	{ "AutoX", function(root) return Box(root, "H", UDim2.fromOffset(0, 120), { AutomaticSize = Auto.X }) end },
	{ "AutoY", function(root) return Box(root, "H", UDim2.fromOffset(300, 0), { AutomaticSize = Auto.Y }) end },
	{ "AutoXY", function(root) return Box(root, "H", UDim2.new(), { AutomaticSize = Auto.XY }) end },
}
local Lists = {
	{ "Fill", function(list, down) list[if down then "HorizontalFlex" else "VerticalFlex"] = Flex.Fill end },
	{ "Between", function(list, down) list[if down then "HorizontalFlex" else "VerticalFlex"] = Flex.SpaceBetween end },
	{ "Along", function(list, down) list[if down then "VerticalFlex" else "HorizontalFlex"] = Flex.Fill end },
	{ "Both", function(list) list.HorizontalFlex, list.VerticalFlex = Flex.Fill, Flex.Fill end },
	{ "Wrap", function(list, down) list.Wraps = true list[if down then "HorizontalFlex" else "VerticalFlex"] = Flex.Fill end },
	{ "Line", function(list) list.ItemLineAlignment = Line.Stretch end },
}
local Items = {
	{ "ratio", function(h) Ratio(Box(h, "A", UDim2.fromOffset(50, 70)), 1.5) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "ratioFull", function(h) Ratio(Box(h, "A", UDim2.fromScale(1, 1)), 1.5) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "ratioTwo", function(h) Ratio(Box(h, "A", UDim2.fromOffset(50, 70)), 1.5) Ratio(Box(h, "B", UDim2.fromOffset(90, 60)), 0.75) Box(h, "C", UDim2.fromOffset(200, 60)) end },
	{ "ratioLimit", function(h) Limit(Ratio(Box(h, "A", UDim2.fromOffset(50, 70)), 1.5), nil, Vector2.new(80, 45)) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "ratioLeast", function(h) Limit(Ratio(Box(h, "A", UDim2.fromOffset(50, 70)), 1.5), Vector2.new(100, 30)) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "ratioGrow", function(h) Grow(Ratio(Box(h, "A", UDim2.fromOffset(50, 70)), 1.5)) Grow(Box(h, "B", UDim2.fromOffset(60, 40))) end },
	{ "ratioParent", function(h) Ratio(Box(h, "A", UDim2.fromOffset(50, 70)), 1.5, { AspectType = Enum.AspectType.ScaleWithParentSize, DominantAxis = Enum.DominantAxis.Height }) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "ratioAuto", function(h) local a = Ratio(Box(h, "A", UDim2.fromOffset(50, 20), { AutomaticSize = Auto.XY }), 1.5) Box(a, "C", UDim2.fromOffset(65, 30)) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "ratioText", function(h) Ratio(Box(h, "A", UDim2.fromOffset(50, 20), { AutomaticSize = Auto.X, TextSize = 14, FontFace = Face, Text = "Some words here" }, "TextLabel"), 2) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "limitScaled", function(h) Put("UIScale", { Scale = 1.5 }, Limit(Box(h, "A", UDim2.fromOffset(50, 70)), Vector2.new(60, 0), Vector2.new(80, 45))) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "limitAuto", function(h) local a = Limit(Box(h, "A", UDim2.fromOffset(50, 20), { AutomaticSize = Auto.XY }), nil, Vector2.new(60, 35)) Box(a, "C", UDim2.fromOffset(65, 50)) Box(h, "B", UDim2.fromOffset(60, 40)) end },
	{ "endItem", function(h) Grow(Limit(Box(h, "A", UDim2.fromOffset(50, 70)), nil, Vector2.new(80, 45)), { ItemLineAlignment = Line.End }) Grow(Ratio(Box(h, "B", UDim2.fromOffset(60, 40)), 1), { ItemLineAlignment = Line.Center }) end },
}
for _, holder in Holders do
	for _, list in Lists do
		for _, down in { false, true } do
			for _, item in Items do
				local root = Box(Gui, item[1] .. list[1] .. (if down then "V" else "H") .. holder[1], UDim2.fromOffset(400, 200))
				local h = holder[2](root)
				local made = Put("UIListLayout", { FillDirection = if down then Fill.Vertical else Fill.Horizontal, SortOrder = Enum.SortOrder.Name, Padding = UDim.new(0, 4), HorizontalAlignment = Enum.HorizontalAlignment.Center, VerticalAlignment = Enum.VerticalAlignment.Bottom }, h)
				item[2](h)
				list[2](made, down)
				table.insert(All, root)
			end
		end
	end
end
for _, root in All do
	local at = root.AbsolutePosition
	local out = {}
	for _, child in root:GetDescendants() do
		if child:IsA("GuiObject") then
			local p, s = child.AbsolutePosition - at, child.AbsoluteSize
			table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, p.X, p.Y, s.X, s.Y))
		end
	end
	print(root.Name .. ": " .. table.concat(out, " | "))
end
