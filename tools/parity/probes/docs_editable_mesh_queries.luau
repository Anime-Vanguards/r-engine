-- EditableMesh's spatial queries and limits as Roblox's reference states them (expected/docs_editable_mesh_queries.txt names
-- the page): GetCenter and GetSize of the bounding box, FindClosestVertex, FindVerticesWithinSphere, RaycastLocal and
-- FindClosestPointOnSurface (the hit face and point, and barycentric weights over the 3 returned vertices that rebuild the
-- point, on a triangle and on a quad), MergeVertices joining touching vertices while keeping their attribute IDs, and the
-- 60,000-vertex and 20,000-triangle limits (a quad counting as 2 triangles). IDs print as the names the probe gave them.
-- members: EditableMesh:GetCenter, EditableMesh:GetSize, EditableMesh:FindClosestVertex, EditableMesh:FindVerticesWithinSphere
-- members: EditableMesh:RaycastLocal, EditableMesh:FindClosestPointOnSurface, EditableMesh:MergeVertices
local AssetService = game:GetService("AssetService")

local Names = {}
local function name(Id, Name)
	Names[Id] = Name
	return Id
end
local function show(Id)
	return Names[Id] or (if Id == nil then "nil" else "?")
end
local function set(List)
	local Out, Seen = {}, {}
	for _, Id in List do
		local Name = show(Id)
		if not Seen[Name] then
			Seen[Name] = true
			table.insert(Out, Name)
		end
	end
	table.sort(Out)
	return table.concat(Out, " ")
end
local function v3(Value)
	return P.f32s(Value.X, Value.Y, Value.Z)
