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

-- a ratio on a box automatic along one axis or both: contents that share it, padding, the other dominant axis, limits, lists
local Holds = {
	shareWide = function(h) Box(h, "A", UDim2.new(0, 100, 0.5, 0)) end,
	wholeWide = function(h) Box(h, "A", UDim2.new(0, 100, 1, 0)) end,
	shareLong = function(h) Box(h, "A", UDim2.new(0, 190, 0.5, 0)) end,
	shareTall = function(h) Box(h, "A", UDim2.new(0.5, 0, 0, 100)) end,
	partWide = function(h) Box(h, "A", UDim2.new(0.3, 20, 0, 100)) end,
	partTall = function(h) Box(h, "A", UDim2.new(0, 100, 0.3, 20)) end,
	shareLow = function(h) Box(h, "A", UDim2.new(0.5, 0, 0, 70)) end,
	inside = function(h) Box(Box(h, "A", UDim2.new(0.5, 0, 0, 100)), "B", Off(30, 30)) end,
	placed = function(h) Box(h, "A", UDim2.new(0.5, 0, 0, 100), { Position = Of(0.5, 0) }) end,
	placedWide = function(h) Box(h, "A", UDim2.new(0, 100, 0.5, 0), { Position = Of(0, 0.5) }) end,
}
local Extra = {
	plain = function(h) end,
	sides = function(h) Pad(h, 10, 6, 0, 0) end,
	ends = function(h) Pad(h, 0, 0, 10, 6) end,
	limit = function(h) Put("UISizeConstraint", { MaxSize = Vector2.new(90, 90) }, h) end,
	least = function(h) Put("UISizeConstraint", { MinSize = Vector2.new(70, 70) }, h) end,
	high = function(h) h.UIAspectRatioConstraint.DominantAxis = Enum.DominantAxis.Height end,
	list = function(h) Put("UIListLayout", {}, h) end,
}
for _, axes in { "X", "Y", "XY" } do
	for _, ratio in { 0.5, 1, 2.87 } do
		for size, s in { wide = Off(200, 60), tall = Off(60, 200) } do
			for name, make in Holds do
				for extra, more in Extra do
					if extra == "plain" or ratio ~= 0.5 and string.find(name, "Wide") == nil and name ~= "inside" and name ~= "shareLow" or ratio ~= 0.5 and name == "shareWide" then
						Case(`Kept {axes}{ratio}{size}{name}{extra}`, function(root)
							local h = Box(root, "H", s, { AutomaticSize = Auto[axes] })
							Put("UIAspectRatioConstraint", { AspectRatio = ratio }, h)
							more(h)
							make(h)
						end)
					end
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
