-- Path and PathfindingService:CreatePath as Roblox's reference states them (expected/docs_path.txt names the pages): CreatePath
-- returns a Path with or without agent parameters, a Path is not creatable and its Status is a read-only PathStatus, and
-- ComputeAsync between points inside a solid object leaves Status at NoPath with GetWaypoints an empty array
-- members: PathfindingService:CreatePath, Path.Status, Path:ComputeAsync, Path:GetWaypoints
local PathfindingService = game:GetService("PathfindingService")
local function Ok(F)
	return tostring((pcall(F)))
end

-- "Returns: A Path object"; agentParameters defaults to nil
local Path = PathfindingService:CreatePath()
print("create-default " .. Path.ClassName)
-- the page's agent parameters table
local WithParameters = PathfindingService:CreatePath({
	AgentRadius = 3,
	AgentHeight = 6,
	AgentCanJump = false,
	AgentCanClimb = true,
	WaypointSpacing = 8,
	Costs = { Water = 20 },
})
print("create-parameters " .. WithParameters.ClassName)
print("create-new-object " .. tostring(PathfindingService:CreatePath() ~= Path))
-- tags: NotCreatable
print("not-creatable " .. Ok(function()
	return Instance.new("Path")
end))
-- Status: "The Enum.PathStatus of the generated Path"; tags: ReadOnly
print("status-type " .. typeof(Path.Status) .. " " .. tostring(Path.Status.EnumType == Enum.PathStatus))
print("status-read-only " .. Ok(function()
	Path.Status = Enum.PathStatus.Success
end))

-- "Otherwise the status will be Enum.PathStatus.NoPath which can occur ... if the points are inside of solid objects";
-- "If a path could not be computed, this function will return an empty array"
local Block = Instance.new("Part")
Block.Anchored = true
Block.Size = Vector3.new(64, 64, 64)
Block.Position = Vector3.new(0, 0, 0)
Block.Parent = workspace
Path:ComputeAsync(Vector3.new(0, 0, 0), Vector3.new(8, 0, 8))
print("inside-solid-status " .. Path.Status.Name)
local Waypoints = Path:GetWaypoints()
print("inside-solid-waypoints " .. typeof(Waypoints) .. " " .. #Waypoints)
Block:Destroy()