end
-- rounded to 5 places, a negative zero (which the reference doesn't decide) as 0
local function r(Number)
	local Text = string.format("%.5f", Number)
	return if Text == "-0.00000" then "0.00000" else Text
end
local function r3(Value)
	return r(Value.X) .. " " .. r(Value.Y) .. " " .. r(Value.Z)
end
local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local function mesh(Positions, Prefix)
	local Mesh = AssetService:CreateEditableMesh()
	local V = {}
	for Index, Position in Positions do
		V[Index] = name(Mesh:AddVertex(Position), Prefix .. Index)
	end
	return Mesh, V
end
-- a hit as `<face> <point> | weights sum <s> | rebuilt <point> | <the 3 vertices>`: the weights apply to the returned
-- vertices, so their weighted positions give the point
local function hit(Mesh, Face, Point, Weights, V1, V2, V3)
	local Ids = { V1, V2, V3 }
	local Rebuilt = Vector3.zero
	for Index, Weight in { Weights.X, Weights.Y, Weights.Z } do
		Rebuilt += Mesh:GetPosition(Ids[Index]) * Weight
	end
	return show(Face) .. " " .. r3(Point) .. " | weights sum " .. string.format("%.5f", Weights.X + Weights.Y + Weights.Z) .. " | rebuilt " .. r3(Rebuilt) .. " | " .. set(Ids)
end

-- the bounding box of (0, 0, 0), (2, 0, 0), (0, 4, 6): centre (1, 2, 3), size (2, 4, 6)
local Box, BV = mesh({ Vector3.new(0, 0, 0), Vector3.new(2, 0, 0), Vector3.new(0, 4, 6) }, "b")
Box:AddTriangle(BV[1], BV[2], BV[3])
check("center", function()
	return v3(Box:GetCenter())
end)
check("size", function()
	return v3(Box:GetSize())
end)
Box:Destroy()

-- FindClosestVertex: "Finds the closest vertex to a specific point in space"; FindVerticesWithinSphere: "all vertices within a specific sphere"
local Far, FV = mesh({ Vector3.new(0, 0, 0), Vector3.new(10, 0, 0), Vector3.new(0, 10, 0) }, "p")
Far:AddTriangle(FV[1], FV[2], FV[3])
check("closest-vertex", function()
	return show(Far:FindClosestVertex(Vector3.new(9, 1, 0)))
end)
check("closest-vertex-origin", function()
	return show(Far:FindClosestVertex(Vector3.new(-1, -1, 2)))
end)
check("within-sphere-small", function()
	return set(Far:FindVerticesWithinSphere(Vector3.new(0, 0, 0), 1))
end)
check("within-sphere-large", function()
	return set(Far:FindVerticesWithinSphere(Vector3.new(0, 0, 0), 20))
end)
check("within-sphere-none", function()
	return #Far:FindVerticesWithinSphere(Vector3.new(5, 5, 5), 1)
end)
Far:Destroy()

-- RaycastLocal returns "the face ID, point of intersection, barycentric coordinates, and the 3 vertex IDs that the
-- barycentric coordinates correspond to"; FindClosestPointOnSurface the same for the closest point
local Tri, TV = mesh({ Vector3.new(0, 0, 0), Vector3.new(2, 0, 0), Vector3.new(0, 2, 0) }, "t")
local TriFace = name(Tri:AddTriangle(TV[1], TV[2], TV[3]), "ft")
check("raycast-triangle", function()
	return hit(Tri, Tri:RaycastLocal(Vector3.new(0.5, 0.5, 5), Vector3.new(0, 0, -10)))
end)
check("closest-point-triangle", function()
	return hit(Tri, Tri:FindClosestPointOnSurface(Vector3.new(0.5, 0.5, 3)))
end)
Tri:Destroy()
-- on a quad, "the coordinate and the returned vertex IDs refer to 3 of the quad's 4 vertices forming the corners of the
-- sub-triangle that was hit"
local Quad, QV = mesh({ Vector3.new(0, 0, 0), Vector3.new(2, 0, 0), Vector3.new(2, 2, 0), Vector3.new(0, 2, 0) }, "q")
name(Quad:AddFace(QV[1], QV[2], QV[3], QV[4]), "fq")
check("raycast-quad", function()
	local Face, Point, Weights, V1, V2, V3 = Quad:RaycastLocal(Vector3.new(1.5, 0.5, 5), Vector3.new(0, 0, -10))
	local Line = hit(Quad, Face, Point, Weights, V1, V2, V3)
	local Distinct = #string.split(set({ V1, V2, V3 }), " ")
	return string.gsub(Line, " | [^|]*$", "") .. " | " .. Distinct .. " distinct quad vertices"
end)
check("closest-point-quad", function()
	local Face, Point, Weights, V1, V2, V3 = Quad:FindClosestPointOnSurface(Vector3.new(0.5, 1.5, 2))
	local Line = hit(Quad, Face, Point, Weights, V1, V2, V3)
	local Distinct = #string.split(set({ V1, V2, V3 }), " ")
	return string.gsub(Line, " | [^|]*$", "") .. " | " .. Distinct .. " distinct quad vertices"
end)
Quad:Destroy()

-- MergeVertices: "Merges vertices that touch together, to use a single vertex ID but keep the other original attribute IDs"
-- two triangles of six vertices, two pairs at the same positions: four vertices after, the six UVs kept
local Split, SV = mesh({ Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(0, 1, 0), Vector3.new(1, 0, 0), Vector3.new(1, 1, 0), Vector3.new(0, 1, 0) }, "m")
Split:AddTriangle(SV[1], SV[2], SV[3])
Split:AddTriangle(SV[4], SV[5], SV[6])
check("merge-before", function()
	return #Split:GetVertices() .. " vertices " .. #Split:GetUVs() .. " uvs"
end)
check("merge-map-type", function()
	return typeof(Split:MergeVertices(0.001))
end)
-- (merged vertices "use a single vertex ID": the vertices the faces name, as merging leaves the unused ones in the mesh until
-- RemoveUnused, recorded in a Studio play test: expected/editable_mesh_queries.txt, merge-pair)
check("merge-after", function()
	local Used, Count = {}, 0
	for _, Face in Split:GetFaces() do
		for _, Vertex in Split:GetFaceVertices(Face) do
			if not Used[Vertex] then
				Used[Vertex] = true
				Count += 1
			end
		end
	end
	return Count .. " vertices " .. #Split:GetUVs() .. " uvs " .. #Split:GetFaces() .. " faces"
end)
Split:Destroy()

-- "An error is thrown if the mesh already contains 60,000 vertices"
local Many = AssetService:CreateEditableMesh()
check("vertex-limit-fill", function()
	for Index = 1, 60000 do
		Many:AddVertex(Vector3.new(Index % 100, Index // 100, 0))
	end
	return #Many:GetVertices()
end)
check("vertex-limit-next-throws", function()
	return not pcall(Many.AddVertex, Many, Vector3.new(0, 0, 1))
end)
Many:Destroy()
-- "a limit of 60,000 vertices and 20,000 triangles ... each quad counts as 2 triangles toward the triangle limit": a strip
-- of triangles over a zigzag of vertices
local function strip(Triangles)
	local Mesh = AssetService:CreateEditableMesh()
	local V = {}
	for Index = 0, Triangles + 1 do
		V[Index] = Mesh:AddVertex(Vector3.new(Index // 2, Index % 2, 0))
	end
	for Index = 0, Triangles - 1 do
		Mesh:AddTriangle(V[Index], V[Index + 1], V[Index + 2])
	end
	return Mesh
end
local Full = strip(20000)
check("triangle-limit-fill", function()
	return #Full:GetFaces()
end)
check("triangle-limit-next-throws", function()
	local A, B, C = Full:AddVertex(Vector3.new(0, 0, 5)), Full:AddVertex(Vector3.new(1, 0, 5)), Full:AddVertex(Vector3.new(0, 1, 5))
	return not pcall(Full.AddTriangle, Full, A, B, C)
end)
Full:Destroy()
local Almost = strip(19999)
local Q1, Q2, Q3, Q4 = Almost:AddVertex(Vector3.new(0, 0, 5)), Almost:AddVertex(Vector3.new(1, 0, 5)), Almost:AddVertex(Vector3.new(1, 1, 5)), Almost:AddVertex(Vector3.new(0, 1, 5))
check("quad-at-19999-throws", function()
	return not pcall(Almost.AddFace, Almost, Q1, Q2, Q3, Q4)
end)
check("triangle-at-19999-ok", function()
	return pcall(Almost.AddTriangle, Almost, Q1, Q2, Q3)
end)
check("faces-at-limit", function()
	return #Almost:GetFaces()
end)
Almost:Destroy()
