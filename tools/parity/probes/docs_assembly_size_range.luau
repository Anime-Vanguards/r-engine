-- BasePart.Size's documented range: each dimension as low as 0.001 and as high as 2048. A fresh part, unparented.
local function Set(Part, Size)
	pcall(function()
		Part.Size = Size
	end)
	local Got = Part.Size
	return Got
end
local function Within(Got)
	return Got.X >= 0.001 and Got.Y >= 0.001 and Got.Z >= 0.001 and Got.X <= 2048 and Got.Y <= 2048 and Got.Z <= 2048
end
local Part = Instance.new("Part")
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#Size: "The individual dimensions (length, height, width) can be as low as 0.001 and as high as 2048."
print("in range after 0:", Within(Set(Part, Vector3.new(0, 0, 0))))
print("in range after -4:", Within(Set(Part, Vector3.new(-4, -4, -4))))
print("in range after 5000:", Within(Set(Part, Vector3.new(5000, 5000, 5000))))
local Got = Set(Part, Vector3.new(2048, 0.5, 7))
print("after 2048 0.5 7:", P.f32s(Got.X, Got.Y, Got.Z))
Part:Destroy()
