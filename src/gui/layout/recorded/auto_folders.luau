-- Lists in Folders, lists with less room than their padding, scaled padding, labels with a UIScale of their own, full-width automatic rows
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
local Center, Right, Bottom, Middle = Enum.HorizontalAlignment.Center, Enum.HorizontalAlignment.Right, Enum.VerticalAlignment.Bottom, Enum.VerticalAlignment.Center
local function Shape(parent, ratio)
	local shape = Instance.new("UIAspectRatioConstraint")
	shape.AspectRatio = ratio or 1
	shape.Parent = parent
end
local function PadAll(parent, left, right, top, bottom)
	local pad = Instance.new("UIPadding")
	pad.PaddingLeft, pad.PaddingRight, pad.PaddingTop, pad.PaddingBottom = left, right, top, bottom
	pad.Parent = parent
end
-- layouts in a Folder
local function Kept(parent, props, sizes)
	local folder = Instance.new("Folder")
	folder.Parent = parent
	List(folder, true, props)
	Item(folder, sizes and sizes[1] or UDim2.fromOffset(40, 10), "K", 1)
	Item(folder, sizes and sizes[2] or UDim2.fromOffset(30, 20), "L", 2)
	return folder
end
In("folderList", function(room) Kept(room, {}) end)
In("folderListMiddle", function(room) Kept(room, { HorizontalAlignment = Center, VerticalAlignment = Middle }) end)
In("folderPadded", function(room)
	Pads(room, 10, 20, 5, 15)
	Kept(room, { HorizontalAlignment = Right })
end)
In("folderBeside", function(room)
	Item(room, UDim2.fromOffset(50, 10), "Own")
	Kept(room, {})
end)
In("folderInList", function(room)
	List(room, false, { Padding = UDim.new(0, 4) })
	Item(room, UDim2.fromOffset(50, 10), "Own", 1)
	Kept(room, { HorizontalAlignment = Center })
	Item(room, UDim2.fromOffset(50, 10), "Two", 2)
end)
In("folderInAuto", function(room) Kept(Auto(room, "A"), {}) end)
In("folderInAutoX", function(room) Kept(Auto(room, "A", UDim2.fromOffset(0, 50), nil, X), {}) end)
In("folderInAutoMiddle", function(room)
	local a = Auto(room, "A")
	Item(a, UDim2.fromOffset(120, 40), "Own")
	Kept(a, { HorizontalAlignment = Center, VerticalAlignment = Middle })
end)
In("folderInAutoPads", function(room)
	local a = Auto(room, "A")
	Pads(a, 10, 20, 5, 15)
	Kept(a, {})
end)
In("folderInAutoList", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Item(a, UDim2.fromOffset(20, 10), "Own", 1)
	Kept(a, {})
end)
In("folderInAutoWide", function(room) Kept(Auto(room, "A"), {}, { UDim2.new(0.5, 0, 0, 10), UDim2.fromOffset(30, 20) }) end)
In("folderInAutoDeep", function(room) Kept(Box(Auto(room, "A"), UDim2.fromScale(0.5, 0.5)), {}) end)
In("folderInAutoDeepList", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Kept(Box(a, UDim2.fromScale(0.5, 0.5)), {})
end)
In("folderInCanvas", function(room)
	Kept(Canvas(room, UDim2.fromOffset(60, 15), nil, { AutomaticCanvasSize = XY }), {})
end)
In("folderPads", function(room) Pads(Kept(room, {}), 10, 20, 5, 15) end)
In("folderScale", function(room) Scale(Kept(room, {}), 2) end)
In("folderGrid", function(room)
	local folder = Instance.new("Folder")
	folder.Parent = room
	Cells(folder, 4)
end)
In("folderGridInAuto", function(room)
	local folder = Instance.new("Folder")
	folder.Parent = Auto(room, "A")
	Cells(folder, 4)
end)
In("folderTwice", function(room) Kept(Kept(room, {}), {}) end)
In("folderTwo", function(room)
	Kept(room, { HorizontalAlignment = Center })
	Kept(room, { HorizontalAlignment = Right, VerticalAlignment = Bottom })
end)
In("folderInFolder", function(room)
	local folder = Instance.new("Folder")
	folder.Parent = room
	Kept(folder, { HorizontalAlignment = Right })
end)
In("folderScaled", function(room)
	local folder = Kept(room, { Padding = UDim.new(0.1, 0) })
	Item(folder, UDim2.fromScale(0.25, 0.1), "M", 3)
end)
In("folderFlex", function(room) Kept(room, { HorizontalFlex = Enum.UIFlexAlignment.Fill }) end)
In("folderAutoItem", function(room)
	local folder = Kept(room, {})
	Item(Frame(folder, "N", UDim2.new(), XY, { LayoutOrder = 3 }), UDim2.fromOffset(25, 35))
end)
-- a list with less room than its padding
for _, height in { 0, 30, 60, 100 } do
	local function Holder(room) return Box(room, UDim2.fromOffset(150, height)) end
	In("tradeGap" .. height, function(room)
		local m = Rise(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 25, 25)
		GapList(m, 0.1) Rows(m, 3, 25)
	end)
	In("tradeNoPads" .. height, function(room)
		local m = Rise(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 0.9))
		GapList(m, 0.1) Rows(m, 3, 40)
	end)
	In("tradeOffset" .. height, function(room)
		local m = Rise(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.new(1, 0, 0.5, 10))
		Pads(m, 0, 0, 25, 25)
		GapList(m, 0.1) Rows(m, 3, 25)
	end)
	In("tradeAlone" .. height, function(room)
		local m = Rise(Holder(room), UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 25, 25)
		GapList(m, 0.1) Rows(m, 3, 25)
	end)
	In("tradeOuterPads" .. height, function(room)
		local f = Rise(Holder(room), UDim2.fromOffset(100, 80))
		Pads(f, 0, 0, 20, 20)
		local m = Rise(f, UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 25, 25)
		GapList(m, 0.1) Rows(m, 3, 25)
	end)
	In("tradePart" .. height, function(room)
		local m = Rise(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 0.2, 25, 0.2)
		GapList(m, 0.1) Rows(m, 3, 25)
	end)
	In("tradeRow" .. height, function(room)
		local m = Rise(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 25, 25)
		Item(m, UDim2.fromScale(1, 1))
		Item(m, UDim2.fromOffset(10, 60), "J")
	end)
	In("tradeFull" .. height, function(room)
		local m = Rise(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 25, 25)
		List(m, false)
		Item(m, UDim2.fromScale(1, 0.5), nil, 1)
		Item(m, UDim2.fromOffset(10, 60), "J", 2)
	end)
