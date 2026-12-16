-- BasePart.CanQuery and spatial queries, only in the cases the docs decide: a part with CanCollide and CanQuery both
-- false is left out of GetPartBoundsInBox and Raycast, a part with CanQuery true is found, and a part with CanTouch and
-- CanCollide false (CanQuery true) is still hit. (CanQuery false with CanCollide true is left out: the page says both
-- that CanQuery needs CanCollide off to take effect and that queries never include CanQuery false parts.)
local Cases = {
	{ Name = "CanCollide false, CanQuery false", CanCollide = false, CanQuery = false, CanTouch = true },
	{ Name = "CanCollide false, CanQuery true", CanCollide = false, CanQuery = true, CanTouch = true },
	{ Name = "CanCollide true, CanQuery true", CanCollide = true, CanQuery = true, CanTouch = true },
	{ Name = "CanCollide false, CanTouch false, CanQuery true", CanCollide = false, CanQuery = true, CanTouch = false },
}
for Index, Case in Cases do
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Size = Vector3.new(2, 2, 2)
	Part.CFrame = CFrame.new(Index * 10, 800, 0)
	Part.CanCollide = Case.CanCollide
	Part.CanQuery = Case.CanQuery
	Part.CanTouch = Case.CanTouch
	Part.Parent = workspace
	Case.Part = Part
end
-- (a frame for the parts to reach the world's spatial index)
task.wait()
task.wait()

for Index, Case in Cases do
	local Overlap = OverlapParams.new()
	Overlap.FilterType = Enum.RaycastFilterType.Include
	Overlap.FilterDescendantsInstances = { Case.Part }
	local Boxed = workspace:GetPartBoundsInBox(CFrame.new(Index * 10, 800, 0), Vector3.new(1, 1, 1), Overlap)
	local Ray = RaycastParams.new()
	Ray.FilterType = Enum.RaycastFilterType.Include
	Ray.FilterDescendantsInstances = { Case.Part }
	local Hit = workspace:Raycast(Vector3.new(Index * 10, 810, 0), Vector3.new(0, -20, 0), Ray)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanQuery: "CanCollide must be disabled for CanQuery to take effect, and spatial query functions will never include parts with CanQuery of false"
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanTouch: "parts that have both CanTouch and CanCollide set to false ... can still be hit by Raycasts and OverlapParams queries"
	print(`{Case.Name}: GetPartBoundsInBox {tostring(#Boxed == 1 and Boxed[1] == Case.Part)}, Raycast {tostring(Hit ~= nil and Hit.Instance == Case.Part)}`)
end
for _, Case in Cases do
	Case.Part:Destroy()
end
