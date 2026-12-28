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
local Of = UDim2.fromOffset
local Holders = {
	{ "XY0", Auto.XY, Of(0, 0) }, { "X0", Auto.X, Of(0, 60) }, { "Y0", Auto.Y, Of(90, 0) },
	{ "XYown", Auto.XY, Of(90, 60) }, { "Xown", Auto.X, Of(90, 60) }, { "Yown", Auto.Y, Of(90, 60) }, { "XYscaled", Auto.XY, UDim2.fromScale(0.5, 0.25) },
	{ "Xscaled", Auto.X, UDim2.fromScale(0, 0.25) }, { "Yscaled", Auto.Y, UDim2.fromScale(0.5, 0) }, { "None", Auto.None, Of(90, 60) },
}
local Kinds = {
	{ "Plain", function() end },
	{ "Held", function(h) Box(h, "A", Of(130, 110)) end },
	{ "HeldSmall", function(h) Box(h, "A", Of(20, 10)) end },
	{ "HeldShare", function(h) Box(h, "A", UDim2.fromScale(0.5, 0.5), { AutomaticSize = Auto.XY }) end },
	{ "Auto", function(h) h.AutomaticSize = Auto.XY Box(h, "A", Of(50, 35)) end },
	{ "AutoWide", function(h) h.AutomaticSize = Auto.X Box(h, "A", Of(130, 110)) end },
	{ "Beside", function(h) Box(h.Parent, "B", Of(110, 75)) end },
	{ "Words", function(h) h.Parent.Name = "O" local w = Box(h.Parent, "B", Of(0, 0), { AutomaticSize = Auto.XY, TextSize = 14, FontFace = Face, Text = "Some words" }, "TextLabel") w.LayoutOrder = 2 end },
}
local Sizes = { { "", Of(120, 80) }, { "Full", UDim2.fromScale(1, 1) }, { "Less", Of(30, 20) } }
for _, holder in Holders do
	for _, listed in { false, true } do
		for _, tall in { false, true } do
			for _, size in Sizes do
				for _, kind in Kinds do
					local root = Box(Gui, holder[1] .. (if listed then "Listed" else "") .. (if tall then "Tall" else "") .. size[1] .. kind[1], Of(400, 300))
					local o = Box(root, "O", holder[3], { AutomaticSize = holder[2] })
					if listed then Put("UIListLayout", { FillDirection = Fill.Horizontal, SortOrder = Enum.SortOrder.LayoutOrder }, o) end
					local h = Box(o, "H", size[2])
					Put("UIAspectRatioConstraint", { AspectRatio = 1.5, AspectType = Enum.AspectType.ScaleWithParentSize, DominantAxis = if tall then Enum.DominantAxis.Height else Enum.DominantAxis.Width }, h)
					kind[2](h)
					table.insert(All, root)
				end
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
