-- A UIGridLayout box inside an automatic item: how many cells to a line, and what the item takes from it
local Full = UDim2.new(1, 0, 0, 40)
local function Grid(parent, options)
	local box = Frame(parent, "Box", options.box or Full, options.boxAuto, options.boxAt and { Position = options.boxAt } or nil)
	local grid = Instance.new("UIGridLayout")
	grid.CellSize = Turn2(options.cell or UDim2.fromOffset(60, 10))
	if options.space then grid.CellPadding = Turn2(options.space) end
	grid.FillDirection = Flip and Enum.FillDirection.Vertical or Enum.FillDirection.Horizontal
	if options.unturned then grid.FillDirection = Enum.FillDirection.Horizontal end
	if options.most then grid.FillDirectionMaxCells = options.most end
	if options.across then grid.FillDirection = Flip and Enum.FillDirection.Horizontal or Enum.FillDirection.Vertical end
	grid.Parent = box
	for _ = 1, options.cells or 3 do Frame(box, "Cell", UDim2.new()) end
	return box
end
local function In(name, where, options)
	Case(name, function(root)
		local parent = root
		if where ~= "root" then
			parent = Frame(root, "Row", UDim2.fromOffset(options.room or 400, 100))
			List(parent, true, { Padding = UDim.new(0, options.gap or 0) })
		end
		local item = Frame(parent, "Item", UDim2.new(options.scale or 0, options.base or 0, 0, 0), options.auto or XY, { LayoutOrder = 1 })
		if options.pad then Pad(item, 7, 13) end
		if options.list then List(item, options.list == "row") end
		if where == "flex" then Flex(item, "Custom", options.grow or 0, options.shrink or 0) end
		if options.held then item = Frame(item, "Holder", options.held) end
		Grid(item, options)
		if options.beside then Frame(item, "Beside", UDim2.fromOffset(options.beside, 10)) end
		if where ~= "root" then
			local last = Frame(parent, "Last", UDim2.fromOffset(40, 10), None, { LayoutOrder = 3 })
			if where == "sibling" then Flex(last, "Custom", 0, 0) end
		end
	end)
end
for _, where in { "flex", "sibling", "row", "root" } do
	In(where .. "Three", where, {})
	In(where .. "One", where, { cells = 1 })
	In(where .. "Eight", where, { cells = 8 })
	In(where .. "Narrow", where, { room = 150 })
	In(where .. "Based", where, { base = 150 })
	In(where .. "More", where, { box = UDim2.new(1, 20, 0, 40) })
	In(where .. "Seventy", where, { box = UDim2.new(1, 70, 0, 40) })
	In(where .. "Half", where, { box = UDim2.new(0.5, 0, 0, 40) })
	In(where .. "Fixed", where, { box = UDim2.fromOffset(130, 40) })
	In(where .. "Beside", where, { beside = 140 })
end
In("flexUnturned", "flex", { unturned = true })
In("flexAcross", "flex", { across = true })
In("flexMost", "flex", { most = 2 })
In("flexScaledCells", "flex", { cell = UDim2.new(0.3, 0, 0, 10) })
In("flexSpaced", "flex", { space = UDim2.fromOffset(12, 7) })
In("flexPadded", "flex", { pad = true })
In("flexGrows", "flex", { grow = 1 })
In("flexShrinks", "flex", { shrink = 1, cells = 8 })
In("flexColumn", "flex", { list = "column" })
In("flexRowList", "flex", { list = "row" })
In("flexHolder", "flex", { held = Full })
In("flexBoxAuto", "flex", { boxAuto = Y })
In("flexBoxAutoX", "flex", { boxAuto = X })
In("flexOnlyX", "flex", { auto = X })
In("flexAt", "flex", { boxAt = UDim2.fromOffset(30, 0) })
In("flexTall", "flex", { box = UDim2.new(1, 0, 0, 25), cells = 8 })
In("flexScaled", "flex", { scale = 0.4 })
Say()
