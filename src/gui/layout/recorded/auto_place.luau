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
local function At(scale, offset, anchor) return { Position = UDim2.new(scale, offset, 0, 0), AnchorPoint = Vector2.new(anchor or 0, 0) } end
local Fixed = UDim2.fromOffset(100, 40)
for _, base in { 0, 150 } do
	local tail = base > 0 and "Base" or ""
	Item("fixedEdge" .. tail, { base = base }, Box(Fixed, nil, At(1, 0)))
	Item("fixedHalf" .. tail, { base = base }, Box(Fixed, nil, At(0.5, 0)))
	Item("fixedRight" .. tail, { base = base }, Box(Fixed, nil, At(1, 0, 1)))
	Item("fixedShift" .. tail, { base = base }, Box(Fixed, nil, At(0, 130)))
	Item("holdEdge" .. tail, { base = base }, Box(Fixed, Whole, At(1, 0)))
	Item("holdHalf" .. tail, { base = base }, Box(Fixed, Whole, At(0.5, 0)))
	Item("leafMore" .. tail, { base = base }, Box(UDim2.new(1, 20, 0, 40)))
	Item("leafHalf" .. tail, { base = base }, Box(Full, nil, At(0.5, 0)))
	Item("boxEdge" .. tail, { base = base }, Box(Full, Whole, At(1, 0)))
	Item("innerEdge" .. tail, { base = base }, function(item) Frame(Frame(item, "Box", Full), "Label", UDim2.fromOffset(70, 20), None, At(1, 0)) end)
	Item("innerHalf" .. tail, { base = base }, function(item) Frame(Frame(item, "Box", Full), "Label", Whole, None, At(0.5, 0)) end)
end
Say()
