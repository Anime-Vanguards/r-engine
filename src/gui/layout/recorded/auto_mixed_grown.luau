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

-- items that end up larger than they ask for, between others, in lists that align
local Grows = {
	ratioY = function(p) local h = Box(p, "H", Off(185, 99), { AutomaticSize = Auto.Y }) Put("UIAspectRatioConstraint", { AspectRatio = 2.1575 }, h) Box(h, "A", Off(60, 120)) return h end,
	ratioX = function(p) local h = Box(p, "H", Off(99, 80), { AutomaticSize = Auto.X }) Put("UIAspectRatioConstraint", { AspectRatio = 0.6, DominantAxis = Enum.DominantAxis.Height }, h) Box(h, "A", Off(130, 20)) return h end,
	ratioXY = function(p) local h = Box(p, "H", Off(99, 80), { AutomaticSize = Auto.XY }) Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h) Box(h, "A", Off(130, 120)) return h end,
	pushY = function(p) local h = Box(p, "H", Off(60, 0), { AutomaticSize = Auto.Y }) Box(h, "A", Off(40, 50), { Position = Of(0, 0.5) }) return h end,
	pushX = function(p) local h = Box(p, "H", Off(0, 30), { AutomaticSize = Auto.X }) Box(h, "A", Off(50, 20), { Position = Of(0.5, 0) }) return h end,
	wideY = function(p) local h = Box(p, "H", Off(60, 20), { AutomaticSize = Auto.Y }) Box(h, "A", UDim2.new(1, 0, 1, 15)) return h end,
	wideX = function(p) local h = Box(p, "H", Off(20, 40), { AutomaticSize = Auto.X }) Box(h, "A", UDim2.new(1, 15, 1, 0)) return h end,
	capY = function(p) local h = Box(p, "H", Off(60, 20), { AutomaticSize = Auto.Y }) Put("UISizeConstraint", { MaxSize = Vector2.new(1000, 45) }, h) Box(h, "A", Off(30, 90)) return h end,
	capRatioY = function(p) local h = Box(p, "H", Off(120, 20), { AutomaticSize = Auto.Y }) Put("UISizeConstraint", { MinSize = Vector2.new(0, 50) }, h) Put("UIAspectRatioConstraint", { AspectRatio = 3 }, h) Box(h, "A", Off(30, 90)) return h end,
}
for grows, make in Grows do
	for _, list in { "None", "Down", "Across", "Grid" } do
		for _, at in { "Near", "Center", "Far" } do
			if (list == "None" or list == "Grid") and at ~= "Center" then continue end
			for _, outer in { "None", "XY" } do
				Case(`Grows {grows}{list}{at}{outer}`, function(root)
					local o = Box(root, "O", if outer == "None" then Of(1, 1) else Off(0, 0), { AutomaticSize = Auto[outer] })
					local props = { HorizontalAlignment = if at == "Near" then H.Left elseif at == "Center" then H.Center else H.Right, VerticalAlignment = if at == "Near" then V.Top elseif at == "Center" then V.Center else V.Bottom,
						SortOrder = Enum.SortOrder.Name }
					if list == "Grid" then props.CellSize, props.CellPadding = Off(90, 70), Off(5, 5) Put("UIGridLayout", props, o)
					elseif list ~= "None" then props.Padding, props.FillDirection = UDim.new(0, 5), if list == "Down" then Fill.Vertical else Fill.Horizontal Put("UIListLayout", props, o) end
					Box(o, "B", Off(30, 20)) make(o) Box(o, "K", Off(25, 35))
				end)
			end
		end
	end
end

-- words in lists that grow, with a scaled height
for _, outer in { "Y", "X", "XY" } do
	for _, axes in { "X", "Y", "XY" } do
		for _, kind in { "plain", "wrap", "scaled" } do
			for _, down in { true, false } do
				for index, text in { Text1, Text2 } do
					Case(`List {outer}{axes}{kind}{down}{index}`, function(root)
						local h = Box(root, "H", Off(120, 40), { AutomaticSize = Auto[outer] })
						Put("UIListLayout", { Padding = UDim.new(0, 5), FillDirection = if down then Fill.Vertical else Fill.Horizontal }, h)
						Label(h, "T", Of(0.5, 0.6), text, { AutomaticSize = Auto[axes], TextScaled = kind == "scaled", TextWrapped = kind ~= "plain" })
						Box(h, "B", Off(30, 20))
					end)
				end
			end
		end
	end
end

-- words with a padding of their own, beside an axis their holder grows on, and a box deeper
for _, outer in { "Y", "X", "XY" } do
	for _, axes in { "None", "X", "Y", "XY" } do
		for _, kind in { "plain", "wrap", "scaled" } do
			for index, text in { Text1, Text2 } do
				Case(`Pads {outer}{axes}{kind}{index}`, function(root)
					Pad(Label(Box(root, "H", Off(120, 40), { AutomaticSize = Auto[outer] }), "T", Of(0.5, 0.6), text, { AutomaticSize = Auto[axes], TextScaled = kind == "scaled", TextWrapped = kind ~= "plain" }), 4, 6, 3, 5)
				end)
				for deep, size in { Share = UDim2.new(1, -10, 0.8, 0), Fixed = UDim2.new(1, -10, 0, 50) } do
					Case(`Deep{deep} {outer}{axes}{kind}{index}`, function(root)
						Label(Box(Box(root, "H", Off(120, 40), { AutomaticSize = Auto[outer] }), "I", size, { Position = Off(5, 5) }), "T", Of(0.5, 0.6), text, { AutomaticSize = Auto[axes], TextScaled = kind == "scaled", TextWrapped = kind ~= "plain" })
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
		end
	end
	print(root.Name .. ": " .. table.concat(out, " | "))
end
