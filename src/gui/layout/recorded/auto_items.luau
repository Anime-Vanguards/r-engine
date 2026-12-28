local function Case(name, build)
	for _, flip in { false, true } do
		Flip = flip
		local root = Frame(Gui, name .. (flip and "Down" or "Right"), UDim2.fromOffset(600, 480))
		if build(root) == false then root:Destroy() else table.insert(Cases, { root, flip }) end
	end
end
-- Items that take another size across their list once the list gave them their size along it, and grids in lists
local Long = "Which units would you like to unequip"
local function Grid(parent, size, cells, props)
	local box = Frame(parent, "Box", size, None, props)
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
local function Row(root, room, options)
	local row = Frame(root, "Row", options.tall and UDim2.fromOffset(room, 0) or UDim2.fromOffset(room, 200), options.tall and Y or None)
	List(row, true, options.list)
	return row
end
local function Text(name, room, options, build)
	Case(name, function(root)
		if Flip then return false end
		local row = Row(root, room, options)
		for index = 1, options.items or 1 do Flex(build(row, index), "Custom", options.grow or 0, options.shrink or 0) end
		Frame(row, "Last", UDim2.fromOffset(40, 10), None, { LayoutOrder = 9 })
	end)
end
local Shrink, Two, Grow = { shrink = 1 }, { shrink = 1, items = 2 }, { grow = 1 }
local Fill = UDim2.fromScale(1, 0)
local function Item(row, auto, width) return Frame(row, "Item", UDim2.fromOffset(width or 0, 0), auto or XY, { LayoutOrder = 1 }) end
Text("labelShrinks", 150, Shrink, function(row) return Words(row) end)
Text("labelShrinksTwo", 300, Two, function(row) return Words(row) end)
Text("labelShrinksFixed", 200, Shrink, function(row) return Words(row, UDim2.fromOffset(200, 0), Y) end)
Text("labelGrowsFixed", 300, Grow, function(row) return Words(row, UDim2.fromOffset(100, 0), Y) end)
Text("frameShrinksFixed", 200, Shrink, function(row)
	local item = Item(row, Y, 200)
	Words(item, Fill, Y)
	return item
end)
Text("frameGrowsFixed", 300, Grow, function(row)
	local item = Item(row, Y, 100)
	Words(item, Fill, Y)
	return item
end)
Text("columnShrinks", 150, Shrink, function(row)
	local item = Item(row)
	List(item, false)
	Words(item, Fill, Y)
	return item
end)
Text("columnShrinksTwo", 300, Two, function(row)
	local item = Item(row)
	List(item, false)
	Words(item)
	return item
end)
Text("rowShrinksTwo", 300, Two, function(row)
	local item = Item(row)
	List(item, true)
	Words(item)
	return item
end)
Text("plainMiddleTwo", 300, { shrink = 1, items = 2, list = { VerticalAlignment = Enum.VerticalAlignment.Center } }, function(row, index)
	local item = Item(row)
	Words(item, nil, nil, index == 2 and { Text = "Hi there" } or nil)
	return item
end)
Text("plainTallTwo", 300, { shrink = 1, items = 2, tall = true }, function(row)
	local item = Item(row)
	Words(item)
	return item
end)
Text("labelTallTwo", 300, { shrink = 1, items = 2, tall = true }, function(row) return Words(row) end)
Text("fixedTall", 200, { shrink = 1, tall = true }, function(row)
	local item = Item(row, Y, 200)
	Words(item, Fill, Y)
	return item
end)
Text("columnTallTwo", 300, { shrink = 1, items = 2, tall = true }, function(row)
	local item = Item(row)
	List(item, false)
	Words(item)
	return item
end)
Text("deepTallTwo", 300, { shrink = 1, items = 2, tall = true }, function(row)
	local item = Item(row)
	local inner = Frame(item, "Inner", UDim2.new(), XY)
	List(inner, false)
	Words(inner)
	return item
end)
local function Holder(name, row, scaled, size, cells, props)
	Case(name, function(root)
		local room = Frame(root, "Room", UDim2.fromOffset(400, 200))
		local holder = Frame(room, "Holder", scaled and UDim2.fromScale(1, 0) or UDim2.new(), scaled and Y or XY)
		if row ~= nil then List(holder, row, props) end
		Grid(holder, size, cells)
	end)
end
for _, scaled in { false, true } do
	local word = scaled and "Wide" or "Free"
	Holder("gridRow" .. word, true, scaled, UDim2.fromOffset(100, 10), 8)
	Holder("gridColumn" .. word, false, scaled, UDim2.fromOffset(100, 10), 8)
	Holder("gridRowHalf" .. word, true, scaled, UDim2.new(0.5, 0, 0, 10), 8)
	Holder("gridColumnHalf" .. word, false, scaled, UDim2.new(0.5, 0, 0, 10), 8)
	Holder("gridRowNone" .. word, true, scaled, UDim2.new(1, 0, 0, 0), 8)
	Holder("gridColumnNone" .. word, false, scaled, UDim2.new(1, 0, 0, 0), 8)
	Holder("gridPlain" .. word, nil, scaled, UDim2.new(0.5, 0, 0, 10), 8)
	Holder("gridRowFlex" .. word, true, scaled, UDim2.new(0.5, 0, 0, 10), 8, { HorizontalFlex = Enum.UIFlexAlignment.Fill })
end
Say()
