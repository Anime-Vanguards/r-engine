-- The recorded screen: 1920 x 1080 below a top bar of 58
local Screen = Instance.new("Frame")
Screen.Size, Screen.Parent = UDim2.fromOffset(1920, 1022), Gui
Gui = Screen
local Inset, Auto = Enum.ScrollBarInset, Enum.AutomaticSize
local Fixed, All = UDim2.fromOffset, {}
local function Box(frame, name, size, position, anchor)
	local box = Instance.new("Frame")
	box.Name, box.Size, box.Position, box.AnchorPoint = name, size, position or UDim2.new(), anchor or Vector2.zero
	box.Parent = frame
	return box
end
local function Case(name, across, down, auto, canvas, props)
	local frame = Instance.new("ScrollingFrame")
	frame.Name, frame.Size, frame.ScrollBarThickness, frame.BorderSizePixel = name, Fixed(150, 90), 12, 0
	frame.VerticalScrollBarInset, frame.HorizontalScrollBarInset = down, across
	frame.AutomaticCanvasSize, frame.CanvasSize = auto, canvas or Fixed(0, 0)
	for key, value in props or {} do frame[key] = value end
	frame.Parent = Gui
	table.insert(All, frame)
	return frame
end
local function Pad(frame, left, right, top, bottom)
	local pad = Instance.new("UIPadding")
	pad.PaddingLeft, pad.PaddingRight, pad.PaddingTop, pad.PaddingBottom = left, right, top, bottom
	pad.Parent = frame
end
local function List(frame, props)
	local list = Instance.new("UIListLayout")
	list.SortOrder = Enum.SortOrder.LayoutOrder
	for key, value in props or {} do list[key] = value end
	list.Parent = frame
end
local function Words(frame, size, auto, props)
	local label = Instance.new("TextLabel")
	label.Name, label.Size, label.AutomaticSize, label.TextWrapped = "Words", size, auto or Auto.Y, true
	label.FontFace, label.TextSize, label.Text = Font.new("rbxasset://fonts/families/SourceSansPro.json"), 18, "Which units would you like to unequip and which ones would you like to keep"
	for key, value in props or {} do label[key] = value end
	label.Parent = frame
	return label
end
local Whole = UDim2.fromScale(1, 1)
local None, Bar, Always = Inset.None, Inset.ScrollBar, Inset.Always
-- the width of a canvas automatic on Y from which its horizontal bar counts
for _, kind in {
	{ "both", Bar, Bar }, { "across", Bar, None }, { "always", Bar, Always },
	{ "border", Bar, Bar, { BorderSizePixel = 3 } }, { "thin", Bar, Bar, { ScrollBarThickness = 5 } },
	{ "onlyY", Bar, Bar, { ScrollingDirection = Enum.ScrollingDirection.Y } }, { "onlyX", Bar, Bar, { ScrollingDirection = Enum.ScrollingDirection.X } },
} do
	for width = 118, 154 do
		if width % 2 == 0 or (width > 122 and width < 128) or (width > 133 and width < 141) or width > 143 then
			local frame = Case(kind[1] .. width, kind[2], kind[3], Auto.Y, Fixed(width, 0), kind[4])
			Box(frame, "Held", Fixed(20, 40))
			Box(frame, "Tall", UDim2.new(0, 10, 0, 86))
			if width >= 134 then Words(frame, UDim2.fromScale(1, 0)) end
		end
	end
end
for _, mode in { { "None", None }, { "Bar", Bar }, { "Always", Always } } do
	for _, axis in { "Y", "XY" } do
		local function Listed(kind, props, size, canvas)
			local frame = Case(kind .. axis .. mode[1], mode[2], mode[2], Auto[axis], canvas)
			List(frame, props)
			return frame
		end
		local Fill, Row = Enum.UIFlexAlignment.Fill, Enum.FillDirection.Horizontal
		local a = Listed("fillDown", { VerticalFlex = Fill })
		Box(a, "I", Fixed(40, 20)) Box(a, "J", Fixed(30, 30))
		a = Listed("fillAcross", { HorizontalFlex = Fill })
		Box(a, "I", Fixed(40, 20)) Box(a, "J", Fixed(30, 30))
		a = Listed("fillRow", { HorizontalFlex = Fill, FillDirection = Row })
		Box(a, "I", Fixed(40, 20)) Box(a, "J", Fixed(30, 30))
		a = Listed("fillRowMore", { HorizontalFlex = Fill, FillDirection = Row })
		Box(a, "I", Fixed(90, 20)) Box(a, "J", Fixed(80, 100))
		a = Listed("rowWhole", { FillDirection = Row })
		Box(Box(a, "I", UDim2.fromScale(0.5, 1)), "Deep", Fixed(170, 200))
		a = Listed("rowBox", { FillDirection = Row })
		Box(Box(a, "I", Fixed(40, 40)), "Deep", Fixed(170, 200))
		a = Listed("center", { HorizontalAlignment = Enum.HorizontalAlignment.Center, VerticalAlignment = Enum.VerticalAlignment.Center })
		Box(a, "I", Fixed(160, 20)) Box(a, "J", Fixed(30, 30))
		a = Listed("gap", { Padding = UDim.new(0.1, 0) })
		Box(a, "I", Fixed(40, 50)) Box(a, "J", Fixed(30, 50))
		a = Listed("gapWide", { Padding = UDim.new(0.1, 0) }, nil, Fixed(300, 200))
		Box(a, "I", Fixed(40, 120)) Box(a, "J", Fixed(30, 90))
		a = Case("grid" .. axis .. mode[1], mode[2], mode[2], Auto[axis])
		local grid = Instance.new("UIGridLayout")
		grid.CellSize, grid.CellPadding = UDim2.fromScale(0.45, 0.4), UDim2.fromScale(0.05, 0.05)
		grid.Parent = a
		for index = 1, 5 do Box(a, "C" .. index, Fixed(0, 0)) end
		a = Case("folder" .. axis .. mode[1], mode[2], mode[2], Auto[axis])
		local folder = Instance.new("Folder")
		folder.Parent = a
		List(folder, { Padding = UDim.new(0.1, 0) })
		Box(folder, "I", UDim2.new(1, 0, 0, 60)) Box(folder, "J", Fixed(170, 50))
	end
end
for _, frame in All do
	local w, c, at = frame.AbsoluteWindowSize, frame.AbsoluteCanvasSize, frame.AbsolutePosition
	local out = { string.format("window %.2f %.2f canvas %.2f %.2f", w.X, w.Y, c.X, c.Y) }
	local function Add(f)
		for _, child in f:GetChildren() do
			if child:IsA("Folder") then Add(child) end
			if child:IsA("GuiObject") then
				local p, s = child.AbsolutePosition - at, child.AbsoluteSize
				table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, p.X, p.Y, s.X, s.Y))
				Add(child)
			end
		end
	end
	Add(frame)
	print(frame.Name .. ": " .. table.concat(out, " | "))
end
