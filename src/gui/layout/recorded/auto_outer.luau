-- What an outer frame counts and the room it gives, once more: holders with no height, lists past their box, labels of a fixed width, lists in Folders, scaled text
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
-- labels with a width of their own in a frame automatic on X
local Kinds = { Plain = false, Down = false, Along = true }
for _, kind in { "Plain", "Down", "Along" } do
	local function Holder(room, auto, props)
		local a = Auto(room, "A", nil, props, auto)
		if kind ~= "Plain" then List(a, Kinds[kind]) end
		return a
	end
	In("fixedTall" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(80, 0), Y) end)
	In("fixedTallX" .. kind, function(room) Words(Holder(room, X, { Size = UDim2.fromOffset(0, 50) }), UDim2.fromOffset(80, 0), Y) end)
	In("fixedBox" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(80, 40), None) end)
	In("fixedLoose" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(80, 0), Y, nil, nil, true) end)
	In("fixedRich" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(80, 0), Y, { RichText = true }) end)
	In("fixedMore" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(80, 0), Y, nil, Tall) end)
	In("fixedPart" .. kind, function(room) Words(Holder(room), UDim2.new(0.25, 30, 0, 0), Y) end)
	In("fixedAfter" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(80, 0), Y, { Position = UDim2.fromOffset(60, 0) }) end)
	In("fixedWide" .. kind, function(room) Words(Holder(room), UDim2.fromOffset(250, 0), Y, nil, Tall) end)
	In("fixedDeep" .. kind, function(room)
		local a = Holder(room)
		Words(Box(a, UDim2.fromOffset(100, 20)), UDim2.fromOffset(80, 0), Y)
	end)
	In("fixedScaled" .. kind, function(room) Scale(Words(Holder(room), UDim2.fromOffset(80, 0), Y), 1.5) end)
	In("fixedFrame" .. kind, function(room) Words(Box(Holder(room), UDim2.fromOffset(80, 0), Y), Wide, Y) end)
end
-- automatic frames in a holder with less height than their own Size
for _, height in { 0, 30, 100 } do
	local function Holder(room) return Box(room, UDim2.fromOffset(150, height)) end
	In("lowGap" .. height, function(room)
		local f = Rise(Holder(room), UDim2.fromOffset(100, 80))
		local m = Rise(f, UDim2.fromScale(1, 0.5))
		GapList(m, 0.1) Rows(m, 3)
	end)
	In("lowGapPads" .. height, function(room)
		local f = Rise(Holder(room), UDim2.fromOffset(100, 80))
		local m = Rise(f, UDim2.fromScale(1, 0.9))
		Pads(m, 0, 0, 10, 15)
		GapList(m, 0.1) Rows(m, 3)
	end)
	In("lowGapOuterPads" .. height, function(room)
		local f = Rise(Holder(room), UDim2.fromOffset(100, 80))
		Pads(f, 0, 0, 10, 15)
		local m = Rise(f, UDim2.fromScale(1, 0.9))
		GapList(m, 0.1) Rows(m, 3)
	end)
	In("lowGapOwn" .. height, function(room)
		local f = Rise(Holder(room), UDim2.new(0, 100, 0.5, 80))
		GapList(f, 0.1) Rows(f, 3)
	end)
	In("lowGapListed" .. height, function(room)
		local h = Holder(room)
		List(h, false)
		local f = Rise(h, UDim2.fromOffset(100, 80))
		local m = Rise(f, UDim2.fromScale(1, 0.5))
		GapList(m, 0.1) Rows(m, 3)
	end)
	In("lowWords" .. height, function(room) Words(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 0), Y, nil, Tall) end)
	In("lowScaled" .. height, function(room) Item(Rise(Holder(room), UDim2.fromOffset(100, 80)), UDim2.fromScale(1, 1.2)) end)
end
for _, width in { 0, 30, 60 } do
	local function Holder(room) return Box(room, UDim2.fromOffset(width, 100)) end
	In("thinWords" .. width, function(room) Words(Auto(Holder(room), "F", UDim2.fromOffset(80, 0), nil, XY)) end)
	In("thinWordsDeep" .. width, function(room) Words(Auto(Auto(Holder(room), "F", UDim2.fromOffset(80, 0), nil, XY), "G", UDim2.fromScale(0.5, 0))) end)
	In("thinOwn" .. width, function(room) Words(Holder(room), UDim2.fromOffset(80, 0), XY) end)
	In("thinScaled" .. width, function(room) Item(Auto(Holder(room), "F", UDim2.fromOffset(80, 0), nil, XY), UDim2.new(1.2, 0, 0, 10)) end)
