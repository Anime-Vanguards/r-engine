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
local Modes = { None = Inset.None, Bar = Inset.ScrollBar, Always = Inset.Always }
for _, mode in { "None", "Bar", "Always" } do
	local m = Modes[mode]
	for _, axis in { "Y", "X", "XY" } do
		local auto = Auto[axis]
		local name = axis .. mode
		-- where a child placed from the far edge ends, 30 px past it and 20 px short of it
		Box(Case("past" .. name, m, m, auto), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Box(Case("short" .. name, m, m, auto), "Held", Fixed(50, 40), UDim2.new(1, -20, 1, -20))
		Box(Case("half" .. name, m, m, auto), "Held", Fixed(150, 90), UDim2.new(0.5, 0, 0.5, 0))
		Box(Case("anchored" .. name, m, m, auto), "Held", Fixed(50, 40), UDim2.new(1, 25, 1, 25), Vector2.one)
		-- the same beside something larger
		local frame = Case("pastTall" .. name, m, m, auto)
		Box(frame, "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Box(frame, "Tall", Fixed(20, 200))
		frame = Case("pastWide" .. name, m, m, auto)
		Box(frame, "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Box(frame, "Wide", Fixed(300, 20))
		-- and in a canvas with a size of its own
		Box(Case("pastCanvas" .. name, m, m, auto, Fixed(170, 110)), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Box(Case("pastBoth" .. name, m, m, auto, Fixed(300, 300)), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		frame = Case("pastPads" .. name, m, m, auto)
		Pad(frame, UDim.new(0, 4), UDim.new(0, 6), UDim.new(0, 3), UDim.new(0, 5))
		Box(frame, "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		-- a scaled box and a scaled place
		Box(Case("scaled" .. name, m, m, auto), "Held", UDim2.fromScale(0.5, 0.5), UDim2.fromScale(0.8, 0.8))
		-- what is in a scaled box
		Box(Box(Case("inside" .. name, m, m, auto), "Held", UDim2.fromScale(1, 1)), "Deep", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
		Box(Case("border" .. name, m, m, auto, nil, { BorderSizePixel = 3 }), "Held", Fixed(50, 40), UDim2.new(1, 30, 1, 30))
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
