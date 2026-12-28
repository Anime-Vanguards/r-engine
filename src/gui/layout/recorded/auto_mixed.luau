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
local function Pad(h, by) Put("UIPadding", { PaddingLeft = UDim.new(0, by), PaddingRight = UDim.new(0, by), PaddingTop = UDim.new(0, by), PaddingBottom = UDim.new(0, by) }, h) end
local function Case(name, size, make)
	local root = Box(Gui, name, size or Off(400, 300))
	make(root)
	table.insert(All, root)
end
local function Label(h, name, size, text, props)
	local label = Box(h, name, size, { TextSize = 14, FontFace = Face, Text = text }, "TextLabel")
	for key, value in props or {} do label[key] = value end
	return label
end

-- a layout with nothing to lay out
for _, axes in { "XY", "X", "Y" } do
	for name, make in {
		gridLess = function(h) Put("UIGridLayout", { CellSize = Off(46, 40), CellPadding = Off(-6, -9) }, h) end,
		gridMore = function(h) Put("UIGridLayout", { CellSize = Off(46, 40), CellPadding = Off(6, 9) }, h) end,
		gridScale = function(h) Put("UIGridLayout", { CellSize = Off(46, 40), CellPadding = Of(-0.1, -0.05) }, h) end,
		gridHidden = function(h) Put("UIGridLayout", { CellSize = Off(46, 40), CellPadding = Off(-6, -9) }, h) Box(h, "A", Off(10, 10), { Visible = false }) end,
		gridDown = function(h) Put("UIGridLayout", { CellSize = Off(46, 40), CellPadding = Off(-6, -9), FillDirection = Fill.Vertical }, h) end,
		listLess = function(h) Put("UIListLayout", { Padding = UDim.new(0, -6) }, h) end,
		listMore = function(h) Put("UIListLayout", { Padding = UDim.new(0, 6), FillDirection = Fill.Horizontal }, h) end,
		listHidden = function(h) Put("UIListLayout", { Padding = UDim.new(0, -6), FillDirection = Fill.Horizontal }, h) Box(h, "A", Off(10, 10), { Visible = false }) end,
	} do
		for _, by in { 0, 5 } do
			Case("Empty " .. name .. axes .. by, nil, function(root)
				local h = Box(root, "H", Off(if axes == "Y" then 90 else 0, if axes == "X" then 90 else 0), { AutomaticSize = Auto[axes] })
				if by > 0 then Pad(h, by) end
				make(h)
			end)
		end
	end
end

-- a hidden automatic object that holds a list, and its room for what it holds
local Rooms = {
	plain = function() end,
	list = function(h) Put("UIListLayout", { Padding = UDim.new(0, 8) }, h) Box(h, "Z", Off(30, 20)) end,
	wrap = function(h) Put("UIListLayout", { FillDirection = Fill.Horizontal, Padding = UDim.new(0, 6), Wraps = true }, h) Box(h, "Z", Off(30, 20)) end,
}
for room, layout in Rooms do
	for _, axes in { "XY", "X", "Y", "None" } do
		for _, fill in { "Horizontal", "Vertical" } do
			for _, at in { "Near", "Center", "Far" } do
				for _, shown in { false, true } do
					if shown and (at ~= "Center" or room == "list") then continue end
					Case(`Hidden {room}{axes}{fill}{at}{shown}`, nil, function(root)
						layout(root)
						local h = Box(root, "H", Off(0, 0), { AutomaticSize = Auto[axes], Visible = shown })
						Put("UIPadding", { PaddingLeft = UDim.new(0, 8), PaddingRight = UDim.new(0, 9), PaddingTop = UDim.new(0, 5), PaddingBottom = UDim.new(0, 6) }, h)
						Put("UIListLayout", { FillDirection = Fill[fill], Padding = UDim.new(0, 5), HorizontalAlignment = if at == "Near" then H.Left elseif at == "Center" then H.Center else H.Right,
							VerticalAlignment = if at == "Near" then V.Top elseif at == "Center" then V.Center else V.Bottom }, h)
						Box(h, "I", Off(15, 18))
						Box(h, "J", Off(40, 12), { AutomaticSize = Auto.XY })
					end)
				end
			end
		end
	end