end
-- lists and grids that reach past their box
local Ways = {
	Start = {},
	Middle = { HorizontalAlignment = Center, VerticalAlignment = Middle },
	End = { HorizontalAlignment = Right, VerticalAlignment = Bottom },
}
for _, name in { "Start", "Middle", "End" } do
	local props = Ways[name]
	for _, size in { "Past", "In" } do
		local item = if size == "Past" then UDim2.fromOffset(260, 90) else UDim2.fromOffset(100, 30)
		In("list" .. size .. name, function(room)
			local box = Box(Auto(room, "A"), UDim2.fromOffset(160, 50))
			List(box, false, props)
			Item(box, item)
		end, 400)
		In("listAlong" .. size .. name, function(room)
			local box = Box(Auto(room, "A"), UDim2.fromOffset(160, 50))
			List(box, true, props)
			Item(box, item, nil, 1) Item(box, UDim2.fromOffset(30, 20), "J", 2)
		end, 400)
		In("listTall" .. size .. name, function(room)
			local box = Box(Auto(room, "A"), UDim2.fromOffset(160, 0), Y)
			List(box, false, props)
			Item(box, item)
		end, 400)
		In("listDeep" .. size .. name, function(room)
			local box = Box(Box(Auto(room, "A"), UDim2.fromOffset(120, 20)), UDim2.fromOffset(160, 50))
			List(box, false, props)
			Item(box, item)
		end, 400)
		In("listListed" .. size .. name, function(room)
			local a = Auto(room, "A")
			List(a, false)
			local box = Box(a, UDim2.fromOffset(160, 50))
			List(box, false, props)
			Item(box, item)
		end, 400)
		In("listScaled" .. size .. name, function(room)
			local a = Auto(room, "A")
			Item(a, UDim2.fromOffset(200, 60), "Side")
			local box = Box(a, UDim2.fromScale(0.5, 0.5))
			List(box, false, props)
			Item(box, item)
		end, 400)
	end
	In("gridPast" .. name, function(room)
		local box = Box(Auto(room, "A"), UDim2.fromOffset(50, 20))
		Cells(box, 3)
		local grid = box:FindFirstChildOfClass("UIGridLayout")
		for key, value in props do grid[key] = value end
	end)
end
In("plainPast", function(room)
	local item = Item(Box(Auto(room, "A"), UDim2.fromOffset(160, 50)), UDim2.fromOffset(260, 90))
	item.AnchorPoint, item.Position = Vector2.new(0.5, 0.5), UDim2.fromScale(0.5, 0.5)
end, 400)
-- a full-width automatic row in automatic frames
local function Three(parent)
	List(parent, true, { Padding = UDim.new(0, 12) })
	for index = 1, 3 do Item(parent, UDim2.fromOffset(30, 10), nil, index) end
end
for _, outer in { "None", "Plain", "List" } do
	for _, inner in { "Plain", "List" } do
		for _, row in { "Row", "Box" } do
			In("whole" .. outer .. inner .. row, function(room)
				local a = room
				if outer ~= "None" then
					a = Auto(a, "A")
					if outer == "List" then List(a, false) end
				end
				a = Auto(a, "B")
				if inner == "List" then List(a, false) end
				local top = Auto(a, "Top", Wide)
				if row == "Row" then Three(top) else Item(top, UDim2.fromOffset(114, 10)) end
			end)
		end
	end
end
-- layouts in a Folder
local function Kept(parent, props)
	local folder = Instance.new("Folder")
	folder.Parent = parent
	List(folder, true, props)
	Item(folder, UDim2.fromOffset(40, 10), "K", 1)
	Item(folder, UDim2.fromOffset(30, 20), "L", 2)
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
In("folderInAutoMiddle", function(room)
	local a = Auto(room, "A")
	Item(a, UDim2.fromOffset(120, 40), "Own")
	Kept(a, { HorizontalAlignment = Center, VerticalAlignment = Middle })
end)
In("folderInAutoList", function(room)
	local a = Auto(room, "A")
	List(a, false)
	Item(a, UDim2.fromOffset(20, 10), "Own", 1)
	Kept(a, {})
end)
In("folderPads", function(room) Pads(Kept(room, {}), 10, 20, 5, 15) end)
In("folderGrid", function(room)
	local folder = Instance.new("Folder")
	folder.Parent = room
	Cells(folder, 4)
end)
In("folderTwice", function(room) Kept(Kept(room, {}), {}) end)
In("folderScaled", function(room)
	local folder = Kept(room, { Padding = UDim.new(0.1, 0) })
	Item(folder, UDim2.fromScale(0.25, 0.1), "M", 3)
end)
-- scaled text in a label automatic on X
for _, height in { 14, 15.04, 20, 40 } do
	for _, name in { "Free", "Limited" } do
		local function Fitted(parent, size, props)
			local label = Words(parent, size, X, props, "Permanent")
			label.TextScaled, label.TextSize = true, 20
			if name == "Limited" then
				local limit = Instance.new("UITextSizeConstraint")
				limit.MinTextSize, limit.MaxTextSize = 14, 20
				limit.Parent = label
			end
			return label
		end
		local label = name .. (height == 15.04 and "15" or height)
		In("scaledText" .. label, function(room) Fitted(room, UDim2.fromOffset(0, height)) end)
		In("scaledTextPart" .. label, function(room) Fitted(Auto(room, "A", UDim2.fromOffset(0, height), nil, X), UDim2.fromScale(0, 1)) end)
		In("scaledTextListed" .. label, function(room)
			local a = Auto(room, "A", UDim2.fromOffset(0, height), nil, X)
			List(a, true)
			Pads(Fitted(a, UDim2.fromScale(0, 1)), 0, 0, 0, 1)
		end)
		In("scaledTextScreen" .. label, function(room)
			local a = Auto(room, "A", UDim2.fromScale(0, height / 300), nil, X)
			List(a, true)
			local text = Fitted(a, UDim2.fromScale(0, 1))
			local pad = Instance.new("UIPadding")
			pad.PaddingBottom = UDim.new(0.0667, 0)
			pad.Parent = text
		end)
	end
end
Say()
