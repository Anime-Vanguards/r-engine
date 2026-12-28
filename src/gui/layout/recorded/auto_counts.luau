-- What an automatic frame counts of the boxes in it: wrapping and flex lists, automatic frames with a scaled Size, canvases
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
local function Items(box, count, wraps, props, grow)
	local all = { Wraps = wraps or nil }
	for key, value in props or {} do all[key] = value end
	List(box, true, all)
	for index = 1, count do
		local item = Item(box, UDim2.fromOffset(60, 10), nil, index)
		if grow then Flex(item, grow) end
	end
end
local High = UDim2.new(1, 0, 0, 40)
In("wrapRow", function(room) Items(Box(Auto(room, "A"), High), 3, true) end)
In("wrapPlus", function(room) Items(Box(Auto(room, "A"), UDim2.new(1, 20, 1, 10)), 3, true) end)
In("wrapPadded", function(room)
	local box = Box(Auto(room, "A"), High)
	Pad(box, 10, 20)
	Items(box, 3, true)
end)
In("wrapFixedWide", function(room) Items(Box(Auto(room, "A"), UDim2.new(0, 100, 1, 0)), 3, true) end)
In("wrapOnlyY", function(room) Items(Box(Auto(room, "A", UDim2.fromOffset(130, 0), nil, Y), Whole), 5, true) end)
In("wrapOnlyYPart", function(room) Items(Box(Auto(room, "A", UDim2.fromOffset(130, 0), nil, Y), UDim2.new(1, 0, 0.1, 5)), 5, true) end)
In("wrapBelow", function(room) Items(Box(Box(Auto(room, "A"), Whole), High), 3, true) end)
In("wrapBelowWide", function(room) Items(Box(Box(Auto(room, "A"), Whole), Wide, Y), 5, true) end)
In("wrapListed", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Items(Box(a, High), 3, true)
end)
In("wrapListedTall", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Items(Box(a, Wide, Y), 5, true)
end)
In("fillRow", function(room) Items(Box(Auto(room, "A"), High), 2, false, { HorizontalFlex = Enum.UIFlexAlignment.Fill }) end)
In("fillTall", function(room) Items(Box(Auto(room, "A"), Wide, Y), 2, false, { HorizontalFlex = Enum.UIFlexAlignment.Fill }) end)
In("spaceRow", function(room) Items(Box(Auto(room, "A"), High), 2, false, { HorizontalFlex = Enum.UIFlexAlignment.SpaceBetween }) end)
In("crossRow", function(room) Items(Box(Auto(room, "A"), High), 2, false, { VerticalFlex = Enum.UIFlexAlignment.Fill }) end)
In("growRow", function(room) Items(Box(Auto(room, "A"), High), 2, false, nil, "Grow") end)
In("growTall", function(room) Items(Box(Auto(room, "A"), Wide, Y), 2, false, nil, "Grow") end)
In("rowPlain", function(room) Items(Box(Auto(room, "A"), High), 2) end)
-- automatic frames with a scaled Size below a scaled box
local function Base(parent, size, auto, item) Item(Auto(parent, "B", size, nil, auto), item or UDim2.fromOffset(10, 10)) end
In("baseHalf", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.8), Y) end)
In("basePlus", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.new(1, 0, 0.8, 20), Y) end)
In("baseBig", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.8), Y, UDim2.fromOffset(10, 70)) end)
In("baseBigger", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.8), Y, UDim2.fromOffset(10, 200)) end)
In("baseWide", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(0.5, 1)), UDim2.fromScale(0.8, 0.5), X) end)
In("baseBoth", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(0.5, 0.5)), UDim2.fromScale(0.8, 0.8), XY) end)
In("baseDirect", function(room) Base(Auto(room, "A"), UDim2.fromScale(0.8, 0.8), XY) end)
In("baseDeep", function(room) Base(Box(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.8), Y) end)
In("baseWords", function(room) Words(Box(Auto(room, "A"), Half, Y), UDim2.fromScale(0.8, 0), XY, nil, Short) end)
In("baseOffset", function(room) Base(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.fromOffset(30, 40), Y) end)
In("basePlain", function(room) Item(Box(Box(Auto(room, "A"), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.8)), UDim2.fromOffset(10, 10)) end)
-- canvases with an automatic canvas
local function Long1(canvas) Words(canvas, Wide, Y) end
In("canvasFixed", function(room) Long1(Canvas(Auto(room, "A"), UDim2.fromOffset(60, 40), nil, { AutomaticCanvasSize = Y })) end)
In("canvasFixedOnlyY", function(room) Long1(Canvas(Auto(room, "A", UDim2.fromOffset(120, 0), nil, Y), UDim2.fromOffset(60, 40), nil, { AutomaticCanvasSize = Y })) end)
In("canvasWideOnlyY", function(room) Long1(Canvas(Auto(room, "A", UDim2.fromOffset(120, 0), nil, Y), UDim2.new(0.5, 0, 0, 40), nil, { AutomaticCanvasSize = Y })) end)
In("canvasPartOnlyY", function(room) Long1(Canvas(Auto(room, "A", UDim2.fromOffset(120, 0), nil, Y), UDim2.fromScale(0.5, 0.1), nil, { AutomaticCanvasSize = Y })) end)
In("canvasStatic", function(room) Long1(Canvas(room, UDim2.fromOffset(60, 40), nil, { AutomaticCanvasSize = Y })) end)
In("canvasListed", function(room)
	local canvas = Canvas(Beside(room), UDim2.new(0.5, 0, 0, 40), nil, { AutomaticCanvasSize = Y })
	List(canvas, false)
	Long1(canvas)
end)
In("canvasItself", function(room)
	local canvas = Canvas(room, UDim2.fromOffset(60, 0), nil, { AutomaticSize = Y, AutomaticCanvasSize = Y })
	Limit(canvas, nil, Vector2.new(500, 40))
	Long1(canvas)
end)
-- in an item of a list with flex
local function FlexItem(room, size, auto)
	local a = Auto(room, "A")
	List(a, false)
	Flex(Frame(a, "Last", UDim2.fromOffset(10, 10), nil, { LayoutOrder = 2 }), "Fill")
	return Auto(a, "Item", size, nil, auto)
end
In("flexBase", function(room) Base(Box(FlexItem(room, UDim2.fromOffset(120, 0), Y), UDim2.fromScale(1, 0.5)), UDim2.fromScale(1, 0.8), Y) end)
In("flexBaseList", function(room)
	local b = Auto(Box(FlexItem(room, UDim2.fromOffset(120, 0), Y), UDim2.fromScale(1, 0.5)), "B", UDim2.fromScale(1, 0.8), nil, Y)
	List(b, false)
	Item(b, UDim2.fromOffset(10, 10))
end)
In("flexBaseNone", function(room)
	local b = Auto(Box(FlexItem(room, UDim2.fromOffset(120, 0), Y), UDim2.fromScale(1, 0.5)), "B", UDim2.fromScale(1, 0), nil, Y)
	List(b, false, { Padding = UDim.new(0.1, 0) })
	for index = 1, 3 do Item(b, UDim2.fromOffset(60, 10), nil, index) end
end)
In("flexWide", function(room) Words(FlexItem(room, UDim2.fromScale(1, 0), Y), Wide, Y) end)
In("flexWideHalf", function(room) Words(Box(FlexItem(room, UDim2.fromScale(1, 0), Y), Half, Y), Wide, Y) end)
Say()
