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

-- what a box holds past its own box, on the axis a ratio asks for and on an automatic one: `Past <axis><holder> <contents>`.
-- u runs along the axis that is measured, v across it
for _, axis in { "X", "Y" } do
	local x = axis == "X"
	local function S(us, uo, vs, vo) return if x then UDim2.new(us, uo, vs, vo) else UDim2.new(vs, vo, us, uo) end
	local function Mid(at) return { Position = S(at, 0, 0, 0), AnchorPoint = if x then Vector2.new(at, 0) else Vector2.new(0, at) } end
	local function List(h, along, align)
		Put("UIListLayout", {
			FillDirection = if along == x then Fill.Horizontal else Fill.Vertical,
			HorizontalAlignment = if x then H[({ Start = "Left", Center = "Center", End = "Right" })[align]] else H.Left,
			VerticalAlignment = if x then V.Top else V[({ Start = "Top", Center = "Center", End = "Bottom" })[align]],
			SortOrder = Enum.SortOrder.LayoutOrder,
		}, h)
	end
	local function Row(h, size, align, props)
		local a = Box(h, "A", size, props)
		List(a, true, align)
		Box(a, "B", S(0, 45, 0, 10), { LayoutOrder = 1 })
		Box(a, "C", S(0, 45, 0, 10), { LayoutOrder = 2 })
	end
	local Holds = {
		box = function(h) Box(Box(h, "A", S(0, 40, 0, 20)), "B", S(0, 90, 0, 10)) end,
		boxBefore = function(h) Box(Box(h, "A", S(0, 40, 0, 20)), "B", S(0, 90, 0, 10), { Position = S(0, -30, 0, 0) }) end,
		boxMid = function(h) Box(Box(h, "A", S(0, 40, 0, 20), Mid(0.5)), "B", S(0, 90, 0, 10), Mid(0.5)) end,
		boxEnd = function(h) Box(Box(h, "A", S(0, 40, 0, 20), Mid(1)), "B", S(0, 90, 0, 10)) end,
		rowStart = function(h) Row(h, S(0, 40, 0, 20), "Start") end,
		rowCenter = function(h) Row(h, S(0, 40, 0, 20), "Center") end,
		rowEnd = function(h) Row(h, S(0, 40, 0, 20), "End") end,
		rowMid = function(h) Row(h, S(0, 40, 0, 20), "Center", Mid(0.5)) end,
		share = function(h) Box(Box(h, "A", S(0.5, 0, 0, 20)), "B", S(0, 90, 0, 10)) end,
		shareMid = function(h) Box(Box(h, "A", S(0.5, 0, 0, 20)), "B", S(0, 90, 0, 10), Mid(0.5)) end,
		shareRow = function(h) Row(h, S(0.5, 0, 0, 20), "Start") end,
		shareRowCenter = function(h) Row(h, S(0.5, 0, 0, 20), "Center") end,
		shareShare = function(h) Box(Box(h, "A", S(0.5, 0, 0, 20)), "B", S(1.6, 0, 0, 10)) end,
		wholeShare = function(h) Box(Box(h, "A", S(1, 0, 0, 20)), "B", S(1.5, 0, 0, 10)) end,
		wholeShareMid = function(h) Box(Box(h, "A", S(1, 0, 1, 0)), "B", S(1.5, 0, 1.5, 0), { Position = Of(0.5, 0.5), AnchorPoint = Vector2.new(0.5, 0.5) }) end,
		deep = function(h) Box(Box(Box(h, "A", S(0.5, 0, 0, 20)), "B", S(0.5, 0, 0, 10)), "C", S(0, 90, 0, 5)) end,
		deepBox = function(h) Box(Box(Box(h, "A", S(0.5, 0, 0, 20)), "B", S(0, 40, 0, 10), Mid(0.5)), "C", S(0, 90, 0, 5)) end,
	}
	for _, align in { "Start", "Center", "End" } do
		for _, grows in { true, false } do
			for _, inner in { "Start", "Center" } do
				Holds[`main{align}{if grows then "Grow" else "Held"}{inner}`] = function(h)
					local main = Box(h, "D", S(1, 0, 0, if grows then 0 else 60), { AutomaticSize = if grows then Auto[if x then "Y" else "X"] else Auto.None })
					List(main, false, align)
					Row(main, S(0, 40, 0, 20), inner, { LayoutOrder = 1 })
					Box(main, "E", S(0, 70, 0, 20), { LayoutOrder = 2 })
				end
			end
		end
		Holds[`main{align}Share`] = function(h)
			local main = Box(h, "D", S(1, 0, 0, 0), { AutomaticSize = Auto[if x then "Y" else "X"] })
			List(main, false, align)
			Box(Box(main, "A", S(0.95, 0, 0, 20), { LayoutOrder = 1 }), "B", S(0, 60, 0, 10), Mid(0.5))
			Box(main, "E", S(0, 40, 0, 20), { LayoutOrder = 2 })
		end
		Holds[`main{align}Shares`] = function(h)
			local main = Box(h, "D", S(1, 0, 0, 0), { AutomaticSize = Auto[if x then "Y" else "X"] })
			List(main, false, align)
			Box(Box(main, "A", S(0.95, 0, 0, 20), { LayoutOrder = 1 }), "B", S(1, 0, 0, 10))
			Box(main, "E", S(0, 40, 0, 20), { LayoutOrder = 2 })
		end
	end
	local Holders = {
		-- (automatic across: its height is what the ratio makes of the width that is measured)
		ratio = function(root)
			local h = Box(root, "H", S(0, 100, 0, 10), { AutomaticSize = Auto[if x then "Y" else "X"] })
			Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h)
			return h
		end,
		both = function(root)
			local h = Box(root, "H", S(0, 100, 0, 10), { AutomaticSize = Auto.XY })
			Put("UIAspectRatioConstraint", { AspectRatio = 1 }, h)
			return h
		end,
		plain = function(root) return Box(root, "H", S(0, 0, 0, 10), { AutomaticSize = Auto[axis] }) end,
		sized = function(root) return Box(root, "H", S(0, 50, 0, 10), { AutomaticSize = Auto.XY }) end,
	}
	for holder, hold in Holders do
		for name, make in Holds do
			Case(`Past {axis}{holder} {name}`, function(root)
				local h = hold(root)
				if holder == "ratio" or holder == "both" then
					Box(h, "S", S(0, 5, 0, 500))
					Box(h, "M", S(0, 3, 1, 0))
				end
				make(h)
			end)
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
