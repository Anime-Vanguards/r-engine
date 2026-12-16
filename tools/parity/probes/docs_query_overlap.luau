-- GetPartBoundsInBox, GetPartBoundsInRadius and GetPartsInPart (https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInBox):
-- what each returns on a hit and a miss, MaxParts capping the count, the bounds queries matching a ball's bounding box where
-- GetPartsInPart checks its exact volume, and Tolerance clamped to 0.05 studs. Anchored parts; the scene is 256 studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryOverlap"
Root.Parent = workspace
local function Make(Name, Position, Size)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Size
	Made.Position = Position
	Made.Parent = Root
	return Made
end
local function Names(List)
	local Out = {}
	for _, Part in List do
		table.insert(Out, Part.Name)
	end
	table.sort(Out)
	return "[" .. table.concat(Out, " ") .. "]"
end
local function Has(List, Wanted)
	for _, Part in List do
		if Part == Wanted then
			return true
		end
	end
	return false
end
-- three blocks in a row
Make("A", Vector3.new(256, 32, 256), Vector3.new(4, 4, 4))
Make("B", Vector3.new(264, 32, 256), Vector3.new(4, 4, 4))
Make("C", Vector3.new(272, 32, 256), Vector3.new(4, 4, 4))
-- a ball of radius 2: its bounding box reaches (258, 34, 322), its surface only 2 studs from its centre
local Ball = Make("Ball", Vector3.new(256, 32, 320), Vector3.new(4, 4, 4))
Ball.Shape = Enum.PartType.Ball
-- query parts (CanQuery off, so no query returns them): one in the ball's bounding-box corner, clear of the ball itself
-- (its nearest point is 2.6 studs from the centre), and one at the centre
local function Query(Name, Position)
	local Made = Make(Name, Position, Vector3.new(0.5, 0.5, 0.5))
	Made.CanCollide = false
	Made.CanQuery = false
	return Made
end
local CornerQuery = Query("CornerQuery", Vector3.new(257.75, 33.75, 321.75))
local CentreQuery = Query("CentreQuery", Vector3.new(256, 32, 320))
-- a block whose +X face is at x = 258, for Tolerance
Make("D", Vector3.new(256, 32, 384), Vector3.new(4, 4, 4))

local Row = workspace:GetPartBoundsInBox(CFrame.new(264, 32, 256), Vector3.new(24, 4, 4))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInBox: "returns an array of parts whose bounding boxes overlap a box"
print("box row type", typeof(Row))
print("box row", Names(Row))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInBox: "An array of BaseParts which matched the spatial query."
print("box miss", Names(workspace:GetPartBoundsInBox(CFrame.new(264, 32, 192), Vector3.new(4, 4, 4))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInRadius: "returns an array of parts whose bounding boxes overlap a sphere"
print("radius B", Names(workspace:GetPartBoundsInRadius(Vector3.new(264, 32, 256), 1)))
print("radius miss", Names(workspace:GetPartBoundsInRadius(Vector3.new(264, 32, 192), 1)))
local Capped = OverlapParams.new()
Capped.MaxParts = 2
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#MaxParts: "The maximum amount of parts to be returned by the query."
print("box row MaxParts 2", #workspace:GetPartBoundsInBox(CFrame.new(264, 32, 256), Vector3.new(24, 4, 4), Capped))
Capped.MaxParts = 1
print("box row MaxParts 1", #workspace:GetPartBoundsInBox(CFrame.new(264, 32, 256), Vector3.new(24, 4, 4), Capped))
Capped.MaxParts = 0
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#MaxParts: "The default value of zero (0) represents no limit."
print("box row MaxParts 0", #workspace:GetPartBoundsInBox(CFrame.new(264, 32, 256), Vector3.new(24, 4, 4), Capped))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInRadius: "this spatial query method efficiently considers the volume of parts' bounding boxes rather than their actual occupied volume"
print("radius in ball corner", Has(workspace:GetPartBoundsInRadius(Vector3.new(257.75, 33.75, 321.75), 0.25), Ball))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartBoundsInBox: "this spatial query method efficiently considers the volume of parts' bounding boxes rather than their actual occupied volume"
print("box in ball corner", Has(workspace:GetPartBoundsInBox(CFrame.new(257.75, 33.75, 321.75), Vector3.new(0.5, 0.5, 0.5)), Ball))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartsInPart: "this spatial query method considers the exact volume occupied by the given part using a full geometric collision check"
print("part in ball corner", Has(workspace:GetPartsInPart(CornerQuery), Ball))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#GetPartsInPart: "returns an array of parts whose occupied space is shared with the given part"
print("part at ball centre", Has(workspace:GetPartsInPart(CentreQuery), Ball))

-- a Tolerance of 1 clamped to 0.05 leaves a query box 1 stud clear of D still clear of it (printed as "error" if setting
-- it throws)
local Ok, Found = pcall(function()
	local Tolerant = OverlapParams.new()
	Tolerant.Tolerance = 1
	return Names(workspace:GetPartBoundsInBox(CFrame.new(259.25, 32, 384), Vector3.new(0.5, 0.5, 0.5), Tolerant))
end)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#Tolerance: "Slightly increases the volume of the boundary-querying operation, clamped between 0 and 0.05 studs."
print("box 1 stud from D, Tolerance 1", if Ok then Found else "error")
Root:Destroy()
