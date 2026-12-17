-- EditableMesh as Roblox's reference states it (expected/docs_editable_mesh.txt names the pages): an empty mesh from
-- CreateEditableMesh (not fixed-size), vertex positions, faces of 3 or 4 vertices (any other count throws), the attributes
-- a new face's corners get (UV (0, 0), white, a normal computed from the winding) and reuse at shared vertices, seams made
-- with the per-corner setters and the GetVertex* / GetFacesWith* / GetVerticesWith* lists they change, the attribute
-- getters and setters, SetFaceVertices keeping corners, Triangulate, RemoveFace leaving vertices for RemoveUnused, stable
-- IDs, Clear, IdDebugString's type letter and Destroy returning nothing. IDs print as the names the probe gave them.
-- members: AssetService:CreateEditableMesh, EditableMesh.FixedSize, EditableMesh:AddVertex, EditableMesh:GetPosition
-- members: EditableMesh:SetPosition, EditableMesh:GetVertices, EditableMesh:IdDebugString, EditableMesh:AddTriangle
-- members: EditableMesh:AddFace, EditableMesh:GetFaceVertices, EditableMesh:GetFaces, EditableMesh:GetFaceUVs
-- members: EditableMesh:GetFaceNormals, EditableMesh:GetFaceColors, EditableMesh:GetUV, EditableMesh:GetColor
-- members: EditableMesh:GetNormal, EditableMesh:GetNormals, EditableMesh:GetUVs, EditableMesh:GetColors
-- members: EditableMesh:GetVertexFaceUV, EditableMesh:GetVertexFaceNormal, EditableMesh:GetVertexFaceColor
-- members: EditableMesh:GetVertexFaces, EditableMesh:GetAdjacentFaces, EditableMesh:GetAdjacentVertices
-- members: EditableMesh:GetVertexUVs, EditableMesh:GetVertexNormals, EditableMesh:GetVertexColors
-- members: EditableMesh:GetFacesWithUV, EditableMesh:GetVerticesWithUV, EditableMesh:GetFacesWithNormal
-- members: EditableMesh:GetVerticesWithNormal, EditableMesh:GetFacesWithColor, EditableMesh:GetVerticesWithColor
-- members: EditableMesh:AddUV, EditableMesh:SetUV, EditableMesh:SetVertexFaceUV, EditableMesh:AddNormal, EditableMesh:SetNormal
-- members: EditableMesh:ResetNormal, EditableMesh:SetVertexFaceNormal, EditableMesh:AddColor, EditableMesh:SetColor
-- members: EditableMesh:GetColorAlpha, EditableMesh:SetColorAlpha, EditableMesh:SetVertexFaceColor, EditableMesh:SetFaceUVs
-- members: EditableMesh:SetFaceNormals, EditableMesh:SetFaceColors, EditableMesh:SetFaceVertices, EditableMesh:Triangulate
-- members: EditableMesh:RemoveFace, EditableMesh:RemoveUnused, EditableMesh:Clear
-- not counted (only type, existence, no-error or a read-back): EditableMesh:Destroy
local AssetService = game:GetService("AssetService")

-- names for IDs: each ID the probe makes is printed as the name it was given
local Names = {}
local function name(Id, Name)
	Names[Id] = Name
	return Id
end
local function show(Id)
	return Names[Id] or (if Id == nil then "nil" else "?")
end
-- a list of IDs as names, in the order given
local function ordered(List)
	local Out = {}
	for _, Id in List do
		table.insert(Out, show(Id))
	end
	return table.concat(Out, " ")
end
-- a list of IDs as sorted names, each once (the reference gives no order, nor whether an ID several corners use is listed
-- once per corner)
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
local function distinct(List)
	local Seen, Count = {}, 0
	for _, Id in List do
		if not Seen[Id] then
			Seen[Id] = true
			Count += 1
		end
	end
	return Count
end
local function has(List, Id)
	return table.find(List, Id) ~= nil
end
local function v3(Value)
	return P.f32s(Value.X, Value.Y, Value.Z)
end
local function v2(Value)
	return P.f32s(Value.X, Value.Y)
