-- Grids in automatic flex items, second set: what the first measure of the item counts of a grid's box
local Full, Seventy = UDim2.new(1, 0, 0, 40), UDim2.new(1, 70, 0, 40)
local function Grid(parent, options)
	local box = Frame(parent, options.name or "Box", options.box or Full, options.boxAuto, options.boxAt and { Position = options.boxAt } or nil)
	local grid = Instance.new("UIGridLayout")
	grid.CellSize = Turn2(options.cell or UDim2.fromOffset(60, 10))
	grid.FillDirection = Flip and Enum.FillDirection.Vertical or Enum.FillDirection.Horizontal
	grid.Parent = box
	for _ = 1, options.cells or 3 do Frame(box, "Cell", UDim2.new()) end
	return box
end
local function In(name, options)
	Case(name, function(root)
		local row = Frame(root, "Row", UDim2.fromOffset(options.room or 400, 100))
		List(row, true)
		local item = Frame(row, "Item", UDim2.new(options.scale or 0, options.base or 0, 0, 0), options.auto or XY, { LayoutOrder = 1 })
		if options.pad then Pad(item, 7, 13) end
		if options.list then List(item, options.list == "row") end
		Flex(item, "Custom", options.grow or 0, options.shrink or 0)
		if options.held then item = Frame(item, "Holder", options.held) end
		Grid(item, options)
		if options.other then Grid(item, options.other) end
		if options.beside then Frame(item, "Beside", options.beside) end
		if options.label then Frame(Frame(item, "Wide", options.label), "Label", UDim2.fromScale(1, 1)) end
		Frame(row, "Last", UDim2.fromOffset(40, 10), None, { LayoutOrder = 3 })
	end)
end
In("seventyBeside", { box = Seventy, beside = UDim2.fromOffset(100, 10) })
In("seventyBesideEight", { box = Seventy, beside = UDim2.fromOffset(100, 10), cells = 8 })
In("seventyEight", { box = Seventy, cells = 8 })
In("seventyTiny", { box = Seventy, cell = UDim2.fromOffset(10, 10), cells = 1 })
In("seventyTinyThree", { box = Seventy, cell = UDim2.fromOffset(10, 10) })
In("hundredForty", { box = UDim2.new(1, 140, 0, 40) })
In("hundredFortyEight", { box = UDim2.new(1, 140, 0, 40), cells = 8 })
In("holderSeventy", { held = Seventy })
In("holderBoxSeventy", { held = Full, box = Seventy })
In("holderHalf", { held = UDim2.new(0.5, 70, 0, 40) })
In("basedSeventy", { base = 100, box = Seventy })
In("basedWider", { base = 100, box = UDim2.new(1.5, 0, 0, 40) })
In("paddedSeventy", { pad = true, box = Seventy })
In("autoBeside", { boxAuto = X, beside = UDim2.fromOffset(140, 10) })
In("autoSeventy", { boxAuto = X, box = Seventy })
In("autoFixed", { boxAuto = X, box = UDim2.fromOffset(130, 40) })
In("autoNone", { boxAuto = X, box = UDim2.fromOffset(0, 40) })
In("autoNoneXY", { boxAuto = XY, box = UDim2.new() })
In("autoAt", { boxAuto = X, boxAt = UDim2.fromOffset(30, 0) })
In("autoHeld", { boxAuto = X, held = Full })
In("shrunkBeside", { shrink = 1, room = 100, beside = UDim2.fromOffset(140, 10) })
In("shrunkSeventy", { shrink = 1, room = 100, box = Seventy })
In("columnEight", { list = "column", cells = 8 })
In("columnNarrow", { list = "column", room = 150 })
In("columnSeventy", { list = "column", box = Seventy })
In("columnHalf", { list = "column", box = UDim2.new(0.5, 0, 0, 40) })
In("columnAuto", { list = "column", boxAuto = X })
In("rowAuto", { list = "row", boxAuto = X })
In("rowSeventy", { list = "row", box = Seventy })
In("rowNone", { list = "row", boxAuto = X, box = UDim2.fromOffset(0, 40) })
In("besideFull", { beside = UDim2.new(1, 0, 0, 10) })
In("besideHalf", { beside = UDim2.new(0.5, 0, 0, 10) })
In("besideWide", { label = UDim2.new(1, 20, 0, 10) })
In("besideShort", { label = UDim2.new(0.5, 20, 0, 10) })
In("twoGrids", { other = { name = "Other", box = Seventy, boxAt = UDim2.fromOffset(0, 50), cell = UDim2.fromOffset(90, 10) } })
In("twoFixed", { other = { name = "Other", box = UDim2.fromOffset(130, 40), boxAt = UDim2.fromOffset(0, 50) } })
In("growsSeventy", { grow = 1, box = Seventy, cells = 8 })
Say()
