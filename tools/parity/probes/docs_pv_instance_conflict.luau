-- What Roblox's reference states of the Changed events PivotTo fires for Position and Orientation
-- (expected/docs_pv_instance_conflict.txt names the page), kept apart from docs_pv_instance.luau: an older measurement
-- kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: PVInstance:PivotTo
local Watched = Instance.new("Part")
Watched.CFrame = CFrame.new()
P.sync()
local Fired = { CFrame = 0, Position = 0, Orientation = 0 }
Watched.Changed:Connect(function(Name)
	if Fired[Name] then
		Fired[Name] += 1
	end
end)
Watched:PivotTo(CFrame.new(7, 8, 9) * CFrame.Angles(0, math.pi / 2, 0))
P.sync()
-- "Changed events are not fired for Position and Orientation of BaseParts moved in this way; they are only fired for
-- CFrame"
print("changed-position " .. Fired.Position)
print("changed-orientation " .. Fired.Orientation)
