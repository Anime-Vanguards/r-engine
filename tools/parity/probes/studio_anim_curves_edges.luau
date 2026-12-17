-- What the reference leaves open about FloatCurve, RotationCurve and MarkerCurve, as Studio records it: sampling an
-- empty curve and times before the first key and past the last, a Linear rotation segment's midpoint, which key SetKeys
-- keeps of two at one time, GetKeyAtIndex out of range, the fields of GetMarkerAtIndex's table, and the messages of the
-- errors (Length writes, a marker string too long, an index out of range)
-- members: FloatCurve:GetValueAtTime, FloatCurve:SetKeys, FloatCurve:GetKeyAtIndex, FloatCurve.Length
-- members: RotationCurve:GetValueAtTime, MarkerCurve:GetMarkerAtIndex, MarkerCurve:GetMarkers
-- members: MarkerCurve:InsertMarkerAtTime, MarkerCurve:RemoveMarkerAtIndex
local Linear = Enum.KeyInterpolationMode.Linear

local Curve = Instance.new("FloatCurve")
print("float-empty " .. tostring(Curve:GetValueAtTime(1)))
Curve:SetKeys({ FloatCurveKey.new(1, 2, Linear), FloatCurveKey.new(1, 9, Linear), FloatCurveKey.new(3, 6, Linear) })
print("float-setkeys-kept " .. P.num(Curve:GetKeyAtIndex(1).Value))
print("float-before " .. tostring(Curve:GetValueAtTime(0)))
print("float-after " .. tostring(Curve:GetValueAtTime(5)))
print("float-key-0 " .. P.try(Curve.GetKeyAtIndex, Curve, 0))
print("float-key-9 " .. P.try(Curve.GetKeyAtIndex, Curve, 9))
print("float-length-write " .. P.try(function()
	(Curve :: any).Length = 1
end))
print("float-remove-0 " .. P.try(Curve.RemoveKeyAtIndex, Curve, 0))

local Rotation = Instance.new("RotationCurve")
Rotation:InsertKey(RotationCurveKey.new(0, CFrame.identity, Linear))
Rotation:InsertKey(RotationCurveKey.new(1, CFrame.Angles(0, math.pi / 2, 0), Linear))
local Mid = Rotation:GetValueAtTime(0.5)
print("rotation-linear-mid " .. string.format("%.4f %.4f", Mid.LookVector.X, Mid.LookVector.Z))
print("rotation-after " .. string.format("%.4f", Rotation:GetValueAtTime(3).LookVector.X))

local Markers = Instance.new("MarkerCurve")
Markers:InsertMarkerAtTime(0.5, "Jump")
Markers:InsertMarkerAtTime(1.5, "Land")
local Marker = Markers:GetMarkerAtIndex(2)
local Keys = {}
for Key, Value in Marker do
	table.insert(Keys, tostring(Key) .. "=" .. (if type(Value) == "number" then P.num(Value) else tostring(Value)))
end
table.sort(Keys)
print("marker-fields " .. table.concat(Keys, " "))
print("markers-first " .. P.num(#Markers:GetMarkers()))
print("marker-index-9 " .. P.try(Markers.GetMarkerAtIndex, Markers, 9))
print("marker-too-long " .. P.try(Markers.InsertMarkerAtTime, Markers, 3, string.rep("x", 65)))
print("marker-control " .. P.try(Markers.InsertMarkerAtTime, Markers, 3, "a\0b"))
print("marker-length-write " .. P.try(function()
	(Markers :: any).Length = 1
end))
print("marker-remove-0 " .. P.try(Markers.RemoveMarkerAtIndex, Markers, 0))
