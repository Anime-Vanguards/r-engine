local Inset, Auto = Enum.ScrollBarInset, Enum.AutomaticSize
local Fixed, All, Later = UDim2.fromOffset, {}, {}
local function Box(frame, name, size, order)
	local box = Instance.new("Frame")
	box.Name, box.Size, box.LayoutOrder = name, size, order or 0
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
local function List(frame, props)
	local list = Instance.new("UIListLayout")
	list.SortOrder = Enum.SortOrder.LayoutOrder
	for key, value in props or {} do list[key] = value end
	list.Parent = frame
end
local function Pad(frame, left, right, top, bottom)
	local pad = Instance.new("UIPadding")
	pad.PaddingLeft, pad.PaddingRight, pad.PaddingTop, pad.PaddingBottom = left, right, top, bottom
	pad.Parent = frame
end
local Whole = UDim2.fromScale(1, 1)
for _, mode in { "Bar", "Always" } do
	local m = if mode == "Bar" then Inset.ScrollBar else Inset.Always
	-- plain, automatic both ways, nothing scaled
	Box(Case("fits" .. mode, m, m, Auto.XY), "Held", Fixed(50, 40))
	Box(Case("near" .. mode, m, m, Auto.XY), "Held", Fixed(142, 84))
	Box(Case("nearDown" .. mode, m, m, Auto.XY), "Held", Fixed(50, 84))
	Box(Case("nearAcross" .. mode, m, m, Auto.XY), "Held", Fixed(142, 40))
	Box(Case("edge" .. mode, m, m, Auto.XY), "Held", Fixed(138, 78))
	-- (scaled one way)
	Box(Case("wideOnly" .. mode, m, m, Auto.XY), "Held", UDim2.new(1, 0, 0, 40))
	Box(Case("tallOnly" .. mode, m, m, Auto.XY), "Held", UDim2.new(0, 50, 1, 0))
	Box(Case("part" .. mode, m, m, Auto.XY), "Held", UDim2.fromScale(0.95, 0.95))
	Box(Case("wholeDown" .. mode, Inset.None, m, Auto.XY), "Held", Whole)
	Box(Case("wholeAcross" .. mode, m, Inset.None, Auto.XY), "Held", Whole)
	Box(Case("wholeBorder" .. mode, m, m, Auto.XY, nil, { BorderSizePixel = 3 }), "Held", Whole)
	Box(Case("wholeX" .. mode, m, m, Auto.XY, nil, { ScrollingDirection = Enum.ScrollingDirection.X }), "Held", Whole)
	Box(Case("wholeY" .. mode, m, m, Auto.XY, nil, { ScrollingDirection = Enum.ScrollingDirection.Y }), "Held", Whole)
	Box(Case("wholeCanvas" .. mode, m, m, Auto.Y, Fixed(142, 0)), "Held", Whole)
	local padded = Case("wholePad" .. mode, m, m, Auto.XY)
	Pad(padded, UDim.new(0, 4), UDim.new(0, 6), UDim.new(0, 3), UDim.new(0, 5))
	Box(padded, "Held", Whole)
	padded = Case("tallPad" .. mode, m, m, Auto.Y)
	Pad(padded, UDim.new(0.1, 0), UDim.new(0.1, 0), UDim.new(0, 3), UDim.new(0, 5))
	Box(padded, "Whole", Whole)
	Box(padded, "Held", Fixed(50, 200))
	padded = Case("deep" .. mode, m, m, Auto.Y)
	Box(Box(padded, "Whole", UDim2.fromScale(0.9, 0.5)), "Held", UDim2.fromScale(1, 3))
	-- placed from the far edge, and half way
	for _, case in { { "End", 1 }, { "Mid", 0.5 } } do
		for _, auto in { "Y", "XY" } do
			local at = Box(Case("at" .. case[1] .. auto .. mode, m, m, Auto[auto]), "Held", Fixed(50, 40))
			at.Position, at.AnchorPoint = UDim2.fromScale(case[2], case[2]), Vector2.new(case[2], case[2])
			local frame = Case("at" .. case[1] .. auto .. "Tall" .. mode, m, m, Auto[auto])
			at = Box(frame, "Held", Fixed(50, 40))
			at.Position, at.AnchorPoint = UDim2.fromScale(case[2], case[2]), Vector2.new(case[2], case[2])
			Box(frame, "Tall", Fixed(20, 200))
		end
	end
	-- a list
	for _, case in { { "Few", 1 }, { "Near", 2 }, { "Many", 5 } } do
		local frame = Case("list" .. case[1] .. mode, m, m, Auto.Y)
		List(frame, { Padding = UDim.new(0, 2) })
		for i = 1, case[2] do Box(frame, "Row" .. i, UDim2.new(1, 0, 0, 41), i) end
		frame = Case("listBoth" .. case[1] .. mode, m, m, Auto.XY)
		List(frame, { Padding = UDim.new(0, 2) })
		for i = 1, case[2] do Box(frame, "Row" .. i, UDim2.new(1, 0, 0, 41), i) end
	end
	local frame = Case("listWhole" .. mode, m, m, Auto.Y)
	List(frame)
	Box(frame, "Row", Whole, 1)
	frame = Case("listWholeBoth" .. mode, m, m, Auto.XY)
	List(frame)
	Box(frame, "Row", Whole, 1)
	-- what comes later
	frame = Case("laterWhole" .. mode, m, m, Auto.XY)
	Box(frame, "Held", Fixed(50, 40))
	table.insert(Later, { frame, function(f) Box(f, "Whole", Whole) end })
	frame = Case("laterSmall" .. mode, m, m, Auto.XY)
	Box(frame, "Held", Fixed(200, 200))
	table.insert(Later, { frame, function(f) f.Held.Size = Fixed(142, 84) end })
	frame = Case("laterBig" .. mode, m, m, Auto.XY)
	Box(frame, "Held", Fixed(50, 40))
	table.insert(Later, { frame, function(f) f.Held.Size = Fixed(142, 84) end })
	frame = Case("laterGone" .. mode, m, m, Auto.XY)
	Box(frame, "Held", Whole)
	table.insert(Later, { frame, function(f) f.Held.Size = Fixed(130, 70) end })
end
local function Say(frame, name)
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
	print(name .. ": " .. table.concat(out, " | "))
end
for _, frame in All do Say(frame, frame.Name) end
for _, later in Later do later[2](later[1]) end
for _, later in Later do Say(later[1], later[1].Name .. " after") end
