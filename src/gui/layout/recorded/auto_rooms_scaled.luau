-- Scaled boxes in automatic frames, in rooms of other widths: scales, grids and wrapping lists in a box narrower than its room, canvases, gaps
local Long, Short = "Which units would you like to unequip", "Hi there"
local function Words(parent, size, auto, props, text, loose)
	local label = Instance.new("TextLabel")
	label.Name, label.Size, label.AutomaticSize = "Words", size or UDim2.new(), auto or XY
	label.Font, label.TextSize, label.TextWrapped, label.Text = Enum.Font.SourceSans, 18, not loose, text or Long
	for key, value in props or {} do label[key] = value end
	label.Parent = parent
	return label
end
local function At(x, anchor) return { Position = UDim2.fromScale(x, 0), AnchorPoint = Vector2.new(anchor or 0, 0) } end
local function In(name, build, wide)
	Case(name, function(root)
		if Flip then return false end
		build(Frame(root, "Room", UDim2.fromOffset(wide or 200, 300)))
	end)
end
local function Auto(parent, name, size, props, auto) return Frame(parent, name, size or UDim2.new(), auto or XY, props) end
local function Box(parent, size, auto, props) return Frame(parent, "Box", size, auto, props) end
local Whole, Wide, Half = UDim2.fromScale(1, 1), UDim2.fromScale(1, 0), UDim2.fromScale(0.5, 0)
local Row = UDim2.new(1, 0, 0, 20)
local function Two(parent, props) return Box(parent, Wide, Y, props) end
local function Limit(parent, min, max)
	local limit = Instance.new("UISizeConstraint")
	limit.MinSize, limit.MaxSize = min or Vector2.zero, max or Vector2.new(math.huge, math.huge)
	limit.Parent = parent
end
local function Scale(parent, value)
	local scale = Instance.new("UIScale")
	scale.Scale = value
	scale.Parent = parent
end
local function Cells(parent, count)
	local grid = Instance.new("UIGridLayout")
	grid.CellSize, grid.CellPadding, grid.SortOrder = UDim2.fromOffset(60, 10), UDim2.fromOffset(5, 5), Enum.SortOrder.LayoutOrder
	grid.Parent = parent
	for index = 1, count do Frame(parent, "C", UDim2.new(), nil, { LayoutOrder = index }) end
end
local function Wraps(parent, count)
	List(parent, true, { Wraps = true })
	for index = 1, count do Frame(parent, "I", UDim2.fromOffset(60, 10), nil, { LayoutOrder = index }) end
end
local function Canvas(parent, size, canvasSize, props)
	local canvas = Instance.new("ScrollingFrame")
	canvas.Name, canvas.Size, canvas.ScrollBarThickness, canvas.CanvasSize, canvas.BorderSizePixel = "Canvas", size, 0, canvasSize or UDim2.new(), 0
	for key, value in props or {} do canvas[key] = value end
	canvas.Parent = parent
	return canvas
end
In("gridHalf", function(room) Cells(Box(Auto(room, "A"), Half, Y), 5) end, 300)
In("wrapHalf", function(room) Wraps(Box(Auto(room, "A"), Half, Y), 5) end, 300)
In("gridHalfFull", function(room) Cells(Box(Auto(room, "A"), UDim2.fromScale(0.5, 1)), 5) end, 300)
In("wrapHalfFull", function(room) Wraps(Box(Auto(room, "A"), UDim2.fromScale(0.5, 1)), 5) end, 300)
In("gridHalfOnlyX", function(room) Cells(Box(Auto(room, "A", UDim2.fromOffset(0, 50), nil, X), Half, Y), 5) end, 300)
In("gridHalfBelow", function(room) Cells(Two(Box(Auto(room, "A"), Half, Y)), 5) end, 300)
In("gridAutoHalf", function(room) Cells(Auto(Box(Auto(room, "A"), Half, Y), "B"), 5) end, 300)
In("gridListHalf", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Cells(Box(a, Half, Y), 5)
end, 300)
In("gridTextHalf", function(room)
	local box = Box(Auto(room, "A"), Half, Y)
	Words(box, Wide, Y)
	Cells(Two(box, { Position = UDim2.fromOffset(0, 60) }), 5)
end, 300)
for name, value in { Half = 0.5, More = 1.5, Less = 0.8 } do
	In("aScaled" .. name, function(room)
		local a = Auto(room, "A")
		Scale(a, value)
		Words(Box(a, Half, Y), Wide, Y)
	end)
	In("aScaledDirect" .. name, function(room)
		local a = Auto(room, "A")
		Scale(a, value)
		Words(a, Wide, Y)
	end)
	In("aScaledPlace" .. name, function(room)
		local a = Auto(room, "A")
		Scale(a, value)
		Words(a, nil, nil, At(0.5))
	end)
	In("roomScaled" .. name, function(room)
		Scale(room, value)
		Words(Box(Auto(room, "A"), Half, Y), Wide, Y)
	end)
	In("roomScaledDirect" .. name, function(room)
		Scale(room, value)
		Words(Auto(room, "A"), Wide, Y)
	end)
	In("boxScaled" .. name, function(room)
		local box = Box(Auto(room, "A"), Half, Y)
		Scale(box, value)
		Words(box, Wide, Y)
	end)
	In("wordsScaled" .. name, function(room) Scale(Words(Box(Auto(room, "A"), Half, Y), Wide, Y), value) end)
