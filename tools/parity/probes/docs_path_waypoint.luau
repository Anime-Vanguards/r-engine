-- PathWaypoint and Path2DControlPoint as Roblox's reference states them: PathWaypoint.new's defaults (Vector3.zero,
-- Walk, an empty label) and members as given, and Path2DControlPoint's empty, position-only and full constructors
-- (tangents at the default UDim2 value when only a position is given)
-- members: PathWaypoint.new, PathWaypoint.Position, PathWaypoint.Action, PathWaypoint.Label
-- members: Path2DControlPoint.new, Path2DControlPoint.Position, Path2DControlPoint.LeftTangent, Path2DControlPoint.RightTangent
local function ShowV3(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end
local function ShowU2(Value)
	return P.nums(Value.X.Scale, Value.X.Offset, Value.Y.Scale, Value.Y.Offset)
end
local function Waypoint(Point)
	return ShowV3(Point.Position) .. " " .. Point.Action.Name .. " [" .. Point.Label .. "]"
end

-- position Vector3.zero, action Enum.PathWaypointAction.Walk, label ""
print("waypoint-defaults " .. Waypoint(PathWaypoint.new()))
print("waypoint-position " .. Waypoint(PathWaypoint.new(Vector3.new(1, 2, 3))))
print("waypoint-action " .. Waypoint(PathWaypoint.new(Vector3.new(4, 5, 6), Enum.PathWaypointAction.Jump)))
print("waypoint-all " .. Waypoint(PathWaypoint.new(Vector3.new(-1, 0, 8), Enum.PathWaypointAction.Custom, "Ladder")))
print("waypoint-types " .. typeof(PathWaypoint.new()) .. " " .. typeof(PathWaypoint.new().Position) .. " " .. type(PathWaypoint.new().Label))

-- "Returns an empty Path2DControlPoint"
local Empty = Path2DControlPoint.new()
print("control-empty " .. ShowU2(Empty.Position) .. " | " .. ShowU2(Empty.LeftTangent) .. " | " .. ShowU2(Empty.RightTangent))
-- "This constructor will set the tangents to default UDim2 values"
local Positioned = Path2DControlPoint.new(UDim2.new(0.5, 10, 0.25, 20))
print("control-position " .. ShowU2(Positioned.Position) .. " | " .. ShowU2(Positioned.LeftTangent) .. " | " .. ShowU2(Positioned.RightTangent))
local Full = Path2DControlPoint.new(UDim2.new(0.5, 10, 0.25, 20), UDim2.fromOffset(-30, 0), UDim2.fromOffset(30, 5))
print("control-full " .. ShowU2(Full.Position) .. " | " .. ShowU2(Full.LeftTangent) .. " | " .. ShowU2(Full.RightTangent))
print("control-types " .. typeof(Full) .. " " .. typeof(Full.Position) .. " " .. typeof(Full.LeftTangent) .. " " .. typeof(Full.RightTangent))
