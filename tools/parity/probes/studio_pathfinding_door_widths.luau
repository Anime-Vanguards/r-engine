-- Which doors an agent of each AgentRadius fits through, for a recording: docs_pathfinding_routes.luau's one door (8 studs wide)
-- let an AgentRadius of 6 through on a Studio 0.751 client, which does not tell a cap on the radius from another measure of the
-- agent's space. A wall with one door at a time, its width from 2 to 16 studs, and a route across it for each radius: the line gives
-- each radius's Status (S Success, N NoPath, other names in full) in order.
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
local Radii = { 0.5, 1, 2, 3, 4, 5, 6, 8, 12 }
local Short = { Success = "S", NoPath = "N" }
print("radii " .. table.concat(Radii, " "))
for _, Width in { 2, 3, 4, 5, 6, 7, 8, 10, 12, 16 } do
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
