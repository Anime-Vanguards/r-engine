-- MarkerCurve as Roblox's reference states it (expected/docs_marker_curve.txt names the page): Length counts the
-- markers and refuses a write, InsertMarkerAtTime's {added, index} pair (false when it modifies the marker at that
-- time), its refusing a string over 64 characters or with a character that isn't printable, GetMarkers' count in
-- chronological order, GetMarkerAtIndex throwing out of range, and RemoveMarkerAtIndex's count (1 by default, fewer
-- when the curve has fewer markers)
-- (the index InsertMarkerAtTime returns, and a marker with a control character: docs_marker_curve_conflict.luau)
-- members: MarkerCurve.Length, MarkerCurve:GetMarkerAtIndex, MarkerCurve:GetMarkers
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

Curve:InsertMarkerAtTime(2, "Land")
Curve:InsertMarkerAtTime(0.5, "Jump")
Curve:InsertMarkerAtTime(1, "Peak")
Curve:InsertMarkerAtTime(1, "Top")
print("length-three " .. P.num(Curve.Length))
print("markers-count " .. P.num(#Curve:GetMarkers()))
print("marker-at-1 " .. typeof(Curve:GetMarkerAtIndex(1)))

-- "Must be within range or the call throws."
print("marker-at-0 " .. Outcome(Curve.GetMarkerAtIndex, Curve, 0))
print("marker-at-4 " .. Outcome(Curve.GetMarkerAtIndex, Curve, 4))

-- "The provided string cannot exceed 64 characters and must only contain printable characters."
print("insert-64 " .. Outcome(Curve.InsertMarkerAtTime, Curve, 3, string.rep("a", 64)))
print("insert-65 " .. Outcome(Curve.InsertMarkerAtTime, Curve, 4, string.rep("a", 65)))
print("length-after-refusals " .. P.num(Curve.Length))

print("length-write " .. Outcome(function()
	(Curve :: any).Length = 9
end) .. " " .. P.num(Curve.Length))

-- RemoveMarkerAtIndex: count defaults to 1; "can be less than count if the MarkerCurve was too few markers"
print("remove-default " .. P.num(Curve:RemoveMarkerAtIndex(1)) .. " " .. P.num(Curve.Length))
print("remove-past-end " .. P.num(Curve:RemoveMarkerAtIndex(2, 10)) .. " " .. P.num(Curve.Length))
print("remove-rest " .. P.num(Curve:RemoveMarkerAtIndex(1, 3)) .. " " .. P.num(Curve.Length))