end
-- hidden automatic objects of a size, and what counts against them
for _, shown in { false, true } do
	for _, axes in { "XY", "X", "Y" } do
		for name, make in {
			words = function(h) Label(h, "T", UDim2.new(1, -145, 0, 24), "6 mail (2 unread)", { AutomaticSize = Auto[axes], TextSize = 22, AnchorPoint = Vector2.new(1, 0.5), Position = UDim2.new(1, -15, 0.5, 0) }) end,
			short = function(h) Label(h, "T", Of(0.2, 0.2), "6 mail", { AutomaticSize = Auto[axes] }) end,
			long = function(h) Label(h, "T", Of(0.2, 0.2), "6 mail and some more words that go on past the box of it", { AutomaticSize = Auto[axes] }) end,
			wrapped = function(h) Label(h, "T", Of(0.2, 0.2), "6 mail and some more words that go on past the box of it", { AutomaticSize = Auto[axes], TextWrapped = true }) end,
			frame = function(h) Box(h, "A", Of(0.5, 0.5), { AutomaticSize = Auto[axes] }) end,
			holds = function(h) Box(Box(h, "A", Of(0.1, 0.1), { AutomaticSize = Auto[axes] }), "B", Off(100, 40)) end,
		} do
			Case(`Hidden size {name}{axes}{shown}`, nil, function(root) make(Box(root, "H", Off(280, 50), { Visible = shown })) end)
			Case(`Hidden below {name}{axes}{shown}`, nil, function(root) make(Box(Box(root, "H", Off(280, 50), { Visible = shown }), "I", UDim2.new(1, -10, 1, 0))) end)
		end
	end
end

-- a box sized by its holder's other axis, beside one taller than the holder
for _, by in { "RelativeXY", "RelativeYY", "RelativeXX" } do
	for _, axes in { "X", "XY", "Y", "None" } do
		for _, tall in { 10, 30 } do
			for _, given in { "offset", "scale" } do
				for _, fill in { "Horizontal", "Vertical" } do
					Case(`Other {by}{axes}{tall}{given}{fill}`, Off(200, 25), function(root)
						local h = Box(root, "H", if given == "offset" then Off(0, 25) else Of(0, 1), { AutomaticSize = Auto[axes] })
						Put("UIListLayout", { FillDirection = Fill[fill], Padding = UDim.new(0, 10), VerticalAlignment = V.Center }, h)
						Box(h, "A", Off(92, tall))
						Box(h, "B", Of(0.8, 0.8), { SizeConstraint = Enum.SizeConstraint[by] })
					end)
				end
			end
			Case(`Other text {by}{axes}{tall}`, Off(200, 25), function(root)
				local h = Box(root, "H", Of(0, 1), { AutomaticSize = Auto[axes] })
				Put("UIListLayout", { FillDirection = Fill.Horizontal, Padding = UDim.new(0, 10), VerticalAlignment = V.Center }, h)
				Label(h, "A", Off(0, tall), "Guild Activity", { AutomaticSize = Auto.X, TextSize = 20 })
				Box(h, "B", Of(0.8, 0.8), { SizeConstraint = Enum.SizeConstraint[by] })
			end)
		end
	end
end

