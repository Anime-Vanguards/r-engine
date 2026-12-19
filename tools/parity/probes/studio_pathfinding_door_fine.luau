-- studio_pathfinding_door_widths.luau's grid finer where it changes, for a recording: a Studio 0.751 play test let radii up to 6
-- through a 2-stud door, 8 through 4 studs and up, 12 only through 16. Radii 6 to 12 by halves against doors 2 to 16 studs wide by
-- whole studs: the line gives each radius's Status (S Success, N NoPath, other names in full) in order.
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
local Radii = { 6, 6.5, 7, 7.5, 8, 8.5, 9, 9.5, 10, 10.5, 11, 11.5, 12 }
local Short = { Success = "S", NoPath = "N" }
print("radii " .. table.concat(Radii, " "))
for Width = 2, 16 do
	-- the wall: two pieces leaving a door of Width around z = 0, open to the ceiling
	local Side = (60 - Width) / 2
	local Left = Part(Vector3.new(2, 20, Side), Vector3.new(0, Y + 10, -(Width + Side) / 2))
	local Right = Part(Vector3.new(2, 20, Side), Vector3.new(0, Y + 10, (Width + Side) / 2))
	task.wait(0.2)
	local Statuses = {}
	for _, Radius in Radii do
		local Path = PathfindingService:CreatePath({ AgentRadius = Radius })
		local Ok = pcall(function()
			Path:ComputeAsync(Vector3.new(-20, Y, 15) + Up, Vector3.new(20, Y, 15) + Up)
		end)
		local Name = if Ok then Path.Status.Name else "error"
		table.insert(Statuses, Short[Name] or Name)
	end
	print("door " .. Width .. " " .. table.concat(Statuses, " "))
	Left:Destroy()
	Right:Destroy()
end
