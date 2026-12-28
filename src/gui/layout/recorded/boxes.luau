local None, X, Y, XY = Enum.AutomaticSize.None, Enum.AutomaticSize.X, Enum.AutomaticSize.Y, Enum.AutomaticSize.XY
local Flip = false
local function Turn2(v) return Flip and UDim2.new(v.Y, v.X) or v end
local function TurnA(a) return Flip and (a == X and Y or a == Y and X) or a end
local function Frame(parent, name, size, auto, props)
	local f = Instance.new("Frame")
	f.Name, f.Size, f.AutomaticSize = name, Turn2(size), TurnA(auto or None)
	for key, value in props or {} do
		if key == "Position" then value = Turn2(value) elseif key == "AnchorPoint" and Flip then value = Vector2.new(value.Y, value.X) end
		f[key] = value
	end
	f.Parent = parent
	return f
end
local function List(parent, row, props)
	local list = Instance.new("UIListLayout")
	list.SortOrder = Enum.SortOrder.LayoutOrder
	list.FillDirection = (row ~= Flip) and Enum.FillDirection.Horizontal or Enum.FillDirection.Vertical
	for key, value in props or {} do list[key] = value end
	list.Parent = parent
	return list
end
local function Pad(parent, left, right)
	local pad = Instance.new("UIPadding")
	pad[Flip and "PaddingTop" or "PaddingLeft"], pad[Flip and "PaddingBottom" or "PaddingRight"] = UDim.new(0, left), UDim.new(0, right)
	pad.Parent = parent
end
local function Flex(parent, mode, grow, shrink)
	local flex = Instance.new("UIFlexItem")
	flex.FlexMode = Enum.UIFlexMode[mode]
	if mode == "Custom" then flex.GrowRatio, flex.ShrinkRatio = grow, shrink end
	flex.Parent = parent
end
local Cases = {}
local function Case(name, build)
	for _, flip in { false, true } do
		Flip = flip
		local root = Frame(Gui, name, UDim2.fromOffset(600, 480))
		if build(root) == false then root:Destroy() else table.insert(Cases, { root, flip }) end
	end
end
local function Say()
	for _, case in Cases do
		local root, turned = case[1], case[2]
		local out = {}
		local function Add(f)
			for _, child in f:GetChildren() do
				if child:IsA("GuiObject") then
					local at, size = child.AbsolutePosition - root.AbsolutePosition, child.AbsoluteSize
					if turned then at, size = Vector2.new(at.Y, at.X), Vector2.new(size.Y, size.X) end
					table.insert(out, string.format("%s %.2f %.2f %.2f %.2f", child.Name, at.X, at.Y, size.X, size.Y))
					Add(child)
				end
			end
		end
		Add(root)
		print(root.Name .. ": " .. table.concat(out, " | "))
	end
end