-- a scaled child that fills its automatic holder
for _, class in { "Frame", "ScrollingFrame", "TextLabel" } do
	for _, axes in { "XY", "X", "Y" } do
		for _, canvas in if class == "ScrollingFrame" then { "None", "X", "Y", "XY" } else { "None" } do
			for _, holds in { "nothing", "box", "list" } do
				for _, scale in { 0.5, 1.2 } do
					Case(`Grown {class}{axes}{canvas}{holds}{scale}`, Off(400, 300), function(root)
						local h = Box(root, "H", UDim2.new(0.45, 0, 0, 100), { AutomaticSize = Auto[axes], AnchorPoint = Vector2.new(1, 0.5), Position = Of(1, 0.5) })
						local s = Box(h, "S", Of(1, 1), { BorderSizePixel = 0 }, class)
						if class == "ScrollingFrame" then s.CanvasSize, s.AutomaticCanvasSize = Off(0, 0), Auto[canvas] end
						if class == "TextLabel" then s.Text = "" end
						Put("UIScale", { Scale = scale }, s)
						if holds ~= "nothing" then Box(s, "A", UDim2.new(0, 70, 0.9, 0)) end
						if holds == "list" then Put("UIListLayout", { FillDirection = Fill.Horizontal, Padding = UDim.new(0, 5), HorizontalAlignment = H.Center, VerticalAlignment = V.Center }, s) end
					end)
				end
			end
		end
	end
end

-- a ratio on an automatic box
for _, axes in { "XY", "X", "Y" } do
	for _, ratio in { 1, 2.87, 5 } do
		for _, holds in { "small", "tall", "wide", "scaled", "list" } do
			for _, kind in { "", "tall", "grow" } do
				Case(`Ratio {axes}{ratio}{holds}{kind}`, Off(400, 300), function(root)
					local h = Box(root, "H", Off(200, 60), { AutomaticSize = Auto[axes] })
					local r = Put("UIAspectRatioConstraint", { AspectRatio = ratio }, h)
					if kind == "tall" then r.DominantAxis = Enum.DominantAxis.Height elseif kind == "grow" then r.AspectType = Enum.AspectType.ScaleWithParentSize end
					if holds == "small" then Box(h, "A", Off(20, 20)) elseif holds == "tall" then Box(h, "A", Off(50, 110)) elseif holds == "wide" then Box(h, "A", Off(290, 20))
					elseif holds == "scaled" then Box(h, "A", UDim2.new(0.5, 0, 0.5, 70)) else
						local m = Box(h, "M", Of(1, 0.88), { AutomaticSize = Auto.Y })
						Put("UIListLayout", { Padding = UDim.new(0, 10) }, m)
						Box(m, "A", UDim2.new(0.95, 0, 0, 40)) Box(m, "B", UDim2.new(0.5, 0, 0, 50))
					end
				end)
			end
		end
	end
end

-- scaled words in a box that grows
for _, outer in { "XY", "X", "Y", "None" } do
	for _, axes in { "X", "Y", "XY" } do
		for _, wraps in { false, true } do
			for _, text in { "Secret", "Two words here" } do
				for _, size in { UDim2.new(0.25, 0, 0.62, 0), UDim2.new(0, 30, 0, 34), UDim2.new(0, 0, 0.62, 0), UDim2.new(0.25, 0, 0, 0) } do
					Case(`Scaled {outer}{axes}{wraps}{#text} {size.X.Scale} {size.X.Offset} {size.Y.Scale} {size.Y.Offset}`, Off(400, 300), function(root)
						local h = Box(root, "H", UDim2.new(1, 0, 0, 55), { AutomaticSize = Auto[outer] })
						Label(h, "T", size, text, { AutomaticSize = Auto[axes], TextScaled = true, TextWrapped = wraps, Position = UDim2.new(0, 8, 0.5, 0), AnchorPoint = Vector2.new(0, 0.5) })
					end)
				end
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
			if child:IsA("ScrollingFrame") then table.insert(out, string.format("canvas %.2f %.2f", child.AbsoluteCanvasSize.X, child.AbsoluteCanvasSize.Y)) end
		elseif child:IsA("UIGridStyleLayout") and string.find(root.Name, "Empty") then
			table.insert(out, string.format("content %.2f %.2f", child.AbsoluteContentSize.X, child.AbsoluteContentSize.Y))
		end
	end
	print(root.Name .. ": " .. table.concat(out, " | "))
end
