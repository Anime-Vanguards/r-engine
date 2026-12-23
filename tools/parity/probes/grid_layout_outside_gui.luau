-- What a UIGridLayout, a UIListLayout and a UITableLayout answer where no GUI holds them: under a Model or a Folder in the
-- Workspace, loose, under a Frame with no ScreenGui, with some, invisible and no GuiObjects beside them, for each FillDirection
-- and FillDirectionMaxCells, and after a sibling comes or goes.
local function V2(Value)
	return P.f32(Value.X) .. "," .. P.f32(Value.Y)
end
local function Tell(Name, Grid)
	print(Name, "count", V2(Grid.AbsoluteCellCount), "cell", V2(Grid.AbsoluteCellSize), "content", V2(Grid.AbsoluteContentSize))
end
local function Fill(Holder, Count, Class)
	for Index = 1, Count do
		local Made = Instance.new(Class or "Frame")
		Made.Name = Class or "Cell" .. Index
		Made.Parent = Holder
	end
end
local Kinds = {
	{ "model in workspace", function() return Instance.new("Model"), workspace end },
	{ "folder in workspace", function() return Instance.new("Folder"), workspace end },
	{ "loose folder", function() return Instance.new("Folder") end },
	{ "loose frame", function() return Instance.new("Frame") end },
	{ "frame in workspace", function() return Instance.new("Frame"), workspace end },
	{ "loose sized frame", function()
		local Made = Instance.new("Frame")
		Made.Size = UDim2.fromOffset(330, 220)
		return Made
	end },
	{ "part in workspace", function() return Instance.new("Part"), workspace end },
}
for _, Kind in Kinds do
	local Holder, Parent = Kind[2]()
	Holder.Parent = Parent
	local Grid = Instance.new("UIGridLayout")
	Grid.Parent = Holder
	Tell(Kind[1] .. " empty", Grid)
	Fill(Holder, 7)
	Tell(Kind[1] .. " seven", Grid)
	Grid.FillDirection = Enum.FillDirection.Vertical
	Tell(Kind[1] .. " vertical", Grid)
	Grid.FillDirectionMaxCells = 3
	Tell(Kind[1] .. " vertical max 3", Grid)
	Grid.FillDirection = Enum.FillDirection.Horizontal
	Tell(Kind[1] .. " horizontal max 3", Grid)
	Grid.FillDirectionMaxCells = 0
	Grid.CellSize = UDim2.fromOffset(20, 30)
	Tell(Kind[1] .. " small cells", Grid)
	Grid.CellSize = UDim2.fromScale(0.5, 0.25)
	Tell(Kind[1] .. " scaled cells", Grid)
	Holder:FindFirstChild("Cell2").Visible = false
	Tell(Kind[1] .. " one hidden", Grid)
	Holder:FindFirstChild("Cell3"):Destroy()
	Tell(Kind[1] .. " one gone", Grid)
	Fill(Holder, 1, "Folder")
	Fill(Holder, 1, "BillboardGui")
	Fill(Holder, 1, "UIPadding")
	Tell(Kind[1] .. " others beside", Grid)
	Fill(Holder, 1, "TextLabel")
	Fill(Holder, 1, "InputActionLabel")
	Tell(Kind[1] .. " labels beside", Grid)
	task.wait()
	Tell(Kind[1] .. " a frame later", Grid)
	local List = Instance.new("UIListLayout")
	List.Parent = Holder
	print(Kind[1] .. " a list beside the grid", "content", V2(List.AbsoluteContentSize))
	Grid.Parent = nil
	Tell(Kind[1] .. " taken out", Grid)
	print(Kind[1] .. " a list alone", "content", V2(List.AbsoluteContentSize))
	Holder:Destroy()
	Tell(Kind[1] .. " after", Grid)
end
