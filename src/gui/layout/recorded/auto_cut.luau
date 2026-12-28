local All = {}
local function Put(class, props, parent)
	local made = Instance.new(class)
	for key, value in props do made[key] = value end
	made.Parent = parent
	return made
end
local function Box(parent, name, size, props, class)
	local box = Put(class or "Frame", { Name = name, Size = size }, nil)
	for key, value in props or {} do box[key] = value end
	box.Parent = parent
	return box
end
local Fill, Auto = Enum.FillDirection, Enum.AutomaticSize
local H, V = Enum.HorizontalAlignment, Enum.VerticalAlignment
local Off, Of = UDim2.fromOffset, UDim2.fromScale
local Face = Font.new("rbxasset://fonts/families/SourceSansPro.json")
local function Pad(h, l, r, t, b) Put("UIPadding", { PaddingLeft = UDim.new(0, l), PaddingRight = UDim.new(0, r), PaddingTop = UDim.new(0, t), PaddingBottom = UDim.new(0, b) }, h) end
local function Case(name, make)
	local root = Box(Gui, name, Off(400, 300))
	make(root)
	table.insert(All, root)
end
local Text1, Text2 = "Secret", "Some words that go on for more than one line of a box as wide as this one"
local function Label(h, name, size, text, props)
	local label = Box(h, name, size, { TextSize = 14, FontFace = Face, Text = text }, "TextLabel")
	for key, value in props or {} do label[key] = value end
	return label
end

local function List(h, across, align, gap)
	Put("UIListLayout", { FillDirection = if across then Fill.Horizontal else Fill.Vertical, Padding = UDim.new(0, gap or 0), SortOrder = Enum.SortOrder.LayoutOrder,
		HorizontalAlignment = H[({ Start = "Left", Center = "Center", End = "Right" })[align or "Start"]],
		VerticalAlignment = V[({ Start = "Top", Center = "Center", End = "Bottom" })[align or "Start"]] }, h)
end
local function Limit(h, least, most) Put("UISizeConstraint", { MinSize = least or Vector2.zero, MaxSize = most or Vector2.new(math.huge, math.huge) }, h) end
local function Ratio(h, ratio) Put("UIAspectRatioConstraint", { AspectRatio = ratio }, h) end
-- items of a list that a limit cuts inside their padding
for _, across in { true, false } do
	for _, holder in { "Auto", "Held", "Middle" } do
		for name, make in {
			cap = function(e) Limit(e, nil, Vector2.new(30, 30)) Box(e, "C", Off(40, 40)) end,
			capPad = function(e) Limit(e, nil, Vector2.new(30, 30)) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(40, 40)) end,
			capPadSmall = function(e) Limit(e, nil, Vector2.new(30, 30)) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(24, 24)) end,
			capPadBig = function(e) Limit(e, nil, Vector2.new(30, 30)) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(90, 90)) end,
			capPadSized = function(e) e.Size = Off(50, 50) Limit(e, nil, Vector2.new(30, 30)) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(10, 10)) end,
			minPad = function(e) Limit(e, Vector2.new(22, 22)) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(4, 4)) end,
			ratioPad = function(e) Ratio(e, 2) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(40, 40)) end,
			ratio = function(e) Ratio(e, 2) Box(e, "C", Off(40, 40)) end,
			ratioCap = function(e) Ratio(e, 2) Limit(e, nil, Vector2.new(30, 30)) Pad(e, 6, 6, 5, 4) Box(e, "C", Off(40, 40)) end,
		} do
			for _, axes in { "X", "XY" } do
				Case(`Cut {if across then "row" else "column"}{holder} {name}{axes}`, function(root)
					local h = Box(root, "H", if holder == "Auto" then Off(0, 0) else Off(200, 120), { AutomaticSize = if holder == "Auto" then Auto.XY else Auto.None })
					List(h, across, if holder == "Middle" then "Center" else "Start", 3)
					Box(h, "F", Off(10, 10), { LayoutOrder = 1 })
					make(Box(h, "E", Off(0, 0), { AutomaticSize = Auto[axes], LayoutOrder = 2 }))
					Box(h, "N", Off(10, 10), { LayoutOrder = 3 })
				end)
			end
		end
	end
