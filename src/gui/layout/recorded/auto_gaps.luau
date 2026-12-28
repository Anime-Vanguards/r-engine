local function Case(name, build)
	for _, flip in { false, true } do
		Flip = flip
		local root = Frame(Gui, name .. (flip and "Down" or "Right"), UDim2.fromOffset(600, 480))
		if build(root) == false then root:Destroy() else table.insert(Cases, { root, flip }) end
	end
end
-- Scaled gaps of an automatic list, by how many automatic parents stand between it and the room it can grow into
local function Scale(parent, value)
	local scale = Instance.new("UIScale")
	scale.Scale = value
	scale.Parent = parent
end
-- (Pad is for the axis across; this one is for the axis the list runs along)
local function PadLong(parent, near, far)
	local pad = Instance.new("UIPadding")
	pad[Flip and "PaddingLeft" or "PaddingTop"], pad[Flip and "PaddingRight" or "PaddingBottom"] = UDim.new(0, near), UDim.new(0, far)
	pad.Parent = parent
end
local function Gap(name, options)
	Case(name, function(root)
		root.Size = Turn2(UDim2.fromOffset(600, options.room or 480))
		local parent = root
		for index, step in options.chain or {} do
			local holder = Frame(parent, "H" .. index, step.size or UDim2.fromOffset(325, step.base or 0), step.static and None or Y,
				{ Position = UDim2.fromOffset(0, step.at or 0) })
			if step.list then
				List(holder, false, step.gap and { Padding = step.gap } or nil)
			end
			if step.scale then Scale(holder, step.scale) end
			if step.pad then PadLong(holder, step.pad, step.pad) end
			if step.beside then Frame(holder, "Beside", UDim2.fromOffset(50, step.beside), None, { LayoutOrder = -1 }) end
			if step.shadow then Frame(holder, "Shadow", UDim2.fromScale(1, 1)) end
			parent = holder
		end
		local main = Frame(parent, "Main", UDim2.new(1, 0, options.of or 1, options.plus or 0), Y)
		for index, tall in { 40, 52, 30 } do
			Frame(main, "Bar", UDim2.fromOffset(100, tall), None, { LayoutOrder = index })
		end
		List(main, false, { Padding = options.gap or UDim.new(0.09, 0) })
		if options.scale then Scale(main, options.scale) end
		if options.pad then PadLong(main, options.pad, options.pad) end
	end)
end
local Card = { base = 158 }
Gap("direct", { of = 0.8862, pad = 25 })
Gap("directTall", { of = 0.8862, pad = 25, room = 900 })
Gap("directWhole", {})
Gap("directNone", { of = 0, plus = 20 })
Gap("directScaled", { of = 0.8862, pad = 25, scale = 0.65 })
Gap("card", { of = 0.8862, pad = 25, chain = { Card } })
Gap("cardTall", { of = 0.8862, pad = 25, room = 900, chain = { Card } })
Gap("cardLow", { of = 0.8862, pad = 25, chain = { { base = 0 } } })
Gap("cardHigh", { of = 0.8862, pad = 25, chain = { { base = 300 } } })
Gap("cardWhole", { chain = { Card } })
Gap("cardHalf", { of = 0.5, chain = { Card } })
Gap("cardPlus", { of = 0.5, plus = 20, chain = { Card } })
Gap("cardNone", { of = 0, plus = 20, chain = { Card } })
Gap("cardShadow", { of = 0.8862, pad = 25, chain = { { base = 158, shadow = true } } })
Gap("cardScaled", { of = 0.8862, pad = 25, chain = { { base = 158, scale = 0.65 } } })
Gap("cardScaledTall", { of = 0.8862, pad = 25, room = 900, chain = { { base = 158, scale = 0.65 } } })
Gap("cardGrown", { of = 0.8862, pad = 25, chain = { { base = 158, scale = 1.5 } } })
Gap("cardMainScaled", { of = 0.8862, pad = 25, scale = 0.8, chain = { Card } })
Gap("cardBothScaled", { of = 0.8862, pad = 25, scale = 0.8, chain = { { base = 158, scale = 0.65 } } })
Gap("cardPadded", { of = 0.8862, pad = 25, chain = { { base = 158, pad = 10 } } })
Gap("cardLower", { of = 0.8862, pad = 25, chain = { { base = 158, at = 60 } } })
Gap("cardOfRoom", { of = 0.8862, pad = 25, chain = { { size = UDim2.new(0, 325, 0.3, 0) } } })
Gap("cardStatic", { of = 0.8862, pad = 25, chain = { { base = 158, static = true } } })
Gap("cardBigGap", { of = 0.8862, pad = 25, gap = UDim.new(0.3, 0), chain = { Card } })
Gap("cardMixedGap", { of = 0.8862, pad = 25, gap = UDim.new(0.05, 4), chain = { Card } })
Gap("listed", { of = 0.8862, pad = 25, chain = { { list = true } } })
Gap("listedWhole", { chain = { { list = true } } })
Gap("listedCard", { of = 0.8862, pad = 25, chain = { { list = true }, Card } })
Gap("listedCardTall", { of = 0.8862, pad = 25, room = 900, chain = { { list = true }, Card } })
Gap("listedCardScaled", { of = 0.8862, pad = 25, chain = { { list = true }, { base = 158, scale = 0.65 } } })
Gap("listedCardScaledTall", { of = 0.8862, pad = 25, room = 900, chain = { { list = true }, { base = 158, scale = 0.65 } } })
Gap("listedCardBeside", { of = 0.8862, pad = 25, chain = { { list = true, beside = 60 }, Card } })
Gap("listedCardHalf", { of = 0.5, chain = { { list = true }, Card } })
Gap("heldCard", { of = 0.8862, pad = 25, chain = { {}, Card } })
Gap("heldCardScaled", { of = 0.8862, pad = 25, chain = { {}, { base = 158, scale = 0.65 } } })
Gap("heldCardPadded", { of = 0.8862, pad = 25, chain = { { pad = 10 }, { base = 158, pad = 6 } } })
Gap("cardCard", { of = 0.8862, pad = 25, chain = { { base = 200 }, { size = UDim2.new(1, 0, 0.7, 0) } } })
Gap("cardListed", { of = 0.8862, pad = 25, chain = { Card, { list = true } } })
Gap("cardListedOf", { of = 0.8862, pad = 25, chain = { Card, { size = UDim2.new(1, 0, 0.7, 0), list = true } } })
Say()
