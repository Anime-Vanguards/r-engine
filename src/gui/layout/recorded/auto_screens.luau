local None, X, Y, XY = Enum.AutomaticSize.None, Enum.AutomaticSize.X, Enum.AutomaticSize.Y, Enum.AutomaticSize.XY
local function Frame(parent, name, size, auto, props)
	local f = Instance.new("Frame")
	f.Name, f.Size, f.AutomaticSize = name, size, auto or None
	for key, value in props or {} do f[key] = value end
	f.Parent = parent
	return f
end
local function List(parent, props)
	local list = Instance.new("UIListLayout")
	list.SortOrder = Enum.SortOrder.LayoutOrder
	for key, value in props do list[key] = value end
	list.Parent = parent
end
local function Scale(parent, value)
	local scale = Instance.new("UIScale")
	scale.Scale = value
	scale.Parent = parent
end
local function Pad(parent, left, right, top, bottom)
	local pad = Instance.new("UIPadding")
	pad.PaddingLeft, pad.PaddingRight, pad.PaddingTop, pad.PaddingBottom = UDim.new(0, left), UDim.new(0, right), UDim.new(0, top), UDim.new(0, bottom)
	pad.Parent = parent
end
local Center, Middle = Enum.HorizontalAlignment.Center, Enum.VerticalAlignment.Center

-- the shop timer: a bar 250 wide, and a full-width row with a box at each end
local function Timer(name, anchor, position, scaled)
	local holder = Frame(Gui, name, UDim2.fromOffset(1000, 600))
	if scaled then Scale(holder, 0.874) end
	local timer = Frame(holder, "Timer", UDim2.new(), XY, { AnchorPoint = anchor, Position = position })
	List(timer, { HorizontalAlignment = Center, VerticalAlignment = Middle, Padding = UDim.new(0, 10) })
	local info = Frame(timer, "Info", UDim2.fromScale(1, 0), Y, { LayoutOrder = 1 })
	Pad(info, 0, 0, 10, 0)
	Frame(info, "Caption", UDim2.fromOffset(110, 18), XY, { AnchorPoint = Vector2.new(0, 0.5) })
	Frame(info, "Time", UDim2.fromOffset(54, 18), XY, { AnchorPoint = Vector2.new(1, 0.5), Position = UDim2.fromScale(1, 0) })
	Frame(timer, "Bar", UDim2.fromOffset(250, 8), None, { LayoutOrder = 2 })
end
Timer("GoldShop", Vector2.new(1, 1), UDim2.new(1, -20, 1, -20), true)
Timer("ShopKit", Vector2.new(0.5, 0), UDim2.new(0.5, 0, 0.5, 15), true)
Timer("GoldShopPlain", Vector2.new(1, 1), UDim2.new(1, -20, 1, -20), false)
Timer("ShopKitPlain", Vector2.new(0.5, 0), UDim2.new(0.5, 0, 0.5, 15), false)

-- the grow row: two automatic flex items, Grow 1 and Grow 2, each around a full-width box
local function Grow(parent, name, size)
	local row = Frame(parent, name, size, None, { LayoutOrder = 2 })
	Pad(row, 12, 12, 12, 12)
	List(row, { FillDirection = Enum.FillDirection.Horizontal, Padding = UDim.new(0, 8) })
	for grow = 1, 2 do
		local item = Frame(row, "Item" .. grow, UDim2.new(), XY, { LayoutOrder = grow })
		local flex = Instance.new("UIFlexItem")
		flex.FlexMode, flex.GrowRatio, flex.ShrinkRatio = Enum.UIFlexMode.Custom, grow, 1
		flex.Parent = item
		Frame(Frame(item, "Box", UDim2.new(1, 0, 0, 40)), "Label", UDim2.fromScale(1, 1))
	end
end
Grow(Gui, "Grow", UDim2.fromOffset(1160, 64))
for _, auto in { None, Y } do
	local story = Frame(Gui, "GrowIn" .. auto.Name, UDim2.fromOffset(1200, 900))
	local stack = Frame(story, "Stack", UDim2.fromScale(1, 1), auto)
	Pad(stack, 20, 20, 20, 20)
	List(stack, { Padding = UDim.new(0, 32) })
	Frame(stack, "Heading", UDim2.new(1, 0, 0, 18), None, { LayoutOrder = 1 })
	Grow(stack, "Row", UDim2.new(1, 0, 0, 64))
end

-- the trade card: an automatic panel with scaled padding in an automatic card that a picture reaches out of
local holder = Frame(Gui, "Trade", UDim2.fromOffset(325, 0), Y)
List(holder, { HorizontalAlignment = Center, VerticalAlignment = Middle })
local card = Frame(holder, "Card", UDim2.fromOffset(500, 158), Y)
local main = Frame(card, "Main", UDim2.fromScale(1, 0.8862), Y)
Frame(main, "Alert", UDim2.new(1, 0, 0, 40), None, { LayoutOrder = -1 })
Frame(main, "Description", UDim2.fromOffset(375, 52), Y, { LayoutOrder = 1 })
local buttons = Frame(main, "Buttons", UDim2.fromOffset(354, 35), Y, { LayoutOrder = 2 })
List(buttons, { FillDirection = Enum.FillDirection.Horizontal, HorizontalAlignment = Center, Padding = UDim.new(0.03, 0) })
for index = 1, 2 do Scale(Frame(buttons, "Pill" .. index, UDim2.fromOffset(200, 65)), 0.885) end
List(main, { HorizontalAlignment = Center, VerticalAlignment = Middle, Padding = UDim.new(0.09, 0) })
Scale(main, 1)
Pad(main, 15, 15, 25, 25)
Frame(card, "Shadow", UDim2.fromScale(1, 1))
Scale(card, 0.65)
Frame(card, "Avatar", UDim2.fromScale(0.8, 0.8), None, { AnchorPoint = Vector2.new(0, 1), Position = UDim2.fromScale(0.02, 1.15), SizeConstraint = Enum.SizeConstraint.RelativeYY })

local function Say(f, base, path)
	local at, size = f.AbsolutePosition - base, f.AbsoluteSize
	print(string.format("%s %.2f %.2f %.2f %.2f", path, at.X, at.Y, size.X, size.Y))
	for _, child in f:GetChildren() do
		if child:IsA("GuiObject") then Say(child, base, path .. "." .. child.Name) end
	end
end
for _, top in Gui:GetChildren() do Say(top, top.AbsolutePosition, top.Name) end
