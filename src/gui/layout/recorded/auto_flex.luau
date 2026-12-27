-- What an automatic flex item measures before space is shared: with no growing and no shrinking its size is that measure
local function Item(name, options, fill)
	Case(name, function(root)
		local row = Frame(root, "Row", UDim2.fromOffset(options.room or 400, 100))
		if options.rowPad then Pad(row, 12, 12) end
		List(row, true, { Padding = UDim.new(0, options.gap or 0) })
		local function Make(index)
			local item = Frame(row, "Item" .. index, UDim2.new(options.scale or 0, options.base or 0, 0, 0), options.auto or XY, { LayoutOrder = index })
			if options.pad then Pad(item, 7, 13) end
			if options.list then List(item, options.list == "row") end
			if options.mode ~= "sibling" then
				if options.grow then
					Flex(item, "Custom", options.grow * index, options.shrink or 0)
				else
					Flex(item, options.mode or "Custom", 0, options.shrink or 0)
				end
			end
			fill(item)
		end
		Make(1)
		if options.two then Make(2) end
		local last = Frame(row, "Last", UDim2.fromOffset(40, 10), None, { LayoutOrder = 3 })
		if options.mode == "sibling" then Flex(last, "Custom", 0, 0) end
	end)
end
local function Box(size, inner, props)
	return function(item)
		local box = Frame(item, "Box", size, None, props)
		if inner then Frame(box, "Label", inner) end
	end
end
local Full, Whole = UDim2.new(1, 0, 0, 40), UDim2.fromScale(1, 1)
Item("leaf", {}, Box(Full))
Item("label", {}, Box(Full, Whole))
Item("labelHalf", {}, Box(Full, UDim2.fromScale(0.5, 1)))
Item("labelFixed", {}, Box(Full, UDim2.fromOffset(50, 20)))
Item("labelWide", {}, Box(Full, UDim2.fromOffset(500, 20)))
Item("labelMinus", {}, Box(Full, UDim2.new(1, -30, 1, 0)))
Item("labelZero", {}, Box(Full, UDim2.new()))
Item("boxHalf", {}, Box(UDim2.new(0.5, 0, 0, 40), Whole))
Item("boxHalfLeaf", {}, Box(UDim2.new(0.5, 0, 0, 40)))
Item("boxFixed", {}, Box(UDim2.fromOffset(100, 40), Whole))
Item("boxMore", {}, Box(UDim2.new(1, 20, 0, 40), Whole))
Item("boxShift", {}, Box(Full, Whole, { Position = UDim2.fromScale(0.5, 0) }))
Item("boxShiftOffset", {}, Box(Full, Whole, { Position = UDim2.fromOffset(30, 0) }))
Item("deep", {}, function(item) Box(Full, Whole)(Frame(item, "Deep", Full)) end)
Item("deepLeaf", {}, function(item) Box(Full)(Frame(item, "Deep", Full)) end)
Item("base", { base = 150 }, Box(Full, Whole))
Item("baseLeaf", { base = 150 }, Box(Full))
Item("padded", { pad = true }, Box(Full, Whole))
Item("rowPadded", { rowPad = true, gap = 8 }, Box(Full, Whole))
Item("scaled", { scale = 1 }, Box(Full, Whole))
Item("scaledLeaf", { scale = 1 }, Box(Full))
Item("onlyX", { auto = X }, Box(Full, Whole))
Item("sibling", { mode = "sibling" }, Box(Full, Whole))
Item("siblingLeaf", { mode = "sibling" }, Box(Full))
Item("siblingBase", { mode = "sibling", base = 150 }, Box(Full, Whole))
for _, mode in { "Fill", "Grow", "Shrink", "None" } do
	Item("mode" .. mode, { mode = mode }, Box(Full, Whole))
	Item("modeLeaf" .. mode, { mode = mode }, Box(Full))
end
Item("growLeaf", { two = true, grow = 1, shrink = 1 }, Box(Full))
Item("growLabel", { two = true, grow = 1, shrink = 1 }, Box(Full, Whole))
Item("growHalf", { two = true, grow = 1, shrink = 1 }, Box(Full, UDim2.fromScale(0.25, 1)))
Item("growOnly", { two = true, grow = 1 }, Box(Full, UDim2.fromScale(0.25, 1)))
Item("listed", { list = "column" }, Box(Full, Whole))
Item("listedLeaf", { list = "column" }, Box(Full))
Item("listedRow", { list = "row" }, Box(Full, Whole))
local function Holder(row, inner, flex, extra)
	return function(item)
		local box = Frame(item, "Box", Full)
		List(box, row)
		local label = Frame(box, "Label", inner)
		if flex then Flex(label, flex) end
		if extra then Frame(box, "Extra", UDim2.fromOffset(16, 10), None, { LayoutOrder = 1 }) end
	end
end
Item("holdRow", {}, Holder(true, UDim2.new(1, 0, 0, 20)))
Item("holdRowExtra", {}, Holder(true, UDim2.new(1, 0, 0, 20), nil, true))
Item("holdRowFill", {}, Holder(true, UDim2.new(1, 0, 0, 20), "Fill", true))
Item("holdColumn", {}, Holder(false, UDim2.new(1, 0, 0, 20)))
Item("holdFixed", {}, Holder(true, UDim2.fromOffset(50, 20), nil, true))
Item("holdBase", { base = 150 }, Holder(true, UDim2.new(1, 0, 0, 20), nil, true))
Item("autoBox", {}, function(item) Frame(Frame(item, "Box", UDim2.new(1, 0, 0, 40), X), "Label", Whole) end)
Say()
