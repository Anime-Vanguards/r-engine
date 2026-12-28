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
local Flex, Fill, Auto = Enum.UIFlexAlignment, Enum.FillDirection, Enum.AutomaticSize
local Face = Font.new("rbxasset://fonts/families/SourceSansPro.json")
local function Grid(root) Put("UIGridLayout", { CellSize = UDim2.fromOffset(105, 80), CellPadding = UDim2.new() }, root) end
local function Ratio(h, r) Put("UIAspectRatioConstraint", { AspectRatio = r or 1 }, h) end
local function Pad(h) Put("UIPadding", { PaddingLeft = UDim.new(0, 5), PaddingRight = UDim.new(0, 9), PaddingTop = UDim.new(0.1, 0) }, h) end
local function List(root, down, across, along)
	return Put("UIListLayout", { FillDirection = if down then Fill.Vertical else Fill.Horizontal, HorizontalFlex = if down then across else along, VerticalFlex = if down then along else across, SortOrder = Enum.SortOrder.Name }, root)
end
local None = Flex.None

local function Around(axes, w, h, padded)
	return function(root)
		local o = Box(root, "O", UDim2.fromOffset(w, h), { AutomaticSize = Auto[axes] })
		if padded then Pad(o) end
		return o
	end
end
local function In(outer, props)
	return function(root)
		local h = Box(outer(root), "H", UDim2.fromOffset(120, 80), props.box)
		if props.ratio then Ratio(h, props.ratio) end
		if props.tall then h.UIAspectRatioConstraint.DominantAxis = Enum.DominantAxis.Height end
		if props.grows then h.UIAspectRatioConstraint.AspectType = Enum.AspectType.ScaleWithParentSize end
		if props.pad then Pad(h) end
		if props.scale then Put("UIScale", { Scale = props.scale }, h) end
		return h
	end
end
local XY, X, Y = Around("XY", 0, 0), Around("X", 0, 90), Around("Y", 90, 0)
local Holders = {
	{ "ratioXY", In(XY, { ratio = 1 }) }, { "ratioX", In(X, { ratio = 1 }) }, { "ratioY", In(Y, { ratio = 1 }) },
	{ "wideXY", In(XY, { ratio = 3 }) }, { "wideX", In(X, { ratio = 3 }) }, { "wideY", In(Y, { ratio = 3 }) },
	{ "ratioPadXY", In(XY, { ratio = 1, pad = true }) }, { "ratioTallXY", In(XY, { ratio = 1, tall = true }) }, { "ratioGrowXY", In(XY, { ratio = 1, grows = true }) },
	{ "scaledXY", In(XY, { box = { Size = UDim2.fromScale(0.5, 0.5) }, ratio = 1 }) },
	{ "plainXY", In(XY, {}) }, { "padXY", In(XY, { pad = true }) }, { "padX", In(X, { pad = true }) }, { "padY", In(Y, { pad = true }) },
	{ "scaleXY", In(XY, { pad = true, scale = 1.5 }) }, { "scale", In(function(root) return root end, { pad = true, scale = 1.5 }) }, { "scaleRatio", In(function(root) return root end, { ratio = 1, scale = 1.5 }) },
	{ "ownXY", Around("XY", 120, 80) }, { "ownX", Around("X", 120, 80) }, { "ownY", Around("Y", 120, 80) },
	{ "ownPadXY", Around("XY", 120, 80, true) }, { "ownPadX", Around("X", 120, 80, true) }, { "ownPadY", Around("Y", 120, 80, true) },
	{ "canvas", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 80), { CanvasSize = UDim2.fromOffset(100, 200) }, "ScrollingFrame") Pad(h) return h end },
	{ "button", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 80), { Text = "" }, "TextButton") Pad(h) return h end },
	{ "group", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 80), {}, "CanvasGroup") Pad(h) return h end },
}
local Kinds = {
	{ "Fixed", function(h) Box(h, "A", UDim2.fromOffset(200, 180)) end },
	{ "FixedWide", function(h) Box(h, "A", UDim2.fromOffset(200, 20)) end },
	{ "FixedTall", function(h) Box(h, "A", UDim2.fromOffset(20, 200)) end },
	{ "FixedSmall", function(h) Box(h, "A", UDim2.fromOffset(100, 60)) end },
	{ "Full", function(h) Box(h, "A", UDim2.fromScale(1, 1)) end },
	{ "Over", function(h) Box(h, "A", UDim2.fromScale(1.5, 1.5)) end },
	{ "XY", function(h) Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) end },
	{ "X", function(h) Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) end },
	{ "Half", function(h) Box(h, "A", UDim2.fromScale(0.5, 0.5), { AutomaticSize = Auto.XY, Position = UDim2.fromScale(0.5, 0.5) }) end },
	{ "Hidden", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) Box(a, "C", UDim2.fromOffset(10, 10), { Visible = false }) end },
	{ "Label", function(h) Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY, TextSize = 14, FontFace = Face, Text = "Hi" }, "TextLabel") end },
	{ "LabelHeld", function(h) Box(Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY, TextSize = 14, FontFace = Face, Text = "Hi" }, "TextLabel"), "C", UDim2.fromOffset(10, 10)) end },
	{ "Image", function(h) Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }, "ImageLabel") end },
	{ "Padded", function(h) Pad(Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY })) end },
	{ "Words", function(h) Box(h, "A", UDim2.fromScale(1, 0), { AutomaticSize = Auto.Y, TextWrapped = true, TextSize = 14, FontFace = Face, Text = "Some words that go on for more than a line of this" }, "TextLabel") end },
	{ "Listed", function(h) List(h, false, None, None) Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) Box(h, "B", UDim2.fromScale(0.5, 0.5), { AutomaticSize = Auto.Y }) end },
	{ "ListedPlain", function(h) List(h, false, None, None) Box(h, "A", UDim2.fromScale(1, 1)) Box(h, "B", UDim2.fromOffset(40, 30)) end },
}
for _, holder in Holders do
	for _, kind in Kinds do
		local root = Box(Gui, holder[1] .. kind[1], UDim2.fromOffset(400, 300))
		kind[2](holder[2](root))
		table.insert(All, root)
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
