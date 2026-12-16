-- Region3int16 as Roblox's reference states it: the constructor's zero defaults, Min and Max as passed, the page's
-- example of size and center from Min and Max, and its conversion to a Region3
-- members: Region3int16.new, Region3int16.Min, Region3int16.Max
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

-- min and max default to Vector3int16.new(0, 0, 0)
local Empty = Region3int16.new()
print("new-defaults " .. Show(Empty.Min) .. " " .. Show(Empty.Max))
-- the page's example: Region3int16.new(Vector3int16.new(0, 0, -3), Vector3int16.new(4, 4, 4))
local Region = Region3int16.new(Vector3int16.new(0, 0, -3), Vector3int16.new(4, 4, 4))
print("min " .. Show(Region.Min))
print("max " .. Show(Region.Max))
print("min-type " .. typeof(Region.Min) .. " max-type " .. typeof(Region.Max))
-- "local size = region.Max - region.Min"
print("size " .. Show(Region.Max - Region.Min))
-- the bounds "as passed": no reordering is described
local Swapped = Region3int16.new(Vector3int16.new(4, 4, 4), Vector3int16.new(0, 0, -3))
print("swapped " .. Show(Swapped.Min) .. " " .. Show(Swapped.Max))
local Negative = Region3int16.new(Vector3int16.new(-100, -200, -300), Vector3int16.new(-1, -2, -3))
print("negative " .. Show(Negative.Min) .. " " .. Show(Negative.Max))
-- the page's Region3int16toRegion3
local function Region3int16toRegion3(region16)
	return Region3.new(
		Vector3.new(region16.Min.X, region16.Min.Y, region16.Min.Z),
		Vector3.new(region16.Max.X, region16.Max.Y, region16.Max.Z)
	)
end
local Converted = Region3int16toRegion3(Region)
print("to-region3 size " .. Show(Converted.Size) .. " center " .. Show(Converted.CFrame.Position))