end
-- scaled padding
local function Part(name, inside)
	In(name .. "Left", function(room)
		local holder = inside(room, Y, UDim2.fromOffset(100, 0))
		PadAll(holder, UDim.new(0.2, 0), UDim.new(), UDim.new(), UDim.new())
	end)
	In(name .. "Right", function(room)
		local holder = inside(room, Y, UDim2.fromOffset(100, 0))
		PadAll(holder, UDim.new(), UDim.new(0.2, 3), UDim.new(), UDim.new())
	end)
	In(name .. "LeftTop", function(room)
		local holder = inside(room, Y, UDim2.fromOffset(100, 0))
		PadAll(holder, UDim.new(0.2, 0), UDim.new(), UDim.new(0.2, 4), UDim.new())
	end)
	In(name .. "Top", function(room)
		local holder = inside(room, X, UDim2.fromOffset(0, 100))
		PadAll(holder, UDim.new(), UDim.new(), UDim.new(0.2, 0), UDim.new(0, 5))
	end)
	In(name .. "TopLeft", function(room)
		local holder = inside(room, X, UDim2.fromOffset(0, 100))
		PadAll(holder, UDim.new(0.2, 4), UDim.new(), UDim.new(0.2, 0), UDim.new())
	end)
	In(name .. "Both", function(room)
		local holder = inside(room, XY, UDim2.fromOffset(100, 50))
		PadAll(holder, UDim.new(0.2, 0), UDim.new(), UDim.new(0.2, 0), UDim.new())
	end)
	In(name .. "Listed", function(room)
		local a = Auto(room, "A")
		List(a, false)
		PadAll(inside(a, Y, UDim2.fromOffset(100, 0)), UDim.new(0.2, 0), UDim.new(0.1, 0), UDim.new(), UDim.new())
	end)
