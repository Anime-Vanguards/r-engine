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
local function Case(name, build)
	local holder = Box(Gui, name, UDim2.fromOffset(300, 200))
	table.insert(All, { name, holder })
	build(holder)
end
local Flex, Line, Mode, Fill = Enum.UIFlexAlignment, Enum.ItemLineAlignment, Enum.UIFlexMode, Enum.FillDirection
local Full = UDim2.fromScale(1, 1)
-- what makes a list a flex list: its scaled items keep their cross size and its hidden ones have none
local function ItemsOf(holder)
	local a = Box(holder, "A", UDim2.fromOffset(40, 20))
	Put("UIScale", { Scale = 1.5 }, a)
	Box(a, "C", Full)
	local b = Box(holder, "B", UDim2.fromOffset(30, 34))
	local h = Box(holder, "H", UDim2.fromOffset(50, 22), { Visible = false })
	Box(h, "C", Full)
	return a, b, h
end
local Triggers = {
	none = function() end,
	evenly = function(list) list.HorizontalFlex = Flex.SpaceEvenly end,
	evenlyDown = function(list) list.VerticalFlex = Flex.SpaceEvenly end,
	lineStart = function(list) list.ItemLineAlignment = Line.Start end,
	wraps = function(list) list.Wraps = true end,
	itemNone = function(_, _, b) Put("UIFlexItem", { FlexMode = Mode.None }, b) end,
	itemGrow = function(_, _, b) Put("UIFlexItem", { FlexMode = Mode.Grow }, b) end,
	itemShrink = function(_, _, b) Put("UIFlexItem", { FlexMode = Mode.Shrink }, b) end,
	itemCustom = function(_, _, b) Put("UIFlexItem", { FlexMode = Mode.Custom }, b) end,
	itemEnd = function(_, _, b) Put("UIFlexItem", { ItemLineAlignment = Line.End }, b) end,
	scaledNone = function(_, a) Put("UIFlexItem", { FlexMode = Mode.None }, a) end,
	scaledGrow = function(_, a) Put("UIFlexItem", { FlexMode = Mode.Grow }, a) end,
	hiddenNone = function(_, _, _, h) Put("UIFlexItem", { FlexMode = Mode.None }, h) end,
	hiddenGrow = function(_, _, _, h) Put("UIFlexItem", { FlexMode = Mode.Grow }, h) end,
	folderGrow = function(_, a) local f = Put("Folder", {}, a.Parent) Put("UIFlexItem", {}, Box(f, "F", UDim2.fromOffset(10, 10))) end,
	insideGrow = function(_, _, b) Put("UIFlexItem", { FlexMode = Mode.Grow }, Box(b, "I", UDim2.fromOffset(10, 10))) end,
	straight = function(_, a) Put("UIFlexItem", { FlexMode = Mode.Grow }, a.Parent) end,
}
local Order = { "none", "evenly", "evenlyDown", "lineStart", "wraps", "itemNone", "itemGrow", "itemShrink", "itemCustom", "itemEnd", "scaledNone", "scaledGrow", "hiddenNone", "hiddenGrow", "folderGrow", "insideGrow", "straight" }
for _, way in { "Horizontal", "Vertical" } do
	for _, trigger in Order do
		Case(trigger .. way:sub(1, 1), function(holder)
			local list = Put("UIListLayout", { FillDirection = Fill[way], SortOrder = Enum.SortOrder.Name }, holder)
			Triggers[trigger](list, ItemsOf(holder))
		end)
	end
end
for _, trigger in { "none", "itemNone", "itemGrow", "hiddenGrow", "evenly" } do
	Case(trigger .. "Auto", function(holder)
		holder.Size, holder.AutomaticSize = UDim2.new(), Enum.AutomaticSize.XY
		local list = Put("UIListLayout", { FillDirection = Fill.Horizontal, SortOrder = Enum.SortOrder.Name }, holder)
		Triggers[trigger](list, ItemsOf(holder))
	end)
end
-- items a list stretches across, with a constraint of their own
local Kinds = {
	{ "ratio", function(item) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, item) end },
	{ "ratioTall", function(item) Put("UIAspectRatioConstraint", { AspectRatio = 0.5, DominantAxis = Enum.DominantAxis.Height }, item) end },
	{ "ratioGrow", function(item) Put("UIAspectRatioConstraint", { AspectRatio = 2, AspectType = Enum.AspectType.ScaleWithParentSize }, item) end },
	{ "most", function(item) Put("UISizeConstraint", { MaxSize = Vector2.new(60, 60) }, item) end },
	{ "least", function(item) Put("UISizeConstraint", { MinSize = Vector2.new(20, 130) }, item) end },
	{ "ratioScaled", function(item) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, item) Put("UIScale", { Scale = 1.5 }, item) end },
}
local Stretch = {
	{ "Fill", function(list, down) list[if down then "HorizontalFlex" else "VerticalFlex"] = Flex.Fill end },
	{ "Between", function(list, down) list[if down then "HorizontalFlex" else "VerticalFlex"] = Flex.SpaceBetween end },
	{ "Line", function(list) list.ItemLineAlignment = Line.Stretch end },
	{ "Item", function(_, _, item) Put("UIFlexItem", { ItemLineAlignment = Line.Stretch }, item) end },
	{ "Main", function(list, down) list[if down then "VerticalFlex" else "HorizontalFlex"] = Flex.Fill end },
	{ "Grow", function(_, _, item) Put("UIFlexItem", { FlexMode = Mode.Fill }, item) end },
	{ "Both", function(list) list.HorizontalFlex, list.VerticalFlex = Flex.Fill, Flex.Fill end },
}
for _, down in { false, true } do
	for _, kind in Kinds do
		for _, stretch in Stretch do
			for _, align in { "Start", "Center", "End" } do
				if align ~= "Start" and (stretch[1] == "Main" or stretch[1] == "Item" or stretch[1] == "Both") and kind[1] ~= "ratio" then continue end
				Case(kind[1] .. stretch[1] .. align .. (if down then "V" else "H"), function(holder)
					local list = Put("UIListLayout", { FillDirection = if down then Fill.Vertical else Fill.Horizontal, SortOrder = Enum.SortOrder.Name }, holder)
					list.HorizontalAlignment = if align == "Start" then Enum.HorizontalAlignment.Left elseif align == "End" then Enum.HorizontalAlignment.Right else Enum.HorizontalAlignment.Center
					list.VerticalAlignment = if align == "Start" then Enum.VerticalAlignment.Top elseif align == "End" then Enum.VerticalAlignment.Bottom else Enum.VerticalAlignment.Center
					local item = Box(holder, "A", UDim2.fromOffset(40, 70))
					kind[2](item)
					Box(item, "C", Full)
					Box(holder, "B", UDim2.fromOffset(100, 100))
					stretch[2](list, down, item)
				end)
			end
		end
	end
end
for _, case in All do
	local at, size = case[2].AbsolutePosition, case[2].AbsoluteSize
	local out = { string.format("%.2f %.2f", size.X, size.Y) }
	local function Add(object, prefix)
		for _, child in object:GetChildren() do
			if child:IsA("GuiObject") then
				local p, s = child.AbsolutePosition - at, child.AbsoluteSize
				table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", prefix .. child.Name, p.X, p.Y, s.X, s.Y))
				Add(child, prefix .. child.Name)
			elseif child:IsA("Folder") then
				Add(child, prefix)
			end
		end
	end
	Add(case[2], "")
	print(case[1] .. ": " .. table.concat(out, " | "))
end
