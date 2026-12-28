-- The recorded screen: 1920 x 1080 below a top bar of 58
local Screen = Instance.new("Frame")
Screen.Size, Screen.Parent = UDim2.fromOffset(1920, 1022), Gui
Gui = Screen
local Inset, Auto = Enum.ScrollBarInset, Enum.AutomaticSize
local Fixed, All = UDim2.fromOffset, {}
local function Box(frame, name, size, position, anchor)
	local box = Instance.new("Frame")
	box.Name, box.Size, box.Position, box.AnchorPoint = name, size, position or UDim2.new(), anchor or Vector2.zero
	box.Parent = frame
	return box
end
local function Case(name, across, down, auto, canvas, props)
	local frame = Instance.new("ScrollingFrame")
	frame.Name, frame.Size, frame.ScrollBarThickness, frame.BorderSizePixel = name, Fixed(150, 90), 12, 0
	frame.VerticalScrollBarInset, frame.HorizontalScrollBarInset = down, across
	frame.AutomaticCanvasSize, frame.CanvasSize = auto, canvas or Fixed(0, 0)
	for key, value in props or {} do frame[key] = value end
	frame.Parent = Gui
	table.insert(All, frame)
	return frame
end
local function Pad(frame, left, right, top, bottom)
	local pad = Instance.new("UIPadding")
	pad.PaddingLeft, pad.PaddingRight, pad.PaddingTop, pad.PaddingBottom = left, right, top, bottom
	pad.Parent = frame
end
local function List(frame, props)
	local list = Instance.new("UIListLayout")
	list.SortOrder = Enum.SortOrder.LayoutOrder
	for key, value in props or {} do list[key] = value end
	list.Parent = frame
end
local function Words(frame, size, auto, props)
	local label = Instance.new("TextLabel")
	label.Name, label.Size, label.AutomaticSize, label.TextWrapped = "Words", size, auto or Auto.Y, true
	label.FontFace, label.TextSize, label.Text = Font.new("rbxasset://fonts/families/SourceSansPro.json"), 18, "Which units would you like to unequip and which ones would you like to keep"
	for key, value in props or {} do label[key] = value end
	label.Parent = frame
	return label