end
Part("padText", function(room, auto, size) return Words(room, size, auto, nil, Tall) end)
Part("padLoose", function(room, auto, size) return Words(room, size, auto, nil, nil, true) end)
Part("padHeld", function(room, auto, size)
	local a = Auto(room, "F", size, nil, auto)
	Words(a, UDim2.fromScale(1, 0), Y, nil, Tall)
	return a
end)
Part("padHeldAuto", function(room, auto, size)
	local a = Auto(room, "F", size, nil, auto)
	Words(a, nil, XY, nil, Tall)
	return a
end)
Part("padGrid", function(room, auto, size)
	local a = Auto(room, "F", size, nil, auto)
	Cells(a, 4)
	return a
end)
Part("padWraps", function(room, auto, size)
	local a = Auto(room, "F", size, nil, auto)
	Wraps(a, 4)
	return a
end)
Part("padShape", function(room, auto, size)
	local a = Auto(room, "F", size, nil, auto)
	Shape(Item(a, UDim2.fromScale(1, 1)))
	return a
end)
Part("padFull", function(room, auto, size)
	local a = Auto(room, "F", size, nil, auto)
	Item(a, UDim2.fromScale(1, 1))
	Item(a, UDim2.fromOffset(30, 25), "J")
	return a
end)
-- labels of a fixed width with a UIScale of their own
for _, kind in { "Plain", "Down", "Along" } do
	local function Holder(room)
		local a = Auto(room, "A")
		if kind ~= "Plain" then List(a, kind == "Along") end
		return a
	end
	for _, value in { 0.5, 1.5 } do
		local name = kind .. (value == 0.5 and "Half" or "More")
		In("sizedBox" .. name, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 40), None), value) end)
		In("sizedTall" .. name, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 0), Y), value) end)
		In("sizedLoose" .. name, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 0), Y, nil, nil, true), value) end)
		In("sizedShort" .. name, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 0), Y, nil, Short), value) end)
		In("sizedAfter" .. name, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 0), Y, { Position = UDim2.fromOffset(20, 0) }), value) end)
		In("sizedAnchored" .. name, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 0), Y, { Position = UDim2.fromOffset(60, 0), AnchorPoint = Vector2.new(0.5, 0) }), value) end)
		In("sizedFrame" .. name, function(room)
			local a = Holder(room)
			Scale(a, value)
			Words(a, UDim2.fromOffset(80, 0), Y)
		end)
		In("sizedDeep" .. name, function(room) Scale(Words(Box(Holder(room), UDim2.fromOffset(20, 20)), UDim2.fromOffset(80, 0), Y), value) end)
	end
end
-- full-width automatic rows in automatic lists
local function Three(parent)
	List(parent, true, { Padding = UDim.new(0, 12) })
	for index = 1, 3 do Item(parent, UDim2.fromOffset(30, 10), nil, index) end
end
for _, along in { false, true } do
	local name = along and "Along" or "Down"
	local function Listed(room, props)
		local a = Auto(room, "B", nil, props)
		List(a, along)
		return a
	end
	In("fullBeside" .. name, function(room)
		local b = Listed(room)
		Three(Auto(b, "Top", Wide))
		Item(b, UDim2.fromOffset(150, 10), "Side", 2)
	end)
	In("fullHalf" .. name, function(room) Three(Auto(Listed(room), "Top", Half)) end)
	In("fullHalfBeside" .. name, function(room)
		local b = Listed(room)
		Three(Auto(b, "Top", Half))
		Item(b, UDim2.fromOffset(150, 10), "Side", 2)
	end)
	In("fullOffset" .. name, function(room) Three(Auto(Listed(room), "Top", UDim2.new(1, 20, 0, 0))) end)
	In("fullPads" .. name, function(room)
		local b = Listed(room)
		Pads(b, 10, 20, 5, 15)
		Three(Auto(b, "Top", Wide))
	end)
	In("fullX" .. name, function(room) Three(Auto(Listed(room), "Top", UDim2.new(1, 0, 0, 30), nil, X)) end)
	In("fullTall" .. name, function(room) Three(Auto(Listed(room), "Top", UDim2.fromScale(0, 1))) end)
	In("fullLimit" .. name, function(room)
		local top = Auto(Listed(room), "Top", Wide)
		Three(top)
		Limit(top, Vector2.new(130, 0))
	end)
	In("fullCap" .. name, function(room)
		local top = Auto(Listed(room), "Top", Wide)
		Three(top)
		Limit(top, nil, Vector2.new(90, 90))
	end)
	In("fullTwice" .. name, function(room)
		local b = Listed(room)
		for index = 1, 2 do
			local top = Auto(b, "Top", Wide, { LayoutOrder = index })
			if index == 1 then Three(top) else Item(top, UDim2.fromOffset(60, 10)) end
		end
	end)
	In("fullText" .. name, function(room) Words(Listed(room), Wide, XY) end)
	In("fullCanvas" .. name, function(room)
		local canvas = Canvas(room, UDim2.fromOffset(150, 60), nil, { AutomaticCanvasSize = X })
		List(canvas, along)
		Three(Auto(canvas, "Top", Wide))
	end)
end
for _ = 1, 10 do task.wait() end
for _, case in Cases do
	local root, out = case[1], {}
	local function Add(f)
		for _, child in f:GetChildren() do
			if child:IsA("GuiObject") then
				local at, size = child.AbsolutePosition - root.AbsolutePosition, child.AbsoluteSize
				table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, at.X, at.Y, size.X, size.Y))
			elseif child:IsA("UIListLayout") and child.Parent:IsA("Folder") then
				table.insert(out, string.format("Laid %.2f %.2f", child.AbsoluteContentSize.X, child.AbsoluteContentSize.Y))
			end
			if child:IsA("GuiObject") or child:IsA("Folder") then Add(child) end
		end
	end
	Add(root)
	print(root.Name .. ": " .. table.concat(out, " | "))
end
