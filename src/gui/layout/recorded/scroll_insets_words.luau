-- The recorded screen: 1920 x 1080 below a top bar of 58
local Screen = Instance.new("Frame")
Screen.Size, Screen.Parent = UDim2.fromOffset(1920, 1022), Gui
Gui = Screen
local Held = Instance.new("Frame")
Held.Size = UDim2.fromOffset(400, 300)
Held.Parent = Gui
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
	frame.Parent = Held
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
-- which canvas sizes on the other axis make its bar count: { scale, offset } of a 400 x 300 parent
local Sizes = {
	{ 0, 0 }, { 0, 0.25 }, { 0, 1 }, { 0, 5 }, { 0, 20 }, { 0, 60 }, { 0, 77 }, { 0, 90 }, { 0, 100 }, { 0, 116 }, { 0, 200 }, { 0, -5 }, { 0, -200 },
	{ 0.001, 0 }, { 0.05, 0 }, { 0.15, 0 }, { 0.25, 0 }, { 0.3, 0 }, { 0.33, 0 }, { 0.35, 0 }, { 0.36, 0 }, { 0.375, 0 }, { 0.4, 0 }, { 0.5, 0 }, { 1, 0 }, { 2, 0 }, { -0.1, 0 },
	{ 0.1, 1 }, { 0.1, 20 }, { 0.3, 10 }, { 0.5, -100 }, { 0.5, -20 }, { 0.5, 1 }, { -0.1, 100 }, { -0.1, 300 },
}
for index, size in Sizes do
	local frame = Case(string.format("down%d(%g,%g)", index, size[1], size[2]), Bar, Bar, Auto.Y, UDim2.new(size[1], size[2], 0, 0))
	Box(frame, "Tall", Fixed(10, 86))
	frame = Case(string.format("downWords%d(%g,%g)", index, size[1], size[2]), Bar, Bar, Auto.Y, UDim2.new(size[1], size[2], 0, 0))
	Words(frame, UDim2.fromScale(1, 0))
	frame = Case(string.format("across%d(%g,%g)", index, size[1], size[2]), Bar, Bar, Auto.X, UDim2.new(0, 0, size[1], size[2]))
	Box(frame, "Wide", Fixed(146, 10))
	frame = Case(string.format("acrossWords%d(%g,%g)", index, size[1], size[2]), Bar, Bar, Auto.X, UDim2.new(0, 0, size[1], size[2]))
	Words(frame, UDim2.new(), Auto.XY)
	frame = Case(string.format("downList%d(%g,%g)", index, size[1], size[2]), Bar, None, Auto.Y, UDim2.new(size[1], size[2], 0, 0))
	List(frame, { Padding = UDim.new(0.1, 0) })
	Box(frame, "I", UDim2.new(1, 0, 0, 40)) Box(frame, "J", UDim2.new(0, 30, 0.5, 0))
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