end
local function c3(Value)
	return P.f32s(Value.R, Value.G, Value.B)
end
-- each check prints its line, or its error, and the probe goes on
local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local function counts(Mesh)
	return #Mesh:GetVertices() .. " " .. #Mesh:GetFaces() .. " " .. #Mesh:GetNormals() .. " " .. #Mesh:GetUVs() .. " " .. #Mesh:GetColors()
end

-- "Creates a new, empty EditableMesh"; "FixedSize will always be false for empty editable meshes"
local Mesh = AssetService:CreateEditableMesh()
check("empty-counts", function()
	return counts(Mesh)
end)
check("fixed-size", function()
	return Mesh.FixedSize
end)
-- FixedSize is read-only
check("fixed-size-write-throws", function()
	return not pcall(function()
		Mesh.FixedSize = true
	end)
end)

-- AddVertex returns a vertex ID; the position is in the mesh's local space
local A = name(Mesh:AddVertex(Vector3.new(0, 0, 0)), "a")
local B = name(Mesh:AddVertex(Vector3.new(1, 0, 0)), "b")
local C = name(Mesh:AddVertex(Vector3.new(0, 1, 0)), "c")
local D = name(Mesh:AddVertex(Vector3.new(1, 1, 0)), "d")
check("vertex-id-type", function()
	return typeof(A)
end)
check("get-position", function()
	return v3(Mesh:GetPosition(B))
end)
check("vertices", function()
	return set(Mesh:GetVertices())
end)
local Moved = name(Mesh:AddVertex(Vector3.new(1, 2, 3)), "m")
check("set-position", function()
	Mesh:SetPosition(Moved, Vector3.new(4, 5, 6))
	return v3(Mesh:GetPosition(Moved))
end)
-- "like f17 or v12, containing the type, ID number, and version"
check("id-debug-vertex-letter", function()
	return string.sub(Mesh:IdDebugString(A), 1, 1)
end)

-- a triangle a b c, counterclockwise seen from +Z: its corners get "auto-computed normal, UV coordinate of (0, 0), and white color"
local F1 = name(Mesh:AddTriangle(A, B, C), "f1")
check("id-debug-face-letter", function()
	return string.sub(Mesh:IdDebugString(F1), 1, 1)
end)
-- "in the same order used when the face was created"
check("face-vertices", function()
	return ordered(Mesh:GetFaceVertices(F1))
end)
check("faces", function()
	return set(Mesh:GetFaces())
end)
check("new-corner-uvs", function()
	local Out = {}
	for _, Uv in Mesh:GetFaceUVs(F1) do
		table.insert(Out, v2(Mesh:GetUV(Uv)))
	end
	return table.concat(Out, " | ")
end)
check("new-corner-colors", function()
	local Out = {}
	for _, Color in Mesh:GetFaceColors(F1) do
		table.insert(Out, c3(Mesh:GetColor(Color)))
	end
	return table.concat(Out, " | ")
end)
-- "The front of the face is visible when the vertices go counterclockwise around it": the computed normal faces +Z
check("new-corner-normals", function()
	local Out = {}
	for _, Normal in Mesh:GetFaceNormals(F1) do
		table.insert(Out, v3(Mesh:GetNormal(Normal)))
	end
	return table.concat(Out, " | ")
end)
-- three new vertices: three new normals, UVs and colours
check("counts-one-face", function()
	return counts(Mesh)
end)
-- the per-face lists are "in the same order as GetFaceVertices"
check("face-lists-order", function()
	local Uvs, Normals, Colors = Mesh:GetFaceUVs(F1), Mesh:GetFaceNormals(F1), Mesh:GetFaceColors(F1)
	local Out = {}
	for Index, Vertex in Mesh:GetFaceVertices(F1) do
		table.insert(Out, tostring(Mesh:GetVertexFaceUV(Vertex, F1) == Uvs[Index] and Mesh:GetVertexFaceNormal(Vertex, F1) == Normals[Index] and Mesh:GetVertexFaceColor(Vertex, F1) == Colors[Index]))
	end
	return table.concat(Out, " ")
end)

