-- The datatype errors Roblox's reference says are raised without quoting them (or whose limits it states without
-- saying whether a value outside them errors), for a Studio recording: Shuffle on a table with a hole, TweenInfo.new
-- with Bezier or Spring and a write to a TweenInfo, Content.fromAssetId with a non-finite ID and fromObject with nil,
-- InstanceHandle.new with a string and Wait with a bad timeout, writes to a frozen SharedTable, unsupported SharedTable
-- keys and values and increment of a missing key, RightTangent on a linear FloatCurveKey, OverlapParams.Tolerance past
-- its clamp, RaycastParams.Margin and SizeGradient below their minimums, a read-only BundleTypes table and a Limit
-- outside the accepted values. Each line is pcall's outcome (P.try).
-- members: Random:Shuffle, TweenInfo.new, TweenInfo.Time, Content.fromAssetId, Content.fromObject, InstanceHandle.new
-- members: InstanceHandle:Wait, SharedTable.new, SharedTable.increment, SharedTable.clear, FloatCurveKey.RightTangent
-- members: OverlapParams.Tolerance, RaycastParams.Margin, RaycastParams.SizeGradient, CatalogSearchParams.BundleTypes
-- members: CatalogSearchParams.Limit
local Holed = { 1, 2, nil, 4 }
print("shuffle-hole " .. P.try(function()
	Random.new(1):Shuffle(Holed)
end))
print("tween-info-bezier " .. P.try(TweenInfo.new, 1, Enum.EasingStyle.Bezier))
print("tween-info-spring " .. P.try(TweenInfo.new, 1, Enum.EasingStyle.Spring))
local Info = TweenInfo.new()
print("tween-info-write " .. P.try(function()
	(Info :: any).Time = 2
end))
print("content-asset-id-huge " .. P.try(Content.fromAssetId, math.huge))
print("content-asset-id-nan " .. P.try(Content.fromAssetId, 0 / 0))
print("content-object-nil " .. P.try(Content.fromObject, nil))
print("handle-new-string " .. P.try(InstanceHandle.new, "x"))
local Handle = InstanceHandle.new(Instance.new("Part"))
print("handle-wait-zero " .. P.try(function()
	return Handle:Wait(0)
end))
print("handle-wait-negative " .. P.try(function()
	return Handle:Wait(-1)
end))
print("handle-wait-string " .. P.try(function()
	return Handle:Wait("x")
end))
local Frozen = SharedTable.cloneAndFreeze(SharedTable.new({ n = 1 }))
print("shared-frozen-write " .. P.try(function()
	Frozen.n = 2
end))
print("shared-frozen-increment " .. P.try(SharedTable.increment, Frozen, "n", 1))
print("shared-frozen-clear " .. P.try(SharedTable.clear, Frozen))
print("shared-bad-key " .. P.try(SharedTable.new, { [true] = 1 }))
print("shared-bad-value " .. P.try(SharedTable.new, { f = print }))
print("shared-increment-missing " .. P.try(SharedTable.increment, SharedTable.new(), "x", 1))
local Linear = FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Linear)
print("float-key-right-tangent-linear " .. P.try(function()
	Linear.RightTangent = 1
end))
local Overlap = OverlapParams.new()
print("overlap-tolerance-1 " .. P.try(function()
	Overlap.Tolerance = 1
	return Overlap.Tolerance
end))
local Raycast = RaycastParams.new()
print("raycast-margin-negative " .. P.try(function()
	Raycast.Margin = -1
	return Raycast.Margin
end))
print("raycast-size-gradient-below-minus-one " .. P.try(function()
	Raycast.SizeGradient = -2
	return Raycast.SizeGradient
end))
local Catalog = CatalogSearchParams.new()
Catalog.BundleTypes = { Enum.BundleType.Animations }
print("catalog-bundle-types-insert " .. P.try(table.insert, Catalog.BundleTypes, Enum.BundleType.BodyParts))
print("catalog-limit-25 " .. P.try(function()
	Catalog.Limit = 25
	return Catalog.Limit
end))
