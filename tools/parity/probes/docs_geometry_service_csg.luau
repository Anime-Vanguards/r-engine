-- GeometryService's solid modelling as Roblox's reference states it (expected/docs_geometry_service_csg.txt names the pages): the
-- methods return an array, and "the returned parts have no set Parent"; "The input parts do not need to be parented to the scene";
-- with SplitApart "Default is true (split)", "each distinct body will be returned in its own PartOperation"; "All the returned parts
-- are in the coordinate space of the main part, so their PVInstance.Origin positions are the same as the main part's"; and the
-- main part's Color, Transparency, CanCollide and Anchored are "applied to the resulting PartOperations"
-- not counted (GeometryService's methods are not in the documented members' list): GeometryService:UnionAsync
local Geometry = game:GetService("GeometryService")
local function Make(Position, Color)
	local Part = Instance.new("Part")
	Part.Size = Vector3.new(2, 2, 2)
	Part.Position = Position
	Part.Color = Color
	return Part
end
local Main = Make(Vector3.new(0, 300, 0), Color3.new(1, 0, 0))
Main.Transparency = 0.5
Main.CanCollide = false
Main.Anchored = true
local Apart = Make(Vector3.new(10, 300, 0), Color3.new(0, 0, 1))
local Overlapping = Make(Vector3.new(1, 300, 0), Color3.new(0, 0, 1))
local function Results(Label, Ok, List)
	if not Ok or type(List) ~= "table" then
		print(Label .. " error")
		return {}
	end
	local Parents = 0
	for _, Part in List do
		Parents += if Part.Parent == nil then 0 else 1
	end
	print(Label .. " " .. #List .. " parts, parented " .. Parents)
	return List
end
local Split = Results("split-default", pcall(Geometry.UnionAsync, Geometry, Main, { Apart }))
Results("split-off", pcall(Geometry.UnionAsync, Geometry, Main, { Apart }, { SplitApart = false }))
local One = Results("one-body", pcall(Geometry.UnionAsync, Geometry, Main, { Overlapping }))
for Index, Part in One do
	print("origin-" .. Index .. " " .. tostring((Part:GetPivot().Position - Main:GetPivot().Position).Magnitude < 1e-4))
	print("carried-" .. Index .. " " .. P.nums(Part.Color.R, Part.Color.G, Part.Color.B, Part.Transparency) .. " " .. tostring(Part.CanCollide) .. " " .. tostring(Part.Anchored))
end
print("split-origins " .. tostring(#Split == 2 and (Split[1]:GetPivot().Position - Main:GetPivot().Position).Magnitude < 1e-4 and (Split[2]:GetPivot().Position - Main:GetPivot().Position).Magnitude < 1e-4))
