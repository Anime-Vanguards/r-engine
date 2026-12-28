-- Items that lay out a grid of their own, and list items with a Position
local Long = "Which units would you like to unequip"
local function Grid(box, cells, props)
	local grid = Instance.new("UIGridLayout")
	grid.CellSize = Turn2(UDim2.fromOffset(60, 10))
	grid.FillDirection = Flip and Enum.FillDirection.Vertical or Enum.FillDirection.Horizontal
	for key, value in props or {} do grid[key] = value end
	grid.Parent = box
	for _ = 1, cells do Frame(box, "Cell", UDim2.new()) end
	return box
end
local function Words(parent, size, auto, props)
	local label = Instance.new("TextLabel")
	label.Name, label.Size, label.AutomaticSize = "Words", size or UDim2.new(), auto or XY
	label.Font, label.TextSize, label.TextWrapped, label.Text = Enum.Font.SourceSans, 18, true, Long
	for key, value in props or {} do label[key] = value end
	label.Parent = parent
	return label
end
local function Item(name, room, size, auto, options)
	Case(name, function(root)
		local row = Frame(root, "Row", UDim2.fromOffset(room, 100))
		List(row, true)
		for index = 1, options.items or 1 do
			local item = Grid(Frame(row, "Item", size, auto, { LayoutOrder = index }), options.cells or 8)
			if options.pad then Pad(item, 7, 13) end
			if options.mode ~= "none" then Flex(item, "Custom", options.grow or 0, options.shrink or 0) end
		end
		Frame(row, "Last", UDim2.fromOffset(40, 10), None, { LayoutOrder = 9 })
	end)
end
Item("gridItem", 400, UDim2.new(), XY, {})
Item("gridItemThree", 400, UDim2.new(), XY, { cells = 3 })
Item("gridItemPad", 400, UDim2.new(), XY, { pad = true })
Item("gridItemBase", 400, UDim2.fromOffset(150, 0), XY, {})
Item("gridItemScaled", 400, UDim2.fromScale(0.5, 0), XY, {})
Item("gridItemX", 400, UDim2.fromOffset(0, 40), X, {})
Item("gridItemShrinks", 200, UDim2.new(), XY, { shrink = 1 })
Item("gridItemShrinksTwo", 300, UDim2.new(), XY, { shrink = 1, items = 2 })
Item("gridItemGrows", 400, UDim2.new(), XY, { grow = 1 })
Item("gridItemGrowsTwo", 400, UDim2.new(), XY, { grow = 1, items = 2 })
Item("gridItemFixed", 200, UDim2.fromOffset(300, 0), Y, { shrink = 1 })
Item("gridItemFixedGrows", 400, UDim2.fromOffset(100, 0), Y, { grow = 1 })
Item("gridItemPlain", 400, UDim2.new(), XY, { mode = "none" })
local function At(name, position, anchor, nested)
	Case(name, function(root)
		if Flip then return false end
		local room = Frame(root, "Room", UDim2.fromOffset(200, 200))
		local holder = nested and Frame(room, "Holder", UDim2.new(), XY) or room
		List(holder, false)
		Words(holder, nil, nil, { Position = position, AnchorPoint = Vector2.new(anchor or 0, 0) })
	end)
end
At("listedHalf", UDim2.fromScale(0.5, 0))
At("listedOffset", UDim2.fromOffset(80, 0))
At("listedEnd", UDim2.fromScale(1, 0), 1)
At("listedHalfAuto", UDim2.fromScale(0.5, 0), 0, true)
At("listedOffsetAuto", UDim2.fromOffset(80, 0), 0, true)
At("listedEndAuto", UDim2.fromScale(1, 0), 1, true)
Say()