end
local function Beside(room)
	local a = Auto(room, "A")
	Frame(a, "Side", UDim2.fromOffset(120, 10))
	return a
end
In("canvasWide", function(room) Words(Canvas(Beside(room), UDim2.fromScale(0.5, 0.2), UDim2.fromOffset(160, 0)), nil, nil, At(0.5)) end)
In("canvasHalf", function(room) Words(Canvas(Beside(room), UDim2.fromScale(0.5, 0.2), UDim2.fromScale(0.75, 0)), nil, nil, At(0.5)) end)
In("canvasTall", function(room) Words(Canvas(Beside(room), UDim2.new(0.5, 0, 0, 40), nil, { AutomaticCanvasSize = Y }), Wide, Y) end)
In("canvasBar", function(room)
	Words(Canvas(Beside(room), UDim2.new(0.5, 0, 0, 40), UDim2.fromOffset(0, 200), { ScrollBarThickness = 12, VerticalScrollBarInset = Enum.ScrollBarInset.ScrollBar }), Wide, Y)
end)
In("canvasPadded", function(room)
	local canvas = Canvas(Beside(room), UDim2.new(0.5, 0, 0, 40))
	Pad(canvas, 10, 20)
	Words(canvas, Wide, Y)
end)
In("canvasAuto", function(room) Words(Canvas(Beside(room), UDim2.new(0.5, 0, 0, 40), nil, { AutomaticCanvasSize = X }), nil, nil, At(0.5)) end)
In("canvasText", function(room) Words(Box(Canvas(Beside(room), UDim2.new(1, 0, 0, 40)), Half, Y), Wide, Y) end)
-- (scaled gaps below a box that is half as high as its room)
local function Gaps(parent)
	local list = Auto(Box(parent, UDim2.new(0, 120, 0.5, 0)), "B", UDim2.fromScale(1, 0.8), nil, Y)
	List(list, false, { Padding = UDim.new(0.1, 0) })
	for index = 1, 3 do Frame(list, "I", UDim2.fromOffset(60, 10), nil, { LayoutOrder = index }) end
end
In("gapHalf", function(room) Gaps(Auto(room, "A")) end)
In("gapHalfList", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Gaps(a)
end)
In("gapFlexItem", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Flex(Frame(a, "Last", UDim2.fromOffset(10, 10), nil, { LayoutOrder = 2 }), "Fill")
	Gaps(Auto(a, "Item", UDim2.new(0, 120, 0, 0), nil, Y))
end)
local function Flexed(room, build)
	List(room, true)
	local item = Auto(room, "Item")
	Flex(item, "Shrink")
	build(item)
	Frame(room, "Last", UDim2.fromOffset(50, 10), nil, { LayoutOrder = 2 })
end
In("flexText", function(room) Flexed(room, function(item) Words(Box(item, Half, Y), Wide, Y) end) end)
In("flexTextWhole", function(room) Flexed(room, function(item) Words(Two(item), Wide, Y) end) end)
In("flexTextPlace", function(room) Flexed(room, function(item) Words(Box(item, Whole), nil, nil, At(0.5)) end) end)
Say()