end
local Whole, Half = UDim2.fromScale(1, 1), UDim2.fromScale(0.5, 0.5)
local Modes = { None = Inset.None, Bar = Inset.ScrollBar, Always = Inset.Always }
for _, mode in { "None", "Bar", "Always" } do
	local m = Modes[mode]
	for _, axis in { "Y", "XY" } do
		local auto = Auto[axis]
		local function New(kind, canvas, props) return Case(kind .. axis .. mode, m, m, auto, canvas, props) end
		local function Listed(kind, canvas, props)
			local frame = New(kind, canvas, props)
			List(frame)
			return frame
		end
		-- what a box in the canvas holds past it
		Box(Box(New("wholeTall"), "Held", Whole), "Deep", Fixed(50, 200))
		Box(Box(New("wholeWhole"), "Held", Whole), "Deep", Whole)
		Box(Box(New("wholeSmall"), "Held", Whole), "Deep", Fixed(50, 40))
		Box(Box(New("halfTall"), "Held", Half), "Deep", Fixed(50, 200))
		Box(Box(New("halfPast"), "Held", Half), "Deep", UDim2.fromScale(1, 3))
		Box(Box(New("halfPlaced"), "Held", Half, UDim2.fromScale(0.5, 0.5)), "Deep", Fixed(100, 80))
		Box(Box(New("boxTall"), "Held", Fixed(40, 40)), "Deep", Fixed(170, 200))
		Box(Box(New("boxPlaced"), "Held", Fixed(40, 40)), "Deep", Fixed(50, 60), UDim2.new(1, 30, 1, 30))
		Box(Box(New("boxWhole"), "Held", Fixed(200, 120)), "Deep", UDim2.fromScale(1.5, 1.5))
		local grown = Box(New("grown"), "Held", UDim2.fromScale(1, 0))
		grown.AutomaticSize = Auto.Y
		Box(grown, "Deep", Fixed(170, 200))
		grown = Box(New("grownWords"), "Held", UDim2.fromScale(1, 0))
		grown.AutomaticSize = Auto.Y
		Words(grown, UDim2.fromScale(1, 0))
		grown = Box(New("grownBoth"), "Held", UDim2.new())
		grown.AutomaticSize = Auto.XY
		Words(grown, UDim2.new(), Auto.XY)
		Words(New("words"), UDim2.fromScale(1, 0))
		Words(New("wordsPart"), UDim2.fromScale(0.5, 0))
		Words(New("wordsBoth"), UDim2.new(), Auto.XY)
		Words(Box(New("wordsDeep"), "Held", Half), UDim2.fromScale(1, 0))
		-- the same in a list
		Box(Box(Listed("listTall"), "Held", Whole), "Deep", Fixed(50, 200))
		Box(Box(Listed("listHalf"), "Held", Half), "Deep", Fixed(170, 200))
		Box(Box(Listed("listBox"), "Held", Fixed(40, 40)), "Deep", Fixed(170, 200))
		Words(Listed("listWords"), UDim2.fromScale(1, 0))
		Words(Listed("listWordsBoth"), UDim2.new(), Auto.XY)
		-- a canvas with a size of its own
		for _, size in { { "Wide", Fixed(300, 0) }, { "Tall", Fixed(0, 110) }, { "Near", Fixed(138, 78) }, { "Under", Fixed(137, 77) }, { "Part", UDim2.fromScale(0.06, 0.1) } } do
			local name, canvas = size[1], size[2]
			Box(New("own" .. name, canvas), "Held", Whole)
			Box(New("ownPast" .. name, canvas), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
			Words(New("ownWords" .. name, canvas), UDim2.fromScale(1, 0))
			Box(Listed("ownList" .. name, canvas), "Held", UDim2.new(1, 0, 0, 100))
			Words(Listed("ownListWords" .. name, canvas), UDim2.fromScale(1, 0))
			local padded = New("ownPads" .. name, canvas)
			Pad(padded, UDim.new(0, 4), UDim.new(0, 6), UDim.new(0, 3), UDim.new(0, 5))
			Box(padded, "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
			Box(padded, "Whole", Whole)
			padded = New("ownScaledPads" .. name, canvas)
			Pad(padded, UDim.new(0.1, 0), UDim.new(0, 6), UDim.new(0.1, 0), UDim.new(0, 5))
			Box(padded, "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
			Box(padded, "Whole", Whole)
		end
		-- a wrapped row
		local rows = Case("wraps" .. axis .. mode, m, m, auto)
		List(rows, { Wraps = true, FillDirection = Enum.FillDirection.Horizontal })
		for index = 1, 4 do Box(rows, "Row", Fixed(70, 30)).LayoutOrder = index end
	end
end
for _, scale in { 0.5, 1.5 } do
	for _, mode in { "None", "Bar", "Always" } do
		local m = Modes[mode]
		local function New(kind, canvas, auto, props)
			local frame = Case(kind .. (scale == 0.5 and "Half" or "More") .. mode, m, m, auto or Auto.Y, canvas, props)
			local factor = Instance.new("UIScale")
			factor.Scale = scale
			factor.Parent = frame
			return frame
		end
		Box(New("scaled", nil, nil, { BorderSizePixel = 3 }), "Held", Fixed(50, 84))
		Box(New("scaledPast"), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Box(New("scaledOwn", Fixed(170, 110)), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Words(New("scaledWords"), UDim2.fromScale(1, 0))
		local listed = New("scaledList", nil, Auto.XY)
		List(listed, { Padding = UDim.new(0.1, 0) })
		Box(listed, "Held", UDim2.new(1, 0, 0, 50))
		Words(listed, UDim2.fromScale(1, 0))
	end
end
for _, frame in All do
	local w, c, at = frame.AbsoluteWindowSize, frame.AbsoluteCanvasSize, frame.AbsolutePosition
	local out = { string.format("window %.2f %.2f canvas %.2f %.2f", w.X, w.Y, c.X, c.Y) }
	local function Add(f)
		for _, child in f:GetChildren() do
			if child:IsA("GuiObject") then
				local p, s = child.AbsolutePosition - at, child.AbsoluteSize
				table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, p.X, p.Y, s.X, s.Y))
				Add(child)
			end
		end
	end
	Add(frame)
	print(frame.Name .. ": " .. table.concat(out, " | "))
end
