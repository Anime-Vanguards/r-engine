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
local Inside = At(0, 0, 0, 0, FullBox)
local HalfBox = UDim2.new(0.5, 0, 0, 18)
Row("staticHalf", { span = 0.5, static = true }, Inside)
Row("staticHalfBare", { span = 0.5, static = true, bare = true }, Inside)
Row("autoHalfBare", { span = 0.5, bare = true }, Inside)
Row("staticMore", { offset = 130, static = true }, Inside)
Row("staticMoreHalf", { offset = 130, span = 0.5, static = true }, Inside)
Row("staticMoreRight", { offset = 130, static = true }, At(1, 0, 1, 150))
Row("staticInnerHalf", { static = true }, At(0, 0, 0, 0, HalfBox))
Row("staticDeepHalf", { static = true }, function(row) At(0, 0, 0, 0, FullBox)(Frame(row, "Deep", UDim2.new(0.5, 0, 0, 20))) end)
Row("deepHalf", {}, function(row) At(0, 0, 0, 0, FullBox)(Frame(row, "Deep", UDim2.new(0.5, 0, 0, 20))) end)
Row("halfDeep", { span = 0.5 }, function(row) At(0, 0, 0, 0, FullBox)(Frame(row, "Deep", UDim2.new(1, 0, 0, 20))) end)
Row("halfDeepHalf", { span = 0.5 }, function(row) At(0, 0, 0, 0, FullBox)(Frame(row, "Deep", UDim2.new(0.5, 0, 0, 20))) end)
Row("listDeepHalf", {}, function(row)
	List(row, true)
	Frame(Frame(row, "Deep", UDim2.new(0.5, 0, 0, 20)), "Box", FullBox)
end)
local function AutoBox(size, inner) return function(item) Frame(Frame(item, "Box", size, Y), "Label", inner) end end
local HalfRow, Thin = UDim2.new(0.5, 0, 0, 0), UDim2.new(1, 0, 0, 20)
Item("listedAutoHalf", { list = "column" }, AutoBox(HalfRow, Thin))
Item("listedAutoMore", { list = "column" }, AutoBox(UDim2.new(1, 20, 0, 0), Thin))
Item("listedMoreBase", { list = "column", base = 150 }, Box(UDim2.new(1, 20, 0, 40), Whole))
Item("listedHalfBase", { list = "column", base = 150 }, Box(UDim2.new(0.5, 0, 0, 40), Whole))
Item("listedHalfHalf", { list = "column" }, Box(UDim2.new(0.5, 0, 0, 40), UDim2.fromScale(0.5, 1)))
Item("listedMoreLabel", { list = "column" }, Box(UDim2.new(1, 20, 0, 40), UDim2.new(1, 10, 1, 0)))
Item("listedRight", { list = "column" }, Box(Full, UDim2.fromOffset(70, 20)))
Item("listedNoneHalf", { list = "column", mode = "None" }, Box(UDim2.new(0.5, 0, 0, 40), Whole))
Item("heldOffset", {}, function(item)
	local box = Frame(item, "Box", UDim2.new(1, 25, 0, 40)); List(box, true)
	Flex(Frame(box, "Label", Thin), "Fill")
end)
Item("heldOffsetPlain", {}, function(item)
	local box = Frame(item, "Box", UDim2.new(1, 25, 0, 40)); List(box, true)
	Frame(box, "Label", Thin)
end)
Item("heldBesideHalf", {}, function(item)
	local box = Frame(item, "Box", UDim2.new(0.5, 0, 0, 40)); List(box, true)
	Frame(box, "Label", Thin); Frame(box, "Extra", UDim2.fromOffset(216, 10), None, { LayoutOrder = 1 })
	Box(Full, UDim2.fromScale(0.5, 1))(item)
end)
Item("autoEdge", {}, function(item) Frame(Frame(item, "Auto", UDim2.new(), XY, { Position = UDim2.fromScale(1, 0) }), "Box", UDim2.fromOffset(150, 18)) end)
Item("autoEdgeBase", { base = 100 }, function(item) Frame(Frame(item, "Auto", UDim2.new(), XY, { Position = UDim2.fromScale(1, 0) }), "Box", UDim2.fromOffset(150, 18)) end)
Item("autoFull", {}, function(item) Frame(Frame(item, "Auto", UDim2.new(1, 0, 0, 0), XY, { Position = UDim2.fromOffset(30, 0) }), "Box", Thin) end)
Say()
