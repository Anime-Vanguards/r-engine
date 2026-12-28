-- The room of an automatic canvas: padding, bars, sideways ones, and what lists and frames in it make of that room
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
local function GapList(parent, scale)
	List(parent, false, { Padding = UDim.new(scale, 0) })
end
local function Rows(parent, count, height)
	for index = 1, count do Item(parent, UDim2.fromOffset(50, height or 10), nil, index) end
end
local function Pads(parent, left, right, top, bottom, part)
	local pad = Instance.new("UIPadding")
	pad.PaddingLeft, pad.PaddingRight = UDim.new(0, left), UDim.new(0, right)
	pad.PaddingTop, pad.PaddingBottom = UDim.new(part or 0, top), UDim.new(0, bottom)
	pad.Parent = parent
end
local function Sized(height) return { Size = UDim2.fromOffset(150, height) } end
In("roomPadTop", function(room)
	local canvas = Window(room)
	Pads(canvas, 0, 0, 8, 12)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("roomPadScaled", function(room)
	local canvas = Window(room, Sized(100))
	Pads(canvas, 0, 0, 0, 0, 0.2)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("roomPadScaledCanvas", function(room)
	local canvas = Window(room, Sized(100), UDim2.fromOffset(0, 200))
	Pads(canvas, 0, 0, 0, 0, 0.2)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("roomPadListed", function(room)
	local canvas = Window(room)
	Pads(canvas, 0, 0, 8, 12)
	List(canvas, false)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("roomBarInset", function(room)
	local always = Enum.ScrollBarInset.Always
	Words(Window(room, { ScrollBarThickness = 12, VerticalScrollBarInset = always, HorizontalScrollBarInset = always, Size = UDim2.fromOffset(150, 62) }), Wide, Y, nil, Tall)
end)
In("roomScale", function(room)
	local canvas = Window(room, Sized(80))
	Scale(canvas, 1.5)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("roomLimit", function(room)
	local canvas = Window(room, Sized(200))
	Limit(canvas, nil, Vector2.new(1000, 60))
	Words(canvas, Wide, Y, nil, Tall)
end)
In("roomPart", function(room) Words(Window(room, { Size = UDim2.new(0, 150, 0.2, 0) }), Wide, Y, nil, Tall) end)
In("roomPartLower", function(room) Words(Window(room, Sized(100)), Wide, Y, { Position = UDim2.fromScale(0, 0.5) }, Tall) end)
In("roomPartLowerCanvas", function(room) Words(Window(room, Sized(100), UDim2.fromOffset(0, 160)), Wide, Y, { Position = UDim2.fromScale(0, 0.5) }, Tall) end)
In("roomAnchored", function(room) Words(Window(room, Sized(100)), Wide, Y, { Position = UDim2.fromScale(0, 0.5), AnchorPoint = Vector2.new(0, 0.5) }, Tall) end)
In("roomBox", function(room) Words(Box(Window(room), UDim2.fromOffset(150, 200)), Wide, Y, nil, Tall) end)
In("roomBoxHalf", function(room) Words(Box(Window(room, Sized(120)), UDim2.fromScale(1, 0.5)), Wide, Y, nil, Tall) end)
In("roomBoxHalfCanvas", function(room) Words(Box(Window(room, Sized(120), UDim2.fromOffset(0, 240)), UDim2.fromScale(1, 0.5)), Wide, Y, nil, Tall) end)
In("roomInner", function(room) Words(Auto(Box(Window(room), UDim2.fromOffset(150, 200)), "F", Wide, nil, Y), Wide, Y, nil, Tall) end)
In("gapSelf", function(room)
	local canvas = Window(room)
	GapList(canvas, 0.1)
	Rows(canvas, 3, 40)
end)
local function Gaps(name, windowHeight, canvasSize, size, rowHeight, props)
	In(name, function(room)
		local frame = Auto(Window(room, Sized(windowHeight), canvasSize), "F", size, props, Y)
		GapList(frame, 0.1)
		Rows(frame, 3, rowHeight)
	end)
end
Gaps("gapFrame", 60, nil, Wide, 40)
Gaps("gapFrameLow", 200, nil, Wide, 10)
Gaps("gapFrameBased", 60, nil, UDim2.fromScale(1, 0.5), 40)
Gaps("gapFrameWhole", 60, nil, Whole, 40)
Gaps("gapFrameCanvas", 60, UDim2.fromOffset(0, 100), Whole, 40)
Gaps("gapFrameWholeLow", 200, nil, Whole, 10)
Gaps("gapLower", 100, nil, Whole, 40, { Position = UDim2.fromOffset(0, 40) })
In("gapFrameListed", function(room)
	local canvas = Window(room)
	List(canvas, false)
	for index = 1, 2 do
		local frame = Auto(canvas, "F", Wide, { LayoutOrder = index }, Y)
		GapList(frame, 0.1)
		Rows(frame, 3, 40)
	end
end)
In("gapFrameListedWhole", function(room)
	local canvas = Window(room)
	List(canvas, false)
	for index = 1, 2 do
		local frame = Auto(canvas, "F", Whole, { LayoutOrder = index }, Y)
		GapList(frame, 0.1)
		Rows(frame, 3, 40)
	end
end)
In("gapDeep", function(room)
	local frame = Auto(Auto(Window(room), "O", Whole, nil, Y), "F", Whole, nil, Y)
	GapList(frame, 0.1)
	Rows(frame, 3, 40)
end)
In("gapDeepWide", function(room)
	local frame = Auto(Auto(Window(room), "O", Wide, nil, Y), "F", Whole, nil, Y)
	GapList(frame, 0.1)
	Rows(frame, 3, 40)
end)
In("gapDeepBox", function(room)
	local frame = Auto(Box(Auto(Window(room), "O", Wide, nil, Y), Whole), "F", Whole, nil, Y)
	GapList(frame, 0.1)
	Rows(frame, 3, 40)
end)
In("partFrame", function(room) Frame(Auto(Window(room), "F", Wide, nil, Y), "P", UDim2.new(1, 0, 0.5, 10)) end)
In("partFrameWhole", function(room) Frame(Auto(Window(room), "F", Whole, nil, Y), "P", UDim2.new(1, 0, 0.5, 40)) end)
In("flexFrame", function(room)
	local frame = Auto(Window(room), "F", Whole, nil, Y)
	List(frame, false, { VerticalFlex = Enum.UIFlexAlignment.Fill })
	Rows(frame, 3, 10)
end)
In("aspectFrame", function(room)
	local frame = Auto(Window(room), "F", UDim2.fromOffset(100, 20), nil, Y)
	local ratio = Instance.new("UIAspectRatioConstraint")
	ratio.AspectRatio = 1
	ratio.Parent = frame
	GapList(frame, 0.1)
	Rows(frame, 2, 10)
end)
local function Side(room, canvasSize, props)
	local all = { AutomaticCanvasSize = X }
	for key, value in props or {} do all[key] = value end
	return Canvas(room, UDim2.fromOffset(100, 80), canvasSize, all)
end
local Far = UDim2.fromOffset(180, 0)
In("sideWords", function(room) Words(Side(room), nil, XY, nil, Tall) end)
In("sideCanvas", function(room) Words(Side(room, Far), nil, XY, nil, Tall) end)
In("sideCanvasWide", function(room) Words(Side(room, Far), Wide, Y, nil, Tall) end)
In("sideX", function(room) Words(Side(room), UDim2.fromOffset(0, 60), X, nil, Tall) end)
In("sideXCanvas", function(room) Words(Side(room, Far), UDim2.fromOffset(0, 60), X, nil, Tall) end)
In("sideXLoose", function(room) Words(Side(room), UDim2.fromOffset(0, 20), X, nil, Tall, true) end)
In("sideFrame", function(room) Words(Auto(Side(room, Far), "F"), nil, XY, nil, Tall) end)
In("sideListed", function(room)
	local canvas = Side(room, Far)
	List(canvas, true)
	Words(canvas, nil, XY, nil, Tall)
	Item(canvas, UDim2.fromOffset(60, 10), nil, 2)
end)
In("sideListedSecond", function(room)
	local canvas = Side(room)
	List(canvas, true)
	Item(canvas, UDim2.fromOffset(60, 10), nil, 1)
	Words(canvas, nil, XY, { LayoutOrder = 2 }, Tall)
end)
In("bothCanvas", function(room) Words(Side(room, UDim2.fromOffset(180, 140), { AutomaticCanvasSize = XY }), nil, XY, nil, Tall) end)
In("bothPadded", function(room)
	local canvas = Side(room, nil, { AutomaticCanvasSize = XY })
	Pads(canvas, 6, 9, 4, 5)
	Words(canvas, nil, XY, nil, Tall)
end)
Say()
