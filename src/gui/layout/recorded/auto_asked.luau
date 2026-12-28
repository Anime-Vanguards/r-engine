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
local function Grid(root, size)
	Put("UIGridLayout", { CellSize = size, CellPadding = UDim2.new() }, root)
end
local function Asked(root) return Box(root, "H", UDim2.fromOffset(120, 130)) end
-- holders whose size isn't the one their Size asks for, and automatic things in them
local Holders = {
	{ "cell", function(root) Grid(root, UDim2.fromOffset(105, 80)) return Asked(root) end },
	{ "cellBigger", function(root) Grid(root, UDim2.fromOffset(150, 140)) return Asked(root) end },
	{ "cellScale", function(root) Grid(root, UDim2.fromScale(0.25, 0.25)) return Box(root, "H", UDim2.fromScale(0.5, 0.5)) end },
	{ "ratioWide", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 80)) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h) return h end },
	{ "ratioTall", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 180)) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h) return h end },
	{ "ratioScale", function(root) local h = Box(root, "H", UDim2.fromScale(0.5, 0.25)) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h) return h end },
	{ "ratioCell", function(root) Grid(root, UDim2.fromOffset(105, 80)) local h = Asked(root) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h) return h end },
	{ "most", function(root) local h = Asked(root) Put("UISizeConstraint", { MaxSize = Vector2.new(90, 70) }, h) return h end },
	{ "least", function(root) local h = Asked(root) Put("UISizeConstraint", { MinSize = Vector2.new(190, 170) }, h) return h end },
	{ "grown", function(root) Put("UIListLayout", { HorizontalFlex = Enum.UIFlexAlignment.Fill, VerticalFlex = Enum.UIFlexAlignment.Fill }, root) return Asked(root) end },
	{ "shrunk", function(root) Put("UIListLayout", { HorizontalFlex = Enum.UIFlexAlignment.Fill, VerticalFlex = Enum.UIFlexAlignment.Fill }, root) return Box(root, "H", UDim2.fromOffset(500, 530)) end },
	{ "nestedRatio", function(root) local o = Box(root, "O", UDim2.fromOffset(120, 80)) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, o) return Box(o, "H", UDim2.fromScale(1, 1)) end },
	{ "nestedCell", function(root) Grid(root, UDim2.fromOffset(105, 80)) local o = Box(root, "O", UDim2.fromOffset(120, 130)) return Box(o, "H", UDim2.fromScale(1, 1)) end },
	{ "scaled", function(root) local h = Asked(root) Put("UIScale", { Scale = 1.5 }, h) return h end },
	{ "ratioScaled", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 80)) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h) Put("UIScale", { Scale = 1.5 }, h) return h end },
	{ "plain", Asked },
}
local Auto = Enum.AutomaticSize
local Face = Font.new("rbxasset://fonts/families/SourceSansPro.json")
local Kinds = {
	{ "X", function(h) return Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) end },
	{ "Y", function(h) return Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.Y }) end },
	{ "XY", function(h) return Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) end },
	{ "Half", function(h) return Box(h, "A", UDim2.fromScale(0.5, 0.5), { AutomaticSize = Auto.XY }) end },
	{ "Button", function(h) return Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X, Text = "" }, "TextButton") end },
	{ "Held", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) Box(a, "C", UDim2.fromScale(1, 0.5)) Box(a, "D", UDim2.fromOffset(30, 10)) return a end },
	{ "Listed", function(h) local a = Box(h, "A", UDim2.fromScale(1, 0), { AutomaticSize = Auto.Y }) Put("UIListLayout", {}, a) Box(a, "C", UDim2.fromScale(1, 0.5)) Box(a, "D", UDim2.fromOffset(30, 10)) return a end },
	{ "Words", function(h) return Box(h, "A", UDim2.fromScale(1, 0), { AutomaticSize = Auto.Y, TextWrapped = true, TextSize = 14, FontFace = Face, Text = "Some words that go on for more than a line of this" }, "TextLabel") end },
	{ "WordsX", function(h) return Box(h, "A", UDim2.fromScale(0, 1), { AutomaticSize = Auto.X, TextWrapped = true, TextSize = 14, FontFace = Face, Text = "Some words that go on for more than a line of this" }, "TextLabel") end },
	-- (a scaled label that wraps, automatic across, in an automatic frame)
	{ "Scaled", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) Box(a, "C", UDim2.fromScale(0.25, 0.5), { Position = UDim2.fromOffset(0, 8), AutomaticSize = Auto.X, TextScaled = true, TextWrapped = true, FontFace = Face, Text = "Legendary" }, "TextLabel") return a end },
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