-- a second triangle b d c: "If the vertex already belongs to an existing face, the new face reuses that vertex's existing
-- attributes"; d is new, so it gets fresh ones
local F2 = name(Mesh:AddTriangle(B, D, C), "f2")
check("reuse-b", function()
	return tostring(Mesh:GetVertexFaceUV(B, F2) == Mesh:GetVertexFaceUV(B, F1)) .. " " .. tostring(Mesh:GetVertexFaceNormal(B, F2) == Mesh:GetVertexFaceNormal(B, F1)) .. " " .. tostring(Mesh:GetVertexFaceColor(B, F2) == Mesh:GetVertexFaceColor(B, F1))
end)
check("reuse-c", function()
	return tostring(Mesh:GetVertexFaceUV(C, F2) == Mesh:GetVertexFaceUV(C, F1)) .. " " .. tostring(Mesh:GetVertexFaceNormal(C, F2) == Mesh:GetVertexFaceNormal(C, F1)) .. " " .. tostring(Mesh:GetVertexFaceColor(C, F2) == Mesh:GetVertexFaceColor(C, F1))
end)
check("counts-two-faces", function()
	return counts(Mesh)
end)
check("vertex-faces-b", function()
	return set(Mesh:GetVertexFaces(B))
end)
check("vertex-faces-a", function()
	return set(Mesh:GetVertexFaces(A))
end)
-- the two triangles share the edge b-c
check("adjacent-faces-f1-has-f2", function()
	return has(Mesh:GetAdjacentFaces(F1), F2)
end)
check("adjacent-vertices-a", function()
	local List = Mesh:GetAdjacentVertices(A)
	return tostring(has(List, B)) .. " " .. tostring(has(List, C)) .. " " .. tostring(has(List, D))
end)
-- one shared UV, normal and colour at b (counted once however many corners list it)
check("vertex-attribute-distinct-b", function()
	return distinct(Mesh:GetVertexUVs(B)) .. " " .. distinct(Mesh:GetVertexNormals(B)) .. " " .. distinct(Mesh:GetVertexColors(B))
end)
local SharedUv = name(Mesh:GetVertexFaceUV(B, F1), "uv-b")
local SharedNormal = name(Mesh:GetVertexFaceNormal(B, F1), "n-b")
local SharedColor = name(Mesh:GetVertexFaceColor(B, F1), "c-b")
check("faces-with-shared", function()
	return set(Mesh:GetFacesWithUV(SharedUv)) .. " / " .. set(Mesh:GetFacesWithNormal(SharedNormal)) .. " / " .. set(Mesh:GetFacesWithColor(SharedColor))
end)
check("vertices-with-shared", function()
	return set(Mesh:GetVerticesWithUV(SharedUv)) .. " / " .. set(Mesh:GetVerticesWithNormal(SharedNormal)) .. " / " .. set(Mesh:GetVerticesWithColor(SharedColor))
end)

