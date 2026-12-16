-- CanQuery and RespectCanCollide in spatial queries (https://create.roblox.com/docs/reference/engine/classes/BasePart#CanQuery,
-- https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#RespectCanCollide): a part with CanCollide and
-- CanQuery off is never returned by Raycast, Blockcast, Spherecast, GetPartBoundsInBox, GetPartBoundsInRadius or
-- GetPartsInPart; with CanCollide off and CanQuery on it is returned unless RespectCanCollide is set. Anchored boxes stacked
-- under downward casts. The scene is 256 studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryCanQuery"
Root.Parent = workspace
local function Box(Name, Position, Size)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Size
	Made.Position = Position
	Made.Parent = Root
	return Made
end
-- column 1: Hidden (CanCollide off, CanQuery off) over Floor1
local Hidden = Box("Hidden", Vector3.new(256, 40, 256), Vector3.new(8, 2, 8))
Hidden.CanCollide = false
Hidden.CanQuery = false
Box("Floor1", Vector3.new(256, 30, 256), Vector3.new(8, 2, 8))
-- column 2: Ghost (CanCollide off, CanQuery on) over Floor2
local Ghost = Box("Ghost", Vector3.new(256, 40, 288), Vector3.new(8, 2, 8))
Ghost.CanCollide = false
Box("Floor2", Vector3.new(256, 30, 288), Vector3.new(8, 2, 8))
-- query parts that overlap Hidden and Ghost (CanQuery off themselves, so no query returns them)
local function Query(Name, Position)
	local Made = Box(Name, Position, Vector3.new(2, 2, 2))
	Made.CanCollide = false
	Made.CanQuery = false
	return Made
end
local QueryHidden = Query("QueryHidden", Vector3.new(256, 40, 256))
local QueryGhost = Query("QueryGhost", Vector3.new(256, 40, 288))

local function Name(Result)
	return if Result then Result.Instance.Name else "nil"
end
local function Names(List)
	local Out = {}
	for _, Part in List do
		table.insert(Out, Part.Name)
	end
	table.sort(Out)
	return "[" .. table.concat(Out, " ") .. "]"
end
local Respect = RaycastParams.new()
Respect.RespectCanCollide = true
local RespectOverlap = OverlapParams.new()
RespectOverlap.RespectCanCollide = true

-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanQuery: "spatial query functions will never include parts with CanQuery of false"
print("raycast through Hidden", Name(workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, -64, 0))))
print("blockcast through Hidden", Name(workspace:Blockcast(CFrame.new(256, 64, 256), Vector3.new(2, 2, 2), Vector3.new(0, -64, 0))))
print("spherecast through Hidden", Name(workspace:Spherecast(Vector3.new(256, 64, 256), 1, Vector3.new(0, -64, 0))))
print("box over Hidden", Names(workspace:GetPartBoundsInBox(CFrame.new(256, 40, 256), Vector3.new(2, 2, 2))))
print("radius over Hidden", Names(workspace:GetPartBoundsInRadius(Vector3.new(256, 40, 256), 1)))
print("part over Hidden", Names(workspace:GetPartsInPart(QueryHidden)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanQuery: "This property determines whether the part is considered during spatial query operations"
print("raycast onto Ghost", Name(workspace:Raycast(Vector3.new(256, 64, 288), Vector3.new(0, -64, 0))))
print("box over Ghost", Names(workspace:GetPartBoundsInBox(CFrame.new(256, 40, 288), Vector3.new(2, 2, 2))))
print("part over Ghost", Names(workspace:GetPartsInPart(QueryGhost)))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#RespectCanCollide: "makes the raycast operation use an intersected part's CanCollide value in favor of its CanQuery value"
print("raycast RespectCanCollide past Ghost", Name(workspace:Raycast(Vector3.new(256, 64, 288), Vector3.new(0, -64, 0), Respect)))
print("raycast RespectCanCollide onto Floor2", Name(workspace:Raycast(Vector3.new(256, 34, 288), Vector3.new(0, -16, 0), Respect)))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#RespectCanCollide: "makes the boundary-querying operation use an intersected part's CanCollide value in favor of its CanQuery value"
print("box RespectCanCollide over Ghost", Names(workspace:GetPartBoundsInBox(CFrame.new(256, 40, 288), Vector3.new(2, 2, 2), RespectOverlap)))
print("box RespectCanCollide over Floor2", Names(workspace:GetPartBoundsInBox(CFrame.new(256, 30, 288), Vector3.new(2, 2, 2), RespectOverlap)))
Root:Destroy()
