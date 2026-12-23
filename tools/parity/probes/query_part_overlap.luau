-- How far two parts must overlap for GetPartsInPart to find one from the other, by their shapes: the height of a part's centre over a
-- floor's top where the floor is found no more, searched by halving (src/world/query.rs overlaps_part)
P.sync()
workspace.Gravity = 0
local Floor = Instance.new("Part")
Floor.Anchored = true
Floor.Size = Vector3.new(20, 2, 20)
Floor.CFrame = CFrame.new(0, -1, 0)
Floor.Parent = workspace
local function Edge(Made, Turn, Asks)
	local function Found(Height)
		Made.CFrame = CFrame.new(0, Height, 0) * Turn
		if Asks then
			return #workspace:GetPartsInPart(Floor) > 0
		end
		return #workspace:GetPartsInPart(Made) > 0
	end
	local Low, High = 0, Made.Size.Magnitude
	if not Found(Low) then
		return "never"
	elseif Found(High) then
		return "always"
	end
	for _ = 1, 30 do
		local Middle = (Low + High) / 2
		if Found(Middle) then
			Low = Middle
		else
			High = Middle
		end
	end
	return string.format("%.5f", High)
end
local function Shaped(Shape, Size)
	local Made = Instance.new("Part")
	Made.Shape = Shape
	Made.Anchored = true
	Made.CanTouch = false
	Made.Size = Size
	Made.Parent = workspace
	return Made
end
local Turns = {
	{ "flat", CFrame.identity },
	{ "tilted 0.05", CFrame.Angles(0, 0, 0.05) },
	{ "tilted 0.5", CFrame.Angles(0, 0, 0.5) },
	{ "tilted 1", CFrame.Angles(0, 0, 1) },
	{ "rolled 0.4", CFrame.Angles(0.4, 0, 0) },
	{ "turned three ways", CFrame.Angles(0.4, 0.3, 0.5) },
}
for _, Shape in { Enum.PartType.Block, Enum.PartType.Cylinder, Enum.PartType.Ball, Enum.PartType.Wedge, Enum.PartType.CornerWedge } do
	for _, Size in { Vector3.new(2, 2, 2), Vector3.new(1, 4, 4), Vector3.new(0.5, 0.5, 0.5), Vector3.new(6, 1, 1) } do
		local Made = Shaped(Shape, Size)
		for _, Turn in Turns do
			print(Shape.Name .. " " .. tostring(Size) .. " " .. Turn[1] .. ": " .. Edge(Made, Turn[2]) .. ", from the floor " .. Edge(Made, Turn[2], true))
		end
		Made:Destroy()
	end
end
-- two of the same shape, one over the other
Floor.Parent = nil
for _, Shape in { Enum.PartType.Block, Enum.PartType.Cylinder, Enum.PartType.Ball } do
	for _, Turn in Turns do
		local Under, Over = Shaped(Shape, Vector3.new(2, 2, 2)), Shaped(Shape, Vector3.new(2, 2, 2))
		Under.CFrame = CFrame.Angles(0, 0, 0.3)
		print("two of " .. Shape.Name .. " " .. Turn[1] .. ": " .. Edge(Over, Turn[2]))
		Under:Destroy()
		Over:Destroy()
	end
end
