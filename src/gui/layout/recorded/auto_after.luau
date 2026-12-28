-- What a flex list's item is once the list gave it its size: grids and text that take other lines there
local Full, Seventy = UDim2.new(1, 0, 0, 40), UDim2.new(1, 70, 0, 40)
local Long = "Which units would you like to unequip"
local function Grid(parent, size, cells)
	local box = Frame(parent, "Box", size)
	local grid = Instance.new("UIGridLayout")
	grid.CellSize = Turn2(UDim2.fromOffset(60, 10))
	grid.FillDirection = Flip and Enum.FillDirection.Vertical or Enum.FillDirection.Horizontal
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
local function In(name, options, build)
	Case(name, function(root)
		if options.text and Flip then return false end
		local row = Frame(root, "Row", UDim2.fromOffset(options.room or 400, 200))
		List(row, true)
		for index = 1, options.items or 1 do
			local item = Frame(row, "Item" .. index, UDim2.fromOffset(options.base or 0, 0), XY, { LayoutOrder = index })
			if options.list then List(item, options.list == "row") end
			Flex(item, "Custom", options.grow or 0, options.shrink or 0)
			build(item)
		end
		Frame(row, "Last", UDim2.fromOffset(40, 10), None, { LayoutOrder = 9 })
	end)
end
In("growsEight", { grow = 1 }, function(item) Grid(item, Full, 8) end)
In("growsEightLow", { grow = 1 }, function(item) Grid(item, UDim2.fromScale(1, 0), 8) end)
In("growsEightTwo", { grow = 1, items = 2 }, function(item) Grid(item, Full, 8) end)
In("growsSeventyTwo", { grow = 1, items = 2 }, function(item) Grid(item, Seventy, 8) end)
In("shrinksEight", { shrink = 1, room = 140 }, function(item) Grid(item, UDim2.new(1, 140, 0, 10), 8) end)
In("shrinksEightTwo", { shrink = 1, room = 300, items = 2 }, function(item) Grid(item, UDim2.new(1, 140, 0, 10), 8) end)
In("rowPlain", { list = "row" }, function(item) Frame(Frame(item, "Box", UDim2.new(1, 20, 0, 40)), "Label", UDim2.fromScale(1, 1)) end)
In("rowPlainEmpty", { list = "row" }, function(item) Frame(item, "Box", UDim2.new(1, 70, 0, 40)) end)
In("rowPlainSmall", { list = "row" }, function(item) Frame(Frame(item, "Box", UDim2.new(1, 20, 0, 40)), "Label", UDim2.fromOffset(30, 30)) end)
In("columnPlain", { list = "column" }, function(item) Frame(Frame(item, "Box", UDim2.new(1, 20, 0, 40)), "Label", UDim2.fromScale(1, 1)) end)
In("columnPlainEmpty", { list = "column" }, function(item) Frame(item, "Box", UDim2.new(1, 70, 0, 40)) end)
In("rowEight", { list = "row" }, function(item) Grid(item, Full, 8) end)
In("rowSeventyEight", { list = "row" }, function(item) Grid(item, UDim2.new(1, 70, 0, 10), 8) end)
In("rowHalf", { list = "row" }, function(item) Grid(item, UDim2.new(0.5, 0, 0, 10), 8) end)
In("rowGrows", { list = "row", grow = 1 }, function(item) Grid(item, Full, 8) end)
In("columnLow", { list = "column" }, function(item) Grid(item, UDim2.new(1, 0, 0, 10), 8) end)
In("wordsShrink", { text = true, shrink = 1, room = 200 }, function(item) Words(item) end)
In("wordsShrinkFull", { text = true, shrink = 1, room = 200 }, function(item) Words(item, UDim2.fromScale(1, 0), Y) end)
In("wordsShrinkWide", { text = true, shrink = 1, room = 200 }, function(item) Words(Frame(item, "Box", UDim2.new(1, 20, 0, 0), Y), UDim2.fromScale(1, 0), Y) end)
In("wordsShrinkTwo", { text = true, shrink = 1, room = 300, items = 2 }, function(item) Words(item) end)
In("wordsShrinkBase", { text = true, shrink = 1, room = 200, base = 230 }, function(item) Words(item) end)
In("wordsShrinkDeep", { text = true, shrink = 1, room = 200 }, function(item) Words(Frame(item, "Box", UDim2.new(), XY)) end)
In("wordsShrinkFixed", { text = true, shrink = 1, room = 200 }, function(item)
	Frame(item, "Box", UDim2.fromOffset(260, 10))
	Words(item)
end)
In("wordsGrow", { text = true, grow = 1, room = 240 }, function(item) Words(item) end)
In("wordsGrowFull", { text = true, grow = 1, room = 240, base = 60 }, function(item) Words(item, UDim2.fromScale(1, 0), Y) end)
In("wordsGrowTwo", { text = true, grow = 1, room = 300, items = 2 }, function(item) Words(item, UDim2.fromScale(1, 0), Y) end)
Say()
