-- What Roblox's reference states of the index InsertMarkerAtTime returns, and a marker with a control character
-- (expected/docs_marker_curve_conflict.txt names the page), kept apart from docs_marker_curve.luau: an older
-- measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: MarkerCurve:InsertMarkerAtTime
local function Pair(Result)
	return tostring(Result[1]) .. " " .. P.num(Result[2])
end
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end
local Curve = Instance.new("MarkerCurve")
-- "The boolean is true if the call adds a new marker and false if it modifies an existing marker at the provided
-- time. The number is the index of the added marker."
print("insert-first " .. Pair(Curve:InsertMarkerAtTime(2, "Land")))
print("insert-before " .. Pair(Curve:InsertMarkerAtTime(0.5, "Jump")))
print("insert-between " .. Pair(Curve:InsertMarkerAtTime(1, "Peak")))
print("insert-modify " .. Pair(Curve:InsertMarkerAtTime(1, "Top")))
-- "must only contain printable characters"
print("insert-control " .. Outcome(Curve.InsertMarkerAtTime, Curve, 5, "bad\1name"))