-- seams at b on f2: a UV of its own
local Uv = name(Mesh:AddUV(Vector2.new(0.5, 0.25)), "uv-new")
check("add-uv", function()
	return v2(Mesh:GetUV(Uv))
end)
check("seam-uv", function()
	Mesh:SetVertexFaceUV(B, F2, Uv)
	return tostring(Mesh:GetVertexFaceUV(B, F2) == Uv) .. " " .. tostring(Mesh:GetFaceUVs(F2)[1] == Uv) .. " " .. tostring(Mesh:GetVertexFaceUV(B, F1) == SharedUv)
end)
check("seam-uv-lists", function()
	return set(Mesh:GetVertexUVs(B)) .. " / " .. set(Mesh:GetFacesWithUV(Uv)) .. " / " .. set(Mesh:GetVerticesWithUV(Uv)) .. " / " .. set(Mesh:GetFacesWithUV(SharedUv))
end)
-- "This changes the UV mapping for every face corner that references this UV ID"
check("set-uv", function()
	Mesh:SetUV(Uv, Vector2.new(0.75, 1))
	return v2(Mesh:GetUV(Uv))
end)
-- a normal of its own: "If the normal vector was manually specified it will return that vector"
local Normal = name(Mesh:AddNormal(Vector3.new(1, 0, 0)), "n-new")
check("add-normal", function()
	return v3(Mesh:GetNormal(Normal))
end)
check("seam-normal", function()
	Mesh:SetVertexFaceNormal(B, F2, Normal)
	return tostring(Mesh:GetVertexFaceNormal(B, F2) == Normal) .. " " .. set(Mesh:GetVertexNormals(B)) .. " / " .. set(Mesh:GetFacesWithNormal(Normal)) .. " / " .. set(Mesh:GetVerticesWithNormal(Normal))
end)
check("set-normal", function()
	Mesh:SetNormal(Normal, Vector3.new(0, 1, 0))
	return v3(Mesh:GetNormal(Normal))
end)
-- ResetNormal: "automatically calculated based on the shape of the mesh"; the normal is used on f2 only, which faces +Z
check("reset-normal", function()
	Mesh:ResetNormal(Normal)
	return v3(Mesh:GetNormal(Normal))
end)
-- a colour of its own: alpha "0 is fully transparent, and 1 is fully opaque"
local Color = name(Mesh:AddColor(Color3.new(1, 0, 0), 0.5), "c-new")
check("add-color", function()
	return c3(Mesh:GetColor(Color)) .. " alpha " .. string.format("%.2f", Mesh:GetColorAlpha(Color))
end)
check("seam-color", function()
	Mesh:SetVertexFaceColor(B, F2, Color)
	return tostring(Mesh:GetVertexFaceColor(B, F2) == Color) .. " " .. set(Mesh:GetVertexColors(B)) .. " / " .. set(Mesh:GetFacesWithColor(Color)) .. " / " .. set(Mesh:GetVerticesWithColor(Color))
end)
check("set-color", function()
	Mesh:SetColor(Color, Color3.new(0, 0, 1))
	Mesh:SetColorAlpha(Color, 0.25)
	return c3(Mesh:GetColor(Color)) .. " alpha " .. string.format("%.2f", Mesh:GetColorAlpha(Color))
end)

-- whole-face setters: "one ID per vertex of the face, in the same winding order as GetFaceVertices"
local U1, U2, U3 = name(Mesh:AddUV(Vector2.new(0, 0)), "u1"), name(Mesh:AddUV(Vector2.new(1, 0)), "u2"), name(Mesh:AddUV(Vector2.new(0, 1)), "u3")
check("set-face-uvs", function()
	Mesh:SetFaceUVs(F1, { U1, U2, U3 })
	return ordered(Mesh:GetFaceUVs(F1)) .. " / " .. show(Mesh:GetVertexFaceUV(C, F1))
end)
-- an added normal with no value is computed; on f1 (facing +Z) it is (0, 0, 1)
local Auto = name(Mesh:AddNormal(), "n-auto")
check("set-face-normals", function()
	Mesh:SetFaceNormals(F1, { Auto, Auto, Auto })
	return ordered(Mesh:GetFaceNormals(F1)) .. " / " .. v3(Mesh:GetNormal(Auto))
end)
local K1, K2, K3 = name(Mesh:AddColor(Color3.new(1, 1, 0), 1), "k1"), name(Mesh:AddColor(Color3.new(0, 1, 1), 1), "k2"), name(Mesh:AddColor(Color3.new(1, 0, 1), 1), "k3")
check("set-face-colors", function()
	Mesh:SetFaceColors(F1, { K1, K2, K3 })
	return ordered(Mesh:GetFaceColors(F1)) .. " / " .. c3(Mesh:GetColor(Mesh:GetVertexFaceColor(B, F1)))
end)
print("destroy-results " .. select("#", Mesh:Destroy()))

-- AddFace: "Provide 3 IDs to create a triangle or 4 IDs to create a quad"; "any other count throws an error"
local Quad = AssetService:CreateEditableMesh()
local Q = {}
for Index, Position in { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(1, 1, 0), Vector3.new(0, 1, 0), Vector3.new(2, 0, 0) } do
	Q[Index] = name(Quad:AddVertex(Position), "q" .. Index)
