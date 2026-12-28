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
local Holders = {
	{ "cellPad", function(root) Grid(root) local h = Box(root, "H", UDim2.fromOffset(120, 130)) Pad(h) return h end },
	{ "ratioPad", function(root) local h = Box(root, "H", UDim2.fromOffset(120, 80)) Ratio(h) Pad(h) return h end },
	{ "ratioCellPad", function(root) Grid(root) local h = Box(root, "H", UDim2.fromOffset(120, 130)) Ratio(h) Pad(h) return h end },
	{ "ratioCellSmall", function(root) Grid(root) local h = Box(root, "H", UDim2.fromOffset(20, 30)) Ratio(h) return h end },
	{ "mostCell", function(root) Grid(root) local h = Box(root, "H", UDim2.fromOffset(120, 130)) Put("UISizeConstraint", { MaxSize = Vector2.new(60, 50) }, h) return h end },
	{ "across", function(root) List(root, true, Flex.Fill, None) return Box(root, "H", UDim2.fromOffset(500, 100)) end },
	{ "acrossGrown", function(root) List(root, true, Flex.Fill, None) return Box(root, "H", UDim2.fromOffset(120, 100)) end },
	{ "acrossRow", function(root) List(root, false, Flex.Fill, None) return Box(root, "H", UDim2.fromOffset(120, 500)) end },
	{ "along", function(root) List(root, false, None, Flex.Fill) return Box(root, "H", UDim2.fromOffset(500, 100)) end },
	{ "alongGrown", function(root) List(root, false, None, Flex.Fill) return Box(root, "H", UDim2.fromOffset(120, 100)) end },
	{ "alongDown", function(root) List(root, true, None, Flex.Fill) return Box(root, "H", UDim2.fromOffset(120, 530)) end },
	{ "autoRatio", function(root) local o = Box(root, "O", UDim2.new(), { AutomaticSize = Auto.XY }) local h = Box(o, "H", UDim2.fromOffset(120, 80)) Ratio(h) return h end },
	{ "autoCell", function(root) local o = Box(root, "O", UDim2.fromOffset(200, 0), { AutomaticSize = Auto.Y }) Grid(o) return Box(o, "H", UDim2.fromOffset(120, 130)) end },
	{ "autoMost", function(root) local o = Box(root, "O", UDim2.new(), { AutomaticSize = Auto.XY }) local h = Box(o, "H", UDim2.fromOffset(120, 130)) Put("UISizeConstraint", { MaxSize = Vector2.new(60, 50) }, h) return h end },
	{ "listRatio", function(root) List(root, false, None, None) local h = Box(root, "H", UDim2.fromOffset(120, 80)) Ratio(h) return h end },
	{ "autoList", function(root) local o = Box(root, "O", UDim2.new(), { AutomaticSize = Auto.XY }) List(o, false, None, None) local h = Box(o, "H", UDim2.fromOffset(120, 80)) Ratio(h) return h end },
}
local Kinds = {
	{ "XY", function(h) return Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) end },
	{ "Placed", function(h) return Box(h, "A", UDim2.fromScale(0.5, 0.5), { AutomaticSize = Auto.XY, Position = UDim2.fromScale(0.5, 0.5), AnchorPoint = Vector2.new(0.5, 0.5) }) end },
	{ "Most", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) Put("UISizeConstraint", { MaxSize = Vector2.new(70, 1000) }, a) return a end },
	{ "Ratio", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) Ratio(a, 0.5) return a end },
	{ "Scaled", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) Put("UIScale", { Scale = 0.5 }, a) return a end },
	{ "Held", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) Box(a, "C", UDim2.fromScale(1, 0.5)) return a end },
	{ "HeldY", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.Y }) Box(a, "C", UDim2.fromScale(0.5, 1)) return a end },
	{ "HeldSmall", function(h) local a = Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) Box(a, "C", UDim2.fromOffset(10, 10)) return a end },
	{ "Words", function(h) return Box(h, "A", UDim2.fromScale(1, 0), { AutomaticSize = Auto.Y, TextWrapped = true, TextSize = 14, FontFace = Face, Text = "Some words that go on for more than a line of this" }, "TextLabel") end },
	{ "WordsX", function(h) return Box(h, "A", UDim2.fromScale(0, 1), { AutomaticSize = Auto.X, TextWrapped = true, TextSize = 14, FontFace = Face, Text = "Some words that go on for more than a line of this" }, "TextLabel") end },
	{ "Label", function(h) return Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY, TextSize = 14, FontFace = Face, Text = "Hi" }, "TextLabel") end },
	{ "Listed", function(h) List(h, false, None, None) Box(h, "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.X }) return Box(h, "B", UDim2.fromScale(0.5, 0.5), { AutomaticSize = Auto.Y }) end },
	{ "Foldered", function(h) return Box(Put("Folder", {}, h), "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) end },
	{ "Deep", function(h) return Box(Box(h, "P", UDim2.fromScale(1, 1)), "A", UDim2.fromScale(1, 1), { AutomaticSize = Auto.XY }) end },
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
