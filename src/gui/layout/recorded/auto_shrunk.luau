-- An automatic item that a flex list shrinks, holding a box wider than itself by an offset
local Full, Whole = UDim2.new(1, 0, 0, 40), UDim2.fromScale(1, 1)
local function Shrunk(name, options)
	Case(name, function(root)
		local row = Frame(root, "Row", UDim2.fromOffset(options.room or 400, 100))
		List(row, true, { Padding = UDim.new(0, options.gap or 0) })
		for index = 1, options.items or 1 do
			local item = Frame(row, "Item" .. index, UDim2.new(0, options.base or 0, 0, 0), options.auto or XY, { LayoutOrder = index })
			if options.pad then Pad(item, 7, 13) end
			Flex(item, "Custom", 0, options.shrink or 1)
			local parent = item
			if options.held then parent = Frame(item, "Holder", options.held) end
			local box = Frame(parent, "Box", options.box or UDim2.new(1, 20, 0, 40), options.boxAuto, options.at and { Position = options.at } or nil)
			local label = options.inner ~= false and Frame(box, "Label", options.inner or Whole)
			if options.second then Frame(box, "Second", options.second) end
			if options.deep then Frame(label, "Deep", options.deep) end
			if options.beside then Frame(item, "Beside", UDim2.fromOffset(options.beside, 10)) end
		end
		if options.last ~= false then
			local last = Frame(row, "Last", UDim2.fromOffset(options.last or 40, 10), None, { LayoutOrder = 9 })
			if options.lastShrinks then Flex(last, "Custom", 0, 1) end
		end
	end)
end
Shrunk("more", {})
Shrunk("moreWide", { room = 500 })
Shrunk("moreNarrow", { room = 200 })
Shrunk("moreForty", { box = UDim2.new(1, 40, 0, 40) })
Shrunk("moreHundred", { box = UDim2.new(1, 100, 0, 40) })
Shrunk("less", { box = UDim2.new(1, -20, 0, 40) })
Shrunk("even", { box = Full })
Shrunk("oneAndHalf", { box = UDim2.new(1.5, 0, 0, 40) })
Shrunk("half", { box = UDim2.new(0.5, 20, 0, 40) })
Shrunk("empty", { inner = false })
Shrunk("inHalf", { inner = UDim2.fromScale(0.5, 1) })
Shrunk("inOffset", { inner = UDim2.fromOffset(300, 20) })
Shrunk("inWide", { inner = UDim2.fromOffset(500, 20) })
Shrunk("inMore", { inner = UDim2.new(1, 10, 1, 0) })
Shrunk("inTwice", { inner = UDim2.fromScale(2, 1) })
Shrunk("second", { second = UDim2.fromScale(0.5, 0.5) })
Shrunk("deep", { deep = Whole })
Shrunk("beside", { beside = 100 })
Shrunk("besideWide", { beside = 500 })
Shrunk("padded", { pad = true })
Shrunk("based", { base = 150 })
Shrunk("basedWide", { base = 500 })
Shrunk("shifted", { at = UDim2.fromOffset(30, 0) })
Shrunk("two", { items = 2 })
Shrunk("twoGap", { items = 2, gap = 10 })
Shrunk("alone", { last = false })
Shrunk("lastBig", { last = 150 })
Shrunk("lastShrinks", { last = 150, lastShrinks = true })
Shrunk("ratioTwo", { shrink = 2 })
Shrunk("noShrink", { shrink = 0 })
Shrunk("held", { held = Full })
Shrunk("heldMore", { held = UDim2.new(1, 20, 0, 40), box = Full })
Shrunk("boxAuto", { boxAuto = X })
Shrunk("onlyX", { auto = X })
Say()