end
-- items that hold something larger, in lists and grids below an automatic box
for _, holder in { "XY", "X", "Y", "Row", "Column" } do
	for _, size in { "box", "share" } do
		for name, make in {
			rowLast = function(a, C) List(a, true, "Start", 5) Box(a, "B", Off(45, 10), { LayoutOrder = 1 }) C(2) end,
			rowFirst = function(a, C) List(a, true, "Start", 5) C(1) Box(a, "B", Off(45, 10), { LayoutOrder = 2 }) end,
			rowMid = function(a, C) List(a, true, "Center", 5) Box(a, "B", Off(45, 10), { LayoutOrder = 1 }) C(2) end,
			columnLast = function(a, C) List(a, false, "Start", 5) Box(a, "B", Off(45, 10), { LayoutOrder = 1 }) C(2) end,
			columnFirst = function(a, C) List(a, false, "Start", 5) C(1) Box(a, "B", Off(45, 10), { LayoutOrder = 2 }) end,
			columnMid = function(a, C) List(a, false, "Center", 5) Box(a, "B", Off(45, 10), { LayoutOrder = 1 }) C(2) end,
			grid = function(a, C)
				Put("UIGridLayout", { CellSize = Off(20, 12), CellPadding = Off(5, 5), SortOrder = Enum.SortOrder.LayoutOrder }, a)
				Box(a, "B", Off(0, 0), { LayoutOrder = 1 }) C(2) Box(a, "F", Off(0, 0), { LayoutOrder = 3 })
			end,
			gridMid = function(a, C)
				Put("UIGridLayout", { CellSize = Off(20, 12), CellPadding = Off(5, 5), HorizontalAlignment = H.Center, VerticalAlignment = V.Center, SortOrder = Enum.SortOrder.LayoutOrder }, a)
				Box(a, "B", Off(0, 0), { LayoutOrder = 1 }) C(2) Box(a, "F", Off(0, 0), { LayoutOrder = 3 })
			end,
			free = function(a, C) C(1).Position = Off(7, 5) end,
			freeEnd = function(a, C) local c = C(1) c.AnchorPoint = Vector2.new(1, 1) c.Position = UDim2.new(0.5, 60, 0.5, 50) end,
			freeSpun = function(a, C) C(1).Rotation = 30 end,
			freeScaled = function(a, C) local c = C(1) Put("UIScale", { Scale = 1.5 }, c) c.AnchorPoint = Vector2.new(0.5, 0.5) c.Position = Off(20, 10) end,
		} do
			for _, item in { "box", "share", "deep" } do
				Case(`Held {holder}{size} {name} {item}`, function(root)
					local listed = holder == "Row" or holder == "Column"
					local h = Box(root, "H", Off(0, 0), { AutomaticSize = if listed then Auto.XY else Auto[holder] })
					if listed then List(h, holder == "Row") end
					local a = Box(h, "A", if size == "box" then Off(60, 40) else Of(0.25, 0.25))
					make(a, function(order)
						local c = Box(a, "C", if item == "share" then UDim2.new(0.25, 0, 0.25, 0) else Off(30, 10), { LayoutOrder = order })
						if item == "deep" then c = Box(c, "G", Off(20, 10), { AnchorPoint = Vector2.new(0.5, 0.5), Position = Off(10, 10) }) end
						Box(c, "D", Off(90, 70))
						return a.C
					end)
				end)
			end
		end
	end
end
-- the room of a box with a ratio that is automatic on both axes
for _, ratio in { 0.5, 1, 2.87 } do
	for size, s in { none = Off(0, 0), box = Off(100, 60) } do
		for extra, more in {
			plain = function(h) end,
			pads = function(h) Pad(h, 10, 6, 8, 4) end,
			limit = function(h) Limit(h, nil, Vector2.new(150, 120)) end,
			placed = function(h) h.Position = Off(50, 40) end,
			middle = function(h) h.Position, h.AnchorPoint = Of(0.5, 0.5), Vector2.new(0.5, 0.5) end,
			parent = function(h) Pad(h.Parent, 20, 20, 10, 10) end,
		} do
			for name, make in {
				wide = function(h) Box(Box(h, "A", UDim2.new(0.5, 0, 0, 20)), "B", UDim2.new(1.6, 0, 0, 10)) end,
				high = function(h) Box(Box(h, "A", UDim2.new(0, 20, 0.5, 0)), "B", UDim2.new(0, 10, 1.6, 0)) end,
				both = function(h) Box(Box(h, "A", Of(0.5, 0.5)), "B", Of(1.5, 1.5)) end,
				words = function(h) Label(h, "A", UDim2.new(0.5, 0, 0, 20), Text2, { TextWrapped = true, AutomaticSize = Auto.Y }) end,
				gap = function(h)
					local a = Box(h, "A", UDim2.new(1, 0, 0, 0), { AutomaticSize = Auto.Y })
					Put("UIListLayout", { Padding = UDim.new(0.1, 0) }, a)
					Box(a, "B", Off(20, 10)) Box(a, "C", Off(20, 10))
				end,
				auto = function(h) Box(Box(h, "A", Of(0.5, 0), { AutomaticSize = Auto.XY }), "B", Off(70, 50)) end,
			} do
				Case(`Room {ratio}{size}{extra} {name}`, function(root)
					local h = Box(root, "H", s, { AutomaticSize = Auto.XY })
					Ratio(h, ratio)
					more(h)
					make(h)
				end)
			end
		end
	end
end

for _, root in All do
	local at = root.AbsolutePosition
	local out = {}
	for _, child in root:GetDescendants() do
		if child:IsA("GuiObject") then
			local p, s = child.AbsolutePosition - at, child.AbsoluteSize
			table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, p.X, p.Y, s.X, s.Y))
		end
	end
	print(root.Name .. ": " .. table.concat(out, " | "))
end
