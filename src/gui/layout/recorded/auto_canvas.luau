-- How high automatic text gets in a canvas with an automatic size that is lower than the text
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
local function Beside(room)
	local a = Auto(room, "A")
	Frame(a, "Side", UDim2.fromOffset(120, 10))
	return a
end
local function Item(parent, size, name, order) return Frame(parent, name or "I", size, nil, { LayoutOrder = order }) end
local Tall = string.rep("Which units would you like to unequip ", 4) .. "now"
local Broken = string.rep("line\n", 7) .. "last"
local function Window(room, props, canvasSize)
	local all = { AutomaticCanvasSize = Y }
	for key, value in props or {} do all[key] = value end
	return Canvas(room, UDim2.fromOffset(150, 60), canvasSize, all)
end
In("tallPlain", function(room) Words(Window(room), Wide, Y, nil, Tall) end)
In("tallListed", function(room)
	local canvas = Window(room)
	List(canvas, false)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("tallSecond", function(room)
	local canvas = Window(room)
	List(canvas, false)
	Item(canvas, UDim2.fromOffset(50, 30), nil, 1)
	Words(canvas, Wide, Y, { LayoutOrder = 2 }, Tall)
end)
In("tallLower", function(room) Words(Window(room), Wide, Y, { Position = UDim2.fromOffset(0, 25) }, Tall) end)
In("tallFramed", function(room) Words(Auto(Window(room), "F", Wide, nil, Y), Wide, Y, nil, Tall) end)
In("tallFramedListed", function(room)
	local canvas = Window(room)
	List(canvas, false)
	local frame = Auto(canvas, "F", Wide, nil, Y)
	List(frame, false)
	Words(frame, Wide, Y, nil, Tall)
	Item(frame, UDim2.fromOffset(50, 30), nil, 2)
end)
In("tallXY", function(room) Words(Window(room), nil, XY, nil, Tall) end)
In("tallBased", function(room) Words(Window(room), UDim2.new(1, 0, 0, 80), Y, nil, Tall) end)
In("tallRich", function(room) Words(Window(room), Wide, Y, { RichText = true }, Tall) end)
In("tallLines", function(room) Words(Window(room), Wide, Y, nil, Broken, true) end)
In("tallLinesWrapped", function(room) Words(Window(room), Wide, Y, nil, Broken) end)
In("tallCanvas", function(room) Words(Window(room, nil, UDim2.fromOffset(0, 100)), Wide, Y, nil, Tall) end)
In("tallCanvasPart", function(room) Words(Window(room, nil, UDim2.fromScale(0, 0.3)), Wide, Y, nil, Tall) end)
In("tallNotAuto", function(room) Words(Window(room, { AutomaticCanvasSize = None }), Wide, Y, nil, Tall) end)
In("tallNotAutoCanvas", function(room) Words(Window(room, { AutomaticCanvasSize = None }, UDim2.fromOffset(0, 100)), Wide, Y, nil, Tall) end)
In("tallXYCanvas", function(room) Words(Window(room, { AutomaticCanvasSize = XY }), Wide, Y, nil, Tall) end)
In("tallPadded", function(room)
	local canvas = Window(room)
	Pad(canvas, 5, 5)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("tallFrame", function(room) Words(Frame(room, "Fixed", UDim2.fromOffset(150, 60)), Wide, Y, nil, Tall) end)
In("tallButton", function(room)
	local canvas = Window(room)
	List(canvas, false)
	for index = 1, 3 do Words(canvas, Wide, Y, { LayoutOrder = index }, Tall) end
end)
In("tallBar", function(room) Words(Window(room, { ScrollBarThickness = 12 }), Wide, Y, nil, Tall) end)
Say()
