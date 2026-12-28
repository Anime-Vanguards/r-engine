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
local Size = Enum.AutomaticSize.Y
local function Words(frame, text, size)
	local label = Instance.new("TextLabel")
	label.Name, label.Size, label.AutomaticSize, label.TextWrapped = "Words", size or UDim2.fromScale(1, 0), Size, true
	label.FontFace, label.TextSize, label.Text = Font.new("rbxasset://fonts/families/SourceSansPro.json"), 18, text
	label.Parent = frame
	return label
end
local function Shaped(frame, aspect, size)
	local box = Box(frame, "Shaped", size or UDim2.new(1, 0, 0, 500))
	local shape = Instance.new("UIAspectRatioConstraint")
	shape.AspectRatio, shape.DominantAxis, shape.AspectType = aspect, Enum.DominantAxis.Width, Enum.AspectType.FitWithinMaxSize
	shape.Parent = box
	return box
end
-- (two lines of 18 px in 150, three in 138)
local Tight = "wide wide wide wide if wide wide wide wide if"
for _, mode in { "Bar", "Always", "None" } do
	local m = if mode == "Bar" then Inset.ScrollBar elseif mode == "None" then Inset.None else Inset.Always
	for _, side in { "Down", "Both" } do
		local across = if side == "Both" then m else Inset.None
		for _, held in { "Plain", "List" } do
			local name = held .. side .. mode
			local function New(kind)
				local frame = Case(kind .. name, across, m, Auto.Y)
				if held == "List" then List(frame) end
				return frame
			end
			local at
			if held == "List" then
				at = New("words"); Words(at, Tight).LayoutOrder = 1; Words(at, Tight).LayoutOrder = 2
			end
			at = New("wordsBox"); at.Size = Fixed(150, 44); Words(at, Tight)
			-- (lower in a narrower window)
			at = New("low"); Shaped(at, 150 / 95)
			at = New("lowMore"); Shaped(at, 150 / 120)
			at = New("lowFits"); Shaped(at, 150 / 85)
			-- (two cells to a line in 150, one in 138)
			if held == "Plain" then
				at = New("cells")
				local grid = Instance.new("UIGridLayout")
				grid.CellSize, grid.CellPadding = Fixed(70, 40), Fixed(5, 5)
				grid.Parent = at
				for i = 1, 4 do Box(at, "Cell" .. i, Fixed(0, 0), i) end
			end
			-- (it fits in 150 at first, or not)
			at = New("laterFits"); Box(at, "Held", Fixed(20, 200)); Words(at, Tight).LayoutOrder = 1; Words(at, Tight).LayoutOrder = 2
			table.insert(Later, { at, function(f) f.Held.Visible = false end })
		end
	end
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
