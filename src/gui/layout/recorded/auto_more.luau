-- An automatic list 600 wide at most, a bar of 100, and a full-width row whose free children sit at scaled positions
local function Row(name, options, fill)
	Case(name, function(root)
		local outer = Frame(root, "Outer", UDim2.new(), options.auto or XY)
		if options.pad then Pad(outer, 7, 13) end
		if not options.free then List(outer, false) end
		local row = Frame(outer, "Row", UDim2.new(options.span or 1, options.offset or 0, 0, options.static and 20 or 0), options.static and None or Y, { LayoutOrder = 1 })
		if options.rowPad then Pad(row, 5, 9) end
		fill(row)
		if not options.bare then Frame(outer, "Bar", UDim2.fromOffset(options.bar or 100, 8), None, { LayoutOrder = 2 }) end
	end)
end
local function At(scale, offset, anchor, width, size)
	return function(row)
		Frame(row, "Box", size or UDim2.fromOffset(width or 54, 18), None, { Position = UDim2.new(scale, offset, 0, 0), AnchorPoint = Vector2.new(anchor, 0) })
	end
end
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
local FullBox = UDim2.new(1, 0, 0, 18)
Row("moreEmpty", { offset = 130, static = true }, function() end)
Row("moreEdge", { offset = 130 }, At(1, 0, 0, 150))
Row("moreMiddle", { offset = 130 }, At(0.5, 0, 0, 150))
Row("moreLeft", { offset = 130 }, At(0, 0, 0, 200))
Row("moreFull", { offset = 130 }, At(0, 0, 0, 0, FullBox))
Row("moreFullRight", { offset = 130 }, At(1, 0, 1, 0, FullBox))
Row("moreHalf", { offset = 130, span = 0.5 }, At(1, 0, 1, 150))
Row("moreHalfFull", { offset = 130, span = 0.5 }, At(0, 0, 0, 0, FullBox))
Row("lessEdge", { offset = -30 }, At(1, 0, 0, 150))
Row("lessFull", { offset = -30 }, At(0, 0, 0, 0, FullBox))
Row("spanHalfFull", { span = 0.5 }, At(0, 0, 0, 0, FullBox))
Row("rowPaddedEdge", { rowPad = true }, At(1, 0, 0, 150))
Row("rowPaddedFull", { rowPad = true }, At(0, 0, 0, 0, FullBox))
Row("moreRowPadded", { offset = 130, rowPad = true }, At(1, 0, 1, 150))
Row("deepMore", {}, function(row) At(1, 0, 0, 90)(Frame(row, "Deep", UDim2.new(1, 20, 0, 20))) end)
Item("boxMoreLeaf", {}, Box(UDim2.new(1, 20, 0, 40)))
Item("boxShiftLeaf", {}, Box(Full, nil, { Position = UDim2.fromOffset(30, 0) }))
Item("boxHalfMore", {}, Box(UDim2.new(0.5, 20, 0, 40), Whole))
Item("boxMoreLabel", {}, Box(UDim2.new(1, 20, 0, 40), UDim2.new(1, 10, 1, 0)))
Item("boxShiftMore", {}, Box(UDim2.new(1, 20, 0, 40), Whole, { Position = UDim2.fromOffset(30, 0) }))
Item("boxShiftBase", { base = 150 }, Box(Full, Whole, { Position = UDim2.fromOffset(30, 0) }))
Item("boxMoreShrink", { shrink = 1 }, Box(UDim2.new(1, 20, 0, 40), Whole))
Item("boxShiftPadded", { pad = true }, Box(Full, Whole, { Position = UDim2.fromOffset(30, 0) }))
Item("boxRight", {}, Box(Full, Whole, { Position = UDim2.fromScale(1, 0), AnchorPoint = Vector2.new(1, 0) }))
local function Held(parent, row, inner, extra, flex)
	local box = Frame(parent, "Held", Full)
	List(box, row)
	local label = Frame(box, "Label", inner)
	if flex then Flex(label, flex) end
	if extra then Frame(box, "Extra", UDim2.fromOffset(16, 10), None, { LayoutOrder = 1 }) end
	return box, label
end
local Line = UDim2.new(1, 0, 0, 20)
Item("deepHeld", {}, function(item) Held(Frame(item, "Deep", Full), true, Line, true) end)
Item("deepHeldBase", { base = 150 }, function(item) Held(Frame(item, "Deep", Full), true, Line, true) end)
Item("deepHeldHalf", { base = 150 }, function(item) Held(Frame(item, "Deep", UDim2.new(0.5, 0, 0, 40)), true, Line, true) end)
Item("heldDeep", {}, function(item) local _, label = Held(item, true, Line, true); Frame(label, "Inner", Whole) end)
Item("heldDeepBase", { base = 150 }, function(item) local _, label = Held(item, true, Line, true); Frame(label, "Inner", Whole) end)
Item("heldHalfBase", { base = 150 }, function(item) Held(item, true, UDim2.new(0.5, 0, 0, 20), true) end)
Item("heldFillBase", { base = 150 }, function(item) Held(item, true, Line, true, "Fill") end)
Item("heldNoneBase", { base = 150 }, function(item) Held(item, true, Line, true, "None") end)
Item("heldColumnFill", {}, function(item) Held(item, false, UDim2.fromOffset(50, 20), true, "Fill") end)
Item("heldColumnBase", { base = 150 }, function(item) Held(item, false, Line, true) end)
Item("heldPadded", { base = 150 }, function(item) Pad((Held(item, true, Line, true)), 5, 9) end)
Item("heldBeside", {}, function(item) Held(item, true, Line, true); Box(Full, UDim2.fromScale(0.5, 1))(item) end)
Item("listedMore", { list = "column" }, Box(UDim2.new(1, 20, 0, 40), Whole))
Item("listedHalf", { list = "column" }, Box(UDim2.new(0.5, 0, 0, 40), Whole))
Item("listedBase", { list = "column", base = 150 }, Box(Full, Whole))
Say()
