local Made = {}
local V = Vector2.new
local Cells = { V(100, 80), V(60, 20), V(20, 60) }
local Limits = {
	{ V(0, 0), V(50, 1000) }, { V(0, 0), V(1000, 50) }, { V(0, 0), V(50, 50) }, { V(0, 0), V(10, 10) },
	{ V(110, 0), V(1000, 1000) }, { V(0, 90), V(1000, 1000) }, { V(110, 90), V(1000, 1000) }, { V(30, 30), V(1000, 1000) },
	{ V(30, 0), V(50, 1000) }, { V(0, 30), V(1000, 50) }, { V(30, 0), V(1000, 50) }, { V(0, 30), V(50, 1000) }, { V(110, 0), V(1000, 50) }, { V(0, 90), V(50, 1000) },
	{ V(20, 60), V(1000, 70) }, { V(0, 60), V(120, 1000) }, { V(60, 60), V(70, 70) }, { V(70, 0), V(70, 1000) }, { V(0, 0), V(1000, 1000) },
}
local function Box(parent, name, x, y)
	local box = Instance.new("Frame")
	box.Name = name
	box.BorderSizePixel = 0
	box.Size = UDim2.fromOffset(x, y)
	box.Parent = parent
	return box
end
local function Limit(box, limit)
	local made = Instance.new("UISizeConstraint")
	made.MinSize = limit[1]
	made.MaxSize = limit[2]
	made.Parent = box
end
local function Case(name, cell, limits, own, extra)
	local holder = Box(Gui, name, 400, 300)
	local grid = Instance.new("UIGridLayout")
	grid.CellSize = UDim2.fromOffset(cell.X, cell.Y)
	grid.CellPadding = UDim2.fromOffset(5, 5)
	grid.SortOrder = Enum.SortOrder.LayoutOrder
	grid.Parent = holder
	local boxes = {}
	for index, limit in limits do
		local box = Box(holder, "B" .. index, own.X, own.Y)
		box.LayoutOrder = index
		if limit then Limit(box, limit) end
		if extra then extra(box, index) end
		table.insert(boxes, box)
	end
	table.insert(Made, { name, holder, boxes, grid })
end
for c, cell in Cells do
	for l, limit in Limits do
		Case(`One {c} {l}`, cell, { limit }, V(30, 30))
		Case(`Two {c} {l}`, cell, { false, limit, false }, V(30, 30))
		Case(`Big {c} {l}`, cell, { limit }, V(300, 200))
		Case(`Hid {c} {l}`, cell, { limit, false }, V(30, 30), function(box, index) if index == 1 then box.Visible = false end end)
		Case(`Sca {c} {l}`, cell, { limit, false }, V(30, 30), function(box, index) if index == 1 then local s = Instance.new("UIScale") s.Scale = 1.5 s.Parent = box end end)
		Case(`Rat {c} {l}`, cell, { limit, false }, V(30, 30), function(box, index) if index == 1 then local s = Instance.new("UIAspectRatioConstraint") s.AspectRatio = 2 s.Parent = box end end)
		Case(`Aut {c} {l}`, cell, { limit, false }, V(30, 30), function(box, index) if index == 1 then box.AutomaticSize = Enum.AutomaticSize.XY Box(box, "C", 40, 40) end end)
	end
end
local function At(box, holder)
	return string.format("%.2fx%.2f at %.2f,%.2f", box.AbsoluteSize.X, box.AbsoluteSize.Y, box.AbsolutePosition.X - holder.AbsolutePosition.X, box.AbsolutePosition.Y - holder.AbsolutePosition.Y)
end
for _, made in Made do
	local out = {}
	for _, box in made[3] do table.insert(out, box.Name .. " " .. At(box, made[2])) end
	print(made[1] .. ": " .. table.concat(out, " | ") .. string.format(" | all %.2fx%.2f", made[4].AbsoluteContentSize.X, made[4].AbsoluteContentSize.Y))
end
print("done")
