local Inset, Auto = Enum.ScrollBarInset, Enum.AutomaticSize
local All = {}
local function Case(name, across, down, auto, canvas, content, props)
	local frame = Instance.new("ScrollingFrame")
	frame.Name, frame.Size, frame.ScrollBarThickness, frame.BorderSizePixel = name, UDim2.fromOffset(150, 90), 12, 0
	frame.VerticalScrollBarInset, frame.HorizontalScrollBarInset = down, across
	frame.AutomaticCanvasSize, frame.CanvasSize = auto, canvas
	for key, value in props or {} do frame[key] = value end
	local whole = Instance.new("Frame")
	whole.Name, whole.Size = "Whole", UDim2.fromScale(1, 1)
	whole.Parent = frame
	if content then
		local held = Instance.new("Frame")
		held.Name, held.Size = "Held", content
		held.Parent = frame
	end
	frame.Parent = Gui
	table.insert(All, frame)
end
local Fixed = UDim2.fromOffset
local modes = { None = Inset.None, Bar = Inset.ScrollBar, Always = Inset.Always }
for _, mode in { "None", "Bar", "Always" } do
	local m = modes[mode]
	-- both bars that way
	Case("still" .. mode, m, m, Auto.None, Fixed(0, 0))
	Case("fits" .. mode, m, m, Auto.None, Fixed(100, 50))
	Case("exact" .. mode, m, m, Auto.None, Fixed(150, 90))
	Case("near" .. mode, m, m, Auto.None, Fixed(142, 82))
	Case("tall" .. mode, m, m, Auto.None, Fixed(0, 300))
	Case("wide" .. mode, m, m, Auto.None, Fixed(300, 0))
	Case("both" .. mode, m, m, Auto.None, Fixed(300, 300))
	Case("autoYFits" .. mode, m, m, Auto.Y, Fixed(0, 0), Fixed(50, 40))
	Case("autoYNear" .. mode, m, m, Auto.Y, Fixed(0, 0), Fixed(50, 84))
	Case("autoYTall" .. mode, m, m, Auto.Y, Fixed(0, 0), Fixed(50, 200))
	Case("autoXFits" .. mode, m, m, Auto.X, Fixed(0, 0), Fixed(50, 40))
	Case("autoXWide" .. mode, m, m, Auto.X, Fixed(0, 0), Fixed(200, 40))
	Case("autoXYFits" .. mode, m, m, Auto.XY, Fixed(0, 0), Fixed(50, 40))
	Case("autoXYBoth" .. mode, m, m, Auto.XY, Fixed(0, 0), Fixed(200, 200))
	-- one bar that way
	Case("downOnlyFits" .. mode, Inset.None, m, Auto.None, Fixed(100, 50))
	Case("downOnlyTall" .. mode, Inset.None, m, Auto.None, Fixed(0, 300))
	Case("acrossOnlyFits" .. mode, m, Inset.None, Auto.None, Fixed(100, 50))
	Case("leftFits" .. mode, m, m, Auto.None, Fixed(100, 50), nil, { VerticalScrollBarPosition = Enum.VerticalScrollBarPosition.Left })
	Case("leftTall" .. mode, m, m, Auto.None, Fixed(0, 300), nil, { VerticalScrollBarPosition = Enum.VerticalScrollBarPosition.Left })
	Case("onlyXTall" .. mode, m, m, Auto.None, Fixed(0, 300), nil, { ScrollingDirection = Enum.ScrollingDirection.X })
	Case("borderFits" .. mode, m, m, Auto.None, Fixed(100, 50), nil, { BorderSizePixel = 3 })
end
for _, frame in All do
	local w, c, at = frame.AbsoluteWindowSize, frame.AbsoluteCanvasSize, frame.AbsolutePosition
	local out = { string.format("window %.2f %.2f canvas %.2f %.2f", w.X, w.Y, c.X, c.Y) }
	for _, child in frame:GetChildren() do
		local p, s = child.AbsolutePosition - at, child.AbsoluteSize
		table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, p.X, p.Y, s.X, s.Y))
	end
	print(frame.Name .. ": " .. table.concat(out, " | "))
end
