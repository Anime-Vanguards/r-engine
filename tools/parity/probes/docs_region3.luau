-- Region3 as Roblox's reference states it: the constructor's zero defaults, CFrame at (min + max) / 2 with no
-- rotation, Size as max - min (negative when the bounds are swapped), and ExpandToGrid flooring the lower bounds and
-- ceiling the upper bounds to multiples of the resolution
-- members: Region3.new, Region3.CFrame, Region3.Size, Region3:ExpandToGrid
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end
local function Describe(Region)
	return "size " .. Show(Region.Size) .. " center " .. Show(Region.CFrame.Position)
end

-- min and max default to Vector3.zero
print("new-defaults " .. Describe(Region3.new()))
local Region = Region3.new(Vector3.new(0, 0, 0), Vector3.new(4, 6, 8))
print("new " .. Describe(Region))
print("new-offset " .. Describe(Region3.new(Vector3.new(-2, 1, 3), Vector3.new(4, 5, 11))))
-- "the rotation component of the returned CFrame is always the identity"
print("cframe-type " .. typeof(Region.CFrame))
print("cframe-rotation-identity " .. tostring(Region.CFrame.Rotation == CFrame.identity))
-- "by switching them, the polarity of the size components will switch"
local Swapped = Region3.new(Vector3.new(4, 6, 8), Vector3.new(0, 0, 0))
print("new-swapped " .. Describe(Swapped))
print("swapped-rotation-identity " .. tostring(Swapped.CFrame.Rotation == CFrame.identity))
-- "minimum bounds are floored and maximum bounds are ceiled to the nearest multiple of resolution"
local Expanded = Region3.new(Vector3.new(1, 1, 1), Vector3.new(5, 6, 7)):ExpandToGrid(4)
print("expand " .. Describe(Expanded))
print("expand-type " .. typeof(Expanded))
print("expand-negative " .. Describe(Region3.new(Vector3.new(-3, -5, 1), Vector3.new(6, 3, 9)):ExpandToGrid(4)))
print("expand-aligned " .. Describe(Region3.new(Vector3.new(-4, 0, 4), Vector3.new(4, 8, 12)):ExpandToGrid(4)))
print("expand-2 " .. Describe(Region3.new(Vector3.new(0.5, 1.5, -0.5), Vector3.new(2.5, 3.5, 1.5)):ExpandToGrid(2)))
-- "The resulting volume may be equal to or greater than the original volume, but never smaller"
local Original = Region3.new(Vector3.new(1, 1, 1), Vector3.new(5, 6, 7))
local Grown = Original:ExpandToGrid(4)
print("expand-not-smaller " .. tostring(Grown.Size.X * Grown.Size.Y * Grown.Size.Z >= Original.Size.X * Original.Size.Y * Original.Size.Z))
print("expand-leaves-original " .. Describe(Original))
