-- Size limits on automatic frames, automatic frames in one another with scaled sizes, and labels with a UIScale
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
local function Rise(parent, size, props) return Auto(parent, "F", size, props, Y) end
local Forty = Vector2.new(1000, 40)
-- a MaxSize and the text, lists and frames under it
In("limitPlain", function(room)
	local a = Rise(room, Wide)
	Limit(a, nil, Forty)
	Words(a, Wide, Y, nil, Tall)
end)
In("limitListed", function(room)
	local a = Rise(room, Wide)
	Limit(a, nil, Forty)
	List(a, false)
	Words(a, Wide, Y, nil, Tall)
end)
In("limitDeep", function(room)
	local a = Rise(room, Wide)
	Limit(a, nil, Forty)
	Words(Rise(a, Wide), Wide, Y, nil, Tall)
end)
In("limitInner", function(room)
	local a = Rise(Rise(room, Wide), Wide)
	Limit(a, nil, Forty)
	Words(a, Wide, Y, nil, Tall)
end)
In("limitBase", function(room)
	local a = Rise(room, UDim2.new(1, 0, 0, 60))
	Limit(a, nil, Forty)
	Words(a, Wide, Y, nil, Tall)
end)
In("limitPadded", function(room)
	local a = Rise(room, Wide)
	Limit(a, nil, Vector2.new(1000, 60))
	Pads(a, 0, 0, 8, 12)
	Words(a, Wide, Y, nil, Tall)
end)
In("limitWide", function(room)
	local a = Auto(room, "A")
	Limit(a, nil, Vector2.new(70, 1000))
	Words(a)
end)
In("limitWideDeep", function(room)
	local a = Auto(room, "A")
	Limit(a, nil, Vector2.new(70, 1000))
	Words(Auto(a, "B"))
end)
In("limitWideTall", function(room)
	local a = Auto(room, "A")
	Limit(a, nil, Vector2.new(70, 1000))
	Words(a, Wide, Y)
end)
In("limitWideBox", function(room)
	local a = Auto(room, "A")
	Limit(a, nil, Vector2.new(70, 1000))
	Words(Two(a), Wide, Y)
end)
In("limitGap", function(room)
	local a = Rise(room, Whole)
	Limit(a, nil, Vector2.new(1000, 100))
	GapList(a, 0.1)
	Rows(a, 3, 10)
end)
In("limitGapDeep", function(room)
	local a = Rise(room, Wide)
	Limit(a, nil, Vector2.new(1000, 100))
	local b = Rise(a, Whole)
	GapList(b, 0.1)
	Rows(b, 3, 10)
end)
local function Rising(room, size, props)
	local all = { AutomaticSize = Y, AutomaticCanvasSize = Y }
	for key, value in props or {} do all[key] = value end
	return Canvas(room, size or UDim2.fromOffset(150, 0), nil, all)
end
In("limitCanvasFixed", function(room)
	local canvas = Rising(room, nil, { AutomaticCanvasSize = None })
	Limit(canvas, nil, Forty)
	Words(canvas, Wide, Y, nil, Tall)
end)
In("limitCanvasListed", function(room)
	local canvas = Rising(room)
	Limit(canvas, nil, Vector2.new(1000, 60))
	List(canvas, false)
	Words(canvas, Wide, Y, nil, Tall)
	Item(canvas, UDim2.fromOffset(50, 30), nil, 2)
end)
In("limitCanvasRows", function(room)
	local canvas = Rising(room)
	Limit(canvas, nil, Vector2.new(1000, 60))
	List(canvas, false)
	Rows(canvas, 4, 40)
end)
In("freeCanvas", function(room) Words(Rising(room), Wide, Y, nil, Tall) end)
In("freeCanvasLow", function(room) Words(Rising(room, nil, { Position = UDim2.fromOffset(0, 220) }), Wide, Y, nil, Tall) end)
In("freeCanvasGap", function(room)
	local f = Rise(Rising(room), Whole)
	GapList(f, 0.1)
	Rows(f, 3, 10)
end)
In("freeCanvasPadded", function(room)
	local canvas = Rising(room, nil, { Position = UDim2.fromOffset(0, 220) })
	Pads(canvas, 0, 0, 8, 12)
	Words(canvas, Wide, Y, nil, Tall)
end)
-- automatic frames in one another, sized by a part
local Tenth = UDim2.fromOffset(20, 10)
local function Chain(name, sizes, last, listed)
	In(name, function(room)
		local parent = room
		for index, size in sizes do
			parent = Rise(parent, size)
			if listed then List(parent, false) end
		end
		Item(parent, last or Tenth, "P")
	end)
end
local High = UDim2.new(1, 0, 0, 100)
local function Of(part, plus) return UDim2.new(1, 0, part, plus or 0) end
Chain("chainPart", { High, Of(0.7) }, Of(0.5))
Chain("chainAuto", { High, Of(0.7), Of(0.9) })
Chain("chainMore", { High, Of(1.5) })
Chain("chainPlus", { High, Of(1, 20) })
Chain("chainPlusTwice", { High, Of(1, 20), Of(1, 20) })
Chain("partMore", { Of(0.5), Of(1.5) })
Chain("partPlus", { Of(0.5), Of(1, 20) })
Chain("partPart", { Of(0.5), Of(0.7), Of(0.9) })
Chain("partLast", { Of(0.5), Of(0.7) }, Of(0.9))
Chain("noneAuto", { Wide, Of(0.5), Whole })
Chain("nonePart", { Wide, Of(0.5) }, Of(0.5))
Chain("nonePlus", { Wide, Of(0.5, 20), Of(1, 20) })
Chain("listAuto", { High, Of(0.7), Of(0.9) }, nil, true)
Chain("listMore", { High, Of(1.5) }, nil, true)
Chain("listPlus", { High, Of(1, 20) }, nil, true)
Chain("listNone", { Wide, Of(0.5) }, nil, true)
Chain("listPart", { Of(0.5), Of(0.7) }, nil, true)
-- labels with a UIScale of their own
for name, value in { More = 1.5, Half = 0.5 } do
	In("labelScaledDirect" .. name, function(room) Scale(Words(Auto(room, "A"), Wide, Y), value) end)
	In("labelScaledFixed" .. name, function(room) Scale(Words(Auto(room, "A"), UDim2.new(1, 0, 0, 60), None), value) end)
	In("labelScaledLoose" .. name, function(room) Scale(Words(Auto(room, "A"), UDim2.new(0.5, 0, 0, 20), None, nil, nil, true), value) end)
	In("labelScaledListed" .. name, function(room)
		local a = Auto(room, "A")
		List(a, false)
		Scale(Words(a, Wide, Y), value)
	end)
	In("labelScaledFree" .. name, function(room) Scale(Words(Auto(room, "A")), value) end)
	In("labelScaledRoom" .. name, function(room) Scale(Words(room, Wide, Y, nil, Tall), value) end)
end
Say()
