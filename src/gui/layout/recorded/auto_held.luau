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

-- what a list counts of an item that holds more than its size
local Items = {
	fixed = function(p) Box(Box(p, "I", Off(60, 20)), "J", Off(90, 90)) end,
	flat = function(p) Box(Box(p, "I", Off(60, 0)), "J", Off(40, 40), { Position = Off(50, 30) }) end,
	thin = function(p) Box(Box(p, "I", Off(0, 20)), "J", Off(40, 40), { Position = Off(50, 30) }) end,
	words = function(p) Label(Box(p, "I", Off(60, 0)), "J", Off(20, 10), "Some more", { AutomaticSize = Auto.XY, Position = Off(50, 30), AnchorPoint = Vector2.new(0.5, 0.5) }) end,
	half = function(p) Box(Box(p, "I", Of(0.5, 0.5)), "J", Off(90, 90)) end,
	hidden = function(p) Box(Box(p, "I", Off(60, 20), { Visible = false }), "J", Off(90, 90)) end,
	listed = function(p) local i = Box(p, "I", Off(60, 20)) Put("UIListLayout", {}, i) Box(i, "J", Off(90, 90)) end,
}
for _, outer in { "XY", "X", "Y" } do
	for list, props in { plain = {}, wraps = { Wraps = true }, between = { HorizontalFlex = Enum.UIFlexAlignment.SpaceBetween }, down = { VerticalFlex = Enum.UIFlexAlignment.SpaceBetween }, item = {} } do
		for _, across in { true, false } do
			for name, make in Items do
				Case(`Past {outer}{list}{across}{name}`, function(root)
					local h = Box(root, "H", Off(100, 40), { AutomaticSize = Auto[outer] })
					local l = Put("UIListLayout", { Padding = UDim.new(0, 5), FillDirection = if across then Fill.Horizontal else Fill.Vertical }, h)
					for key, value in props do l[key] = value end
					local a = Box(h, "A", Off(30, 25))
					if list == "item" then Put("UIFlexItem", {}, a) end
					make(h)
				end)
			end
		end
	end
end

-- a ratio on a box automatic along one axis, by what it holds
for _, axes in { "X", "Y", "XY" } do
	for _, ratio in { 0.5, 1, 2.87 } do
		for size, s in { wide = Off(200, 60), even = Off(60, 60), tall = Off(60, 200) } do
			for name, make in {
				shareTall = function(h) Box(h, "A", UDim2.new(0.5, 0, 0, 100)) end,
				wholeTall = function(h) Box(h, "A", UDim2.new(1, 0, 0, 100)) end,
				boxTall = function(h) Box(h, "A", Off(80, 100)) end,
				partTall = function(h) Box(h, "A", UDim2.new(0, 80, 0.5, 70)) end,
				bothPart = function(h) Box(h, "A", UDim2.new(0.5, 0, 0.5, 70)) end,
				wholeAnd = function(h) Box(h, "A", Of(1, 1)) Box(h, "B", Off(20, 100)) end,
				holding = function(h) Box(Box(h, "A", Of(1, 0.88)), "B", Off(50, 100)) end,
				grown = function(h) Box(Box(h, "A", Of(1, 0.88), { AutomaticSize = Auto.Y }), "B", Off(50, 100)) end,
				grownWide = function(h) Box(Box(h, "A", Of(0.88, 1), { AutomaticSize = Auto.X }), "B", Off(150, 40)) end,
			} do
				Case(`Fit {axes}{ratio}{size}{name}`, function(root)
					local h = Box(root, "H", s, { AutomaticSize = Auto[axes] })
					Put("UIAspectRatioConstraint", { AspectRatio = ratio }, h)
					make(h)
				end)
			end
		end
	end
end

-- automatic words in a grid's cell
for _, axes in { "X", "Y", "XY" } do
	for _, kind in { "plain", "wrap", "scaled" } do
		for index, text in { Text1, Text2 } do
			for _, outer in { "None", "XY" } do
				Case(`Cell {axes}{kind}{index}{outer}`, function(root)
					local h = Box(root, "H", Off(200, 100), { AutomaticSize = Auto[outer] })
					Put("UIGridLayout", { CellSize = Off(60, 22), CellPadding = Off(5, 5) }, h)
					Box(h, "A", Off(10, 10))
					Label(h, "T", Off(0, 0), text, { AutomaticSize = Auto[axes], TextScaled = kind == "scaled", TextWrapped = kind ~= "plain" })
					Box(h, "B", Off(10, 10))
				end)
			end
		end
	end
end

-- a size below nothing, with padding
for _, size in { Off(-30, 40), Off(40, -30), Off(-30, -50), Off(-5, 40) } do
	for _, place in { 0, 1 } do
		Case(`Back {size.X.Offset} {size.Y.Offset} {place}`, function(root)
			local h = Box(root, "H", size, { Position = Off(100, 100), AnchorPoint = Vector2.new(place, place) })
			Pad(h, 4, 6, 3, 5)
			Box(h, "A", Of(0.5, 0.5), { Position = Of(0.5, 0) })
		end)
	end
end

-- automatic words and boxes in a list in a scaled box, and two boxes deep
for _, outer in { "Y", "X", "XY" } do
	for _, axes in { "X", "Y", "XY" } do
		for name, make in {
			plain = function(p, a) Label(p, "T", Of(0.5, 0.6), Text1, a) end,
			wrap = function(p, a) a.TextWrapped = true Label(p, "T", Of(0.5, 0.6), Text2, a) end,
			empty = function(p, a) Box(p, "T", Of(0.5, 0.6), a) end,
			holds = function(p, a) Box(Box(p, "T", Of(0.5, 0.6), a), "U", Off(20, 10)) end,
		} do
			for how, into in {
				down = function(h) local i = Box(h, "I", UDim2.new(1, -10, 0.8, 0), { Position = Off(5, 5) }) Put("UIListLayout", { Padding = UDim.new(0, 5) }, i) Box(i, "B", Off(30, 20)) return i end,
				row = function(h) local i = Box(h, "I", UDim2.new(1, -10, 0.8, 0), { Position = Off(5, 5) }) Put("UIListLayout", { Padding = UDim.new(0, 5), FillDirection = Fill.Horizontal }, i) Box(i, "B", Off(30, 20)) return i end,
				two = function(h) return Box(Box(h, "I", UDim2.new(1, -10, 0.8, 0), { Position = Off(5, 5) }), "J", Of(0.9, 0.9)) end,
				one = function(h) return Box(h, "I", UDim2.new(1, -10, 0.8, 0), { Position = Off(5, 5) }) end,
				padded = function(h) local i = Box(h, "I", UDim2.new(1, -10, 0.8, 0), { Position = Off(5, 5) }) Pad(i, 4, 6, 3, 5) return i end,
			} do
				Case(`Below {outer}{axes}{name}{how}`, function(root)
					make(into(Box(root, "H", Off(120, 40), { AutomaticSize = Auto[outer] })), { AutomaticSize = Auto[axes] })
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