end
local Triangle = name(Quad:AddFace(Q[1], Q[2], Q[3]), "t")
check("add-face-3", function()
	return ordered(Quad:GetFaceVertices(Triangle))
end)
local Square = name(Quad:AddFace(Q[1], Q[2], Q[3], Q[4]), "sq")
check("add-face-4", function()
	return ordered(Quad:GetFaceVertices(Square))
end)
check("add-face-2-throws", function()
	return not pcall(Quad.AddFace, Quad, Q[1], Q[2])
end)
check("add-face-5-throws", function()
	return not pcall(Quad.AddFace, Quad, Q[1], Q[2], Q[3], Q[4], Q[5])
end)
check("faces-after-add-face", function()
	return set(Quad:GetFaces())
end)
-- Triangulate: "Splits every quad face on the mesh into two triangle faces each"
check("triangulate", function()
	Quad:Triangulate()
	local Sizes = {}
	for _, Face in Quad:GetFaces() do
		table.insert(Sizes, #Quad:GetFaceVertices(Face))
	end
	return #Quad:GetFaces() .. " faces of " .. table.concat(Sizes, " ")
end)
Quad:Destroy()

-- SetFaceVertices: "4 makes it a quad ... while keeping the same face ID"; "attributes on each of the existing corners are preserved"
local Grow = AssetService:CreateEditableMesh()
local G = {}
for Index, Position in { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(0, 1, 0), Vector3.new(1, 1, 0) } do
	G[Index] = name(Grow:AddVertex(Position), "g" .. Index)
end
local Grown = name(Grow:AddTriangle(G[1], G[2], G[3]), "fg")
local KeptUv = Grow:GetVertexFaceUV(G[1], Grown)
check("set-face-vertices-quad", function()
	Grow:SetFaceVertices(Grown, { G[1], G[2], G[4], G[3] })
	return ordered(Grow:GetFaceVertices(Grown)) .. " / " .. set(Grow:GetFaces()) .. " / kept " .. tostring(Grow:GetVertexFaceUV(G[1], Grown) == KeptUv)
end)
check("set-face-vertices-triangle", function()
	Grow:SetFaceVertices(Grown, { G[1], G[2], G[3] })
	return ordered(Grow:GetFaceVertices(Grown))
end)
Grow:Destroy()

-- RemoveFace: the face's vertices and attributes "are not automatically deleted"; RemoveUnused "Removes all vertices,
-- normals, UVs, and colors which are not used in any face, and returns the removed IDs"
local Single = AssetService:CreateEditableMesh()
local S1, S2, S3 = Single:AddVertex(Vector3.new(0, 0, 0)), Single:AddVertex(Vector3.new(1, 0, 0)), Single:AddVertex(Vector3.new(0, 1, 0))
local Lone = Single:AddTriangle(S1, S2, S3)
check("remove-face", function()
	Single:RemoveFace(Lone)
	return counts(Single)
end)
check("remove-unused-count", function()
	return #Single:RemoveUnused()
end)
check("after-remove-unused", function()
	return counts(Single)
end)
Single:Destroy()
-- stable IDs: "if an EditableMesh has five vertices {1, 2, 3, 4, 5} and you remove vertex 4, the new vertices will be {1, 2, 3, 5}"
local Stable = AssetService:CreateEditableMesh()
local V = {}
for Index, Position in { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(0, 1, 0), Vector3.new(5, 5, 5), Vector3.new(1, 1, 0) } do
	V[Index] = name(Stable:AddVertex(Position), "s" .. Index)
end
Stable:AddTriangle(V[1], V[2], V[3])
Stable:AddTriangle(V[2], V[5], V[3])
check("stable-remove-unused", function()
	return set(Stable:RemoveUnused())
end)
check("stable-vertices", function()
	return set(Stable:GetVertices())
end)
-- Clear: "Removes all vertex data (including positions, normals, UV coordinates, and colors), faces, bones, and FACS data
-- without destroying the EditableMesh"
check("clear", function()
	Stable:Clear()
	return counts(Stable) .. " bones " .. #Stable:GetBones()
end)
check("add-after-clear", function()
	Stable:AddVertex(Vector3.zero)
	return #Stable:GetVertices()
end)
Stable:Destroy()
