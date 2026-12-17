-- Path.Blocked, Path.Unblocked and Path:CheckOcclusionAsync as Roblox's reference states them (expected/docs_path_blocked.txt names the
-- page): Blocked "fires when the computed path becomes blocked", Unblocked "when a computed path that was blocked becomes unblocked",
-- each with the 1-based index of the waypoint; CheckOcclusionAsync returns the first blocked waypoint from its start, or -1
-- members: Path.Blocked, Path.Unblocked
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
local Floor = Part(Vector3.new(60, 2, 60), Vector3.new(0, Y - 1, 0))
task.wait(0.2)
local Path = PathfindingService:CreatePath()
Path:ComputeAsync(Vector3.new(-24, Y + 3, 0), Vector3.new(24, Y + 3, 0))
local Waypoints = Path:GetWaypoints()
print("status " .. Path.Status.Name)
local Blocked, Unblocked = {}, {}
Path.Blocked:Connect(function(Index)
	table.insert(Blocked, Index)
end)
Path.Unblocked:Connect(function(Index)
	table.insert(Unblocked, Index)
end)
task.wait(1)
print("untouched " .. #Blocked .. " " .. #Unblocked)
-- "or -1 if the path is not blocked"
print("occlusion-free " .. Path:CheckOcclusionAsync(1))

-- a wall across the middle waypoint
local Middle = (#Waypoints + 1) // 2
local Wall = Part(Vector3.new(2, 12, 60), Waypoints[Middle].Position + Vector3.new(0, 6, 0))
task.wait(1)
print("blocked-fired " .. tostring(#Blocked >= 1) .. " " .. #Unblocked)
-- the waypoint the wall stands on, or one beside it that the wall leaves no room at
print("blocked-index " .. tostring(Blocked[1] ~= nil and math.abs(Blocked[1] - Middle) <= 1))
-- "The 1-based index of the first blocked waypoint starting from start"
local First = Path:CheckOcclusionAsync(1)
print("occlusion-first " .. tostring(math.abs(First - Middle) <= 1))
print("occlusion-from-it " .. tostring(Path:CheckOcclusionAsync(First) == First))
print("occlusion-past-it " .. Path:CheckOcclusionAsync(#Waypoints))
-- "it returns an error if start is less than 0 or greater than the number of waypoints in the Path"
print("occlusion-below " .. tostring((pcall(Path.CheckOcclusionAsync, Path, -1))))
print("occlusion-above " .. tostring((pcall(Path.CheckOcclusionAsync, Path, #Waypoints + 1))))

Wall:Destroy()
task.wait(1)
print("unblocked-fired " .. tostring(#Unblocked >= 1))
print("unblocked-index " .. tostring(Unblocked[1] ~= nil and math.abs(Unblocked[1] - Middle) <= 1))
print("occlusion-again-free " .. Path:CheckOcclusionAsync(1))
-- "Paths may also become blocked somewhere behind the agent": a wall at the start tells the same
local Count = #Blocked
local Behind = Part(Vector3.new(2, 12, 60), Waypoints[2].Position + Vector3.new(0, 6, 0))
task.wait(1)
print("blocked-behind " .. tostring(#Blocked > Count and Blocked[#Blocked] <= 3))
Behind:Destroy()
Floor:Destroy()
