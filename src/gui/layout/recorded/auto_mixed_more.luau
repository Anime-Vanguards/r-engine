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
local function Label(h, name, size, text, props)
	local label = Box(h, name, size, { TextSize = 14, FontFace = Face, Text = text }, "TextLabel")
	for key, value in props or {} do label[key] = value end
	return label
end

-- a child as large as its automatic holder and more, with and without something in it
local Sizes = { whole = UDim2.new(1, 0, 1, 0), half = UDim2.new(1.5, 0, 1.5, 0), more = UDim2.new(1, 20, 1, 20), part = UDim2.new(0.9, 0, 0.9, 0) }
local Holds = {
	nothing = function() end,
	box = function(s) Box(s, "A", Off(70, 40)) end,
	share = function(s) Box(s, "A", UDim2.new(0.4, 0, 0.4, 0)) end,
	list = function(s) Put("UIListLayout", {}, s) Box(s, "A", Off(70, 40)) end,
	hidden = function(s) Box(s, "A", Off(70, 40), { Visible = false }) end,
	folder = function(s) Box(Put("Folder", {}, s), "A", Off(70, 40)) end,
}
for _, axes in { "XY", "X", "Y" } do
	for size, s in Sizes do
		for holds, fill in Holds do
			for _, how in { "", "scale", "at", "auto" } do
				if how ~= "scale" and size == "part" then continue end
				if how == "auto" and axes == "XY" then continue end
				Case(`Edge {axes}{size}{holds}{how}`, function(root)
					local h = Box(root, "H", Off(180, 100), { AutomaticSize = Auto[axes] })
					local b = Box(h, "S", s)
					if how == "scale" then Put("UIScale", { Scale = 1.2 }, b) end
					if how == "at" then b.Position = Off(20, 10) end
					if how == "auto" then b.AutomaticSize = if axes == "X" then Auto.Y else Auto.X end
					fill(b)
				end)
			end
		end
	end
end

-- words beside an axis their holder grows on
local Words = { "Secret", "Some words that go on for more than one line of a box as wide as this one" }
for _, outer in { "Y", "X" } do
	for index, text in Words do
		for _, axes in { "None", "X", "Y", "XY" } do
			for _, kind in { "plain", "wrap", "scaled", "scaledWrap" } do
				for _, at in { 0, 0.5, 1 } do
					Case(`Words {outer}{index}{axes}{kind}{at}`, function(root)
						local h = Box(root, "H", if outer == "Y" then Off(200, 40) else Off(80, 60), { AutomaticSize = Auto[outer] })
						Label(h, "T", UDim2.new(0.5, 0, 0.6, 0), text, { AutomaticSize = Auto[axes], TextScaled = string.find(kind, "scaled") ~= nil, TextWrapped = string.find(string.lower(kind), "wrap") ~= nil,
							Position = Of(at, at), AnchorPoint = Vector2.new(at, at) })
					end)
				end
			end
		end
	end
end
-- scaled words with padding, a UIScale, in a list, a box deeper
for _, outer in { "Y", "XY", "None" } do
	for _, axes in { "X", "Y", "XY" } do
		for name, make in {
			padded = function(h, l) Pad(l(h), 4, 6, 3, 5) end,
			heldPad = function(h, l) Pad(h, 4, 6, 3, 5) l(h) end,
			scale = function(h, l) Put("UIScale", { Scale = 1.5 }, l(h)) end,
			listed = function(h, l) Put("UIListLayout", { Padding = UDim.new(0, 5) }, h) l(h) Box(h, "B", Off(30, 20)) end,
			row = function(h, l) Put("UIListLayout", { Padding = UDim.new(0, 5), FillDirection = Fill.Horizontal }, h) l(h) Box(h, "B", Off(30, 20)) end,
			deeper = function(h, l) l(Box(h, "I", UDim2.new(1, -10, 0.8, 0), { Position = Off(5, 5) })) end,
			deeperFixed = function(h, l) l(Box(h, "I", UDim2.new(1, -10, 0, 50), { Position = Off(5, 5) })) end,
			least = function(h, l) Put("UISizeConstraint", { MaxSize = Vector2.new(90, 24) }, l(h)) end,
			most = function(h, l) Put("UITextSizeConstraint", { MaxTextSize = 30, MinTextSize = 10 }, l(h)) end,
		} do
			for index, text in { "Secret", "Two words here" } do
				Case(`Size {outer}{axes}{name}{index}`, function(root)
					make(Box(root, "H", Off(200, 40), { AutomaticSize = Auto[outer] }), function(h) return Label(h, "T", Of(0.5, 0.6), text, { AutomaticSize = Auto[axes], TextScaled = true, TextWrapped = true }) end)
				end)
			end
		end
	end
end

-- a negative offset on an automatic axis
for _, outer in { "None", "XY", "listed", "row" } do
	for _, axes in { "X", "Y", "XY" } do
		for _, scale in { 1, 0.5, 0 } do
			for _, off in { -30, -500 } do
				for name, make in {
					nothing = function() end,
					box = function(a) Box(a, "B", Off(70, 40)) end,
					share = function(a) Box(Box(a, "B", Of(0.5, 0.5)), "C", Off(20, 90)) end,
					padded = function(a) Pad(a, 4, 6, 3, 5) Box(a, "B", Of(0.5, 0.5)) end,
				} do
					Case(`Less {outer}{axes}{scale}{off}{name}`, function(root)
						local h = Box(root, "H", Off(200, 120), { AutomaticSize = if outer == "XY" then Auto.XY else Auto.None })
						if outer == "listed" or outer == "row" then Put("UIListLayout", { FillDirection = if outer == "row" then Fill.Horizontal else Fill.Vertical }, h) end
						make(Box(h, "A", UDim2.new(scale, off, scale, off), { AutomaticSize = Auto[axes] }))
					end)
				end
			end
		end
	end
end

-- an automatic height under a ratio, in lists that centre
for _, outer in { "None", "Top", "Center", "Bottom", "row" } do
	for _, inner in { "None", "Top", "Center", "Bottom" } do
		for _, scale in { 1, 1.1 } do
			for _, high in { 20, 90 } do
				Case(`Centre {outer}{inner}{scale}{high}`, function(root)
					if outer ~= "None" then Put("UIListLayout", { FillDirection = if outer == "row" then Fill.Horizontal else Fill.Vertical, VerticalAlignment = if outer == "row" then V.Center else V[outer] }, root) end
					local h = Box(root, "H", Off(185, 99), { AutomaticSize = Auto.Y })
					Put("UIAspectRatioConstraint", { AspectRatio = 2.1575 }, h)
					if scale ~= 1 then Put("UIScale", { Scale = scale }, h) end
					if inner ~= "None" then Put("UIListLayout", { Padding = UDim.new(0, 6), VerticalAlignment = V[inner] }, h) end
					Box(h, "A", Off(60, high))
					Box(h, "B", Off(50, 30), { AutomaticSize = Auto.X })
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
