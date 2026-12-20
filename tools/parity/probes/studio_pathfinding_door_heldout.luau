-- Doors the door grids never had, for a held-out recording of the rule fitted to studio_pathfinding_door_widths.luau and
-- studio_pathfinding_door_fine.luau (a door W wide passes an AgentRadius r when W >= 2 max(min(r, 1), round(1.5 r - 10))): the same
-- doors moved off the 1-stud grid by half a stud and a stud, doors of half-stud widths, and a wall 6 studs thick. One line a case:
-- its label and the route's Status.
-- members: Path:ComputeAsync, Path.Status
local PathfindingService = game:GetService("PathfindingService")
local function Part(Size, Position)
	local New = Instance.new("Part")
	New.Anchored = true
	New.Size = Size
	New.Position = Position
	New.Parent = workspace
	return New
end
local Y = 2000
local Up = Vector3.new(0, 3, 0)
Part(Vector3.new(60, 2, 60), Vector3.new(0, Y - 1, 0))
-- a wall across the floor at x = 0, Thickness thick, with a door Width wide centred at z = Offset
local function Case(Label, Width, Offset, Thickness, Radius)
	local LeftLength = 30 + Offset - Width / 2
	local RightLength = 30 - Offset - Width / 2
	local Left = Part(Vector3.new(Thickness, 20, LeftLength), Vector3.new(0, Y + 10, -30 + LeftLength / 2))
	local Right = Part(Vector3.new(Thickness, 20, RightLength), Vector3.new(0, Y + 10, 30 - RightLength / 2))
	task.wait(0.2)
	local Path = PathfindingService:CreatePath({ AgentRadius = Radius })
	local Ok = pcall(function()
		Path:ComputeAsync(Vector3.new(-20, Y, 15) + Up, Vector3.new(20, Y, 15) + Up)
	end)
	print(`case {Label} w{Width} o{Offset} t{Thickness} r{Radius} {if Ok then Path.Status.Name else "error"}`)
	Left:Destroy()
	Right:Destroy()
end
for _, Offset in { 0.5, 1 } do
	for _, Width in { 4, 6, 8 } do
		for _, Radius in { 2, 8, 9 } do
			Case("offset", Width, Offset, 2, Radius)
		end
	end
end
for _, Width in { 3.5, 4.5, 7.5 } do
	for _, Radius in { 8, 8.5 } do
		Case("half", Width, 0, 2, Radius)
	end
end
for _, Width in { 4, 8 } do
	for _, Radius in { 2, 8, 9 } do
		Case("thick", Width, 0, 6, Radius)
	end
end
