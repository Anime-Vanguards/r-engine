-- MarkerCurve as Roblox's reference states it (expected/docs_marker_curve.txt names the page): Length counts the
-- markers and refuses a write, InsertMarkerAtTime's {added, index} pair (false when it modifies the marker at that
-- time), its refusing a string over 64 characters or with a character that isn't printable, GetMarkers' count in
-- chronological order, GetMarkerAtIndex throwing out of range, and RemoveMarkerAtIndex's count (1 by default, fewer
-- when the curve has fewer markers)
-- members: MarkerCurve.Length, MarkerCurve:GetMarkerAtIndex, MarkerCurve:GetMarkers, MarkerCurve:InsertMarkerAtTime
-- members: MarkerCurve:RemoveMarkerAtIndex
local function Pair(Result)
	return tostring(Result[1]) .. " " .. P.num(Result[2])
end
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end

local Curve = Instance.new("MarkerCurve")
print("length-new " .. P.num(Curve.Length))
print("markers-new " .. P.num(#Curve:GetMarkers()))

-- "The boolean is true if the call adds a new marker and false if it modifies an existing marker at the provided
-- time. The number is the index of the added marker."
print("insert-first " .. Pair(Curve:InsertMarkerAtTime(2, "Land")))
print("insert-before " .. Pair(Curve:InsertMarkerAtTime(0.5, "Jump")))
print("insert-between " .. Pair(Curve:InsertMarkerAtTime(1, "Peak")))
print("insert-modify " .. Pair(Curve:InsertMarkerAtTime(1, "Top")))
print("length-three " .. P.num(Curve.Length))
print("markers-count " .. P.num(#Curve:GetMarkers()))
print("marker-at-1 " .. typeof(Curve:GetMarkerAtIndex(1)))

-- "Must be within range or the call throws."
print("marker-at-0 " .. Outcome(Curve.GetMarkerAtIndex, Curve, 0))
print("marker-at-4 " .. Outcome(Curve.GetMarkerAtIndex, Curve, 4))

-- "The provided string cannot exceed 64 characters and must only contain printable characters."
print("insert-64 " .. Outcome(Curve.InsertMarkerAtTime, Curve, 3, string.rep("a", 64)))
print("insert-65 " .. Outcome(Curve.InsertMarkerAtTime, Curve, 4, string.rep("a", 65)))
print("insert-control " .. Outcome(Curve.InsertMarkerAtTime, Curve, 5, "bad\1name"))
print("length-after-refusals " .. P.num(Curve.Length))

print("length-write " .. Outcome(function()
	(Curve :: any).Length = 9
end) .. " " .. P.num(Curve.Length))

-- RemoveMarkerAtIndex: count defaults to 1; "can be less than count if the MarkerCurve was too few markers"
print("remove-default " .. P.num(Curve:RemoveMarkerAtIndex(1)) .. " " .. P.num(Curve.Length))
print("remove-past-end " .. P.num(Curve:RemoveMarkerAtIndex(2, 10)) .. " " .. P.num(Curve.Length))
print("remove-rest " .. P.num(Curve:RemoveMarkerAtIndex(1, 3)) .. " " .. P.num(Curve.Length))
