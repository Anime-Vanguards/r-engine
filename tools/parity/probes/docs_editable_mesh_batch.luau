-- EditableMesh's batch methods as Roblox's reference states them (expected/docs_editable_mesh_batch.txt names the page):
-- BatchAdd of each attribute (IDs in input order; colours with a matching alpha array), BatchGetValues (values in input
-- order, alphas second for colours and nil otherwise, an empty array giving an empty result, mixed or face IDs throwing),
-- the per-face, per-vertex and per-corner getters (and the attributes each refuses), BatchSetValues (normals reset by nil,
-- colours or alphas, unequal lengths and mixed values throwing, an invalid ID stopping the batch after the earlier ones),
-- BatchSetFaceAttributes, BatchSetVertexFaceAttributes and BatchRemove (an invalid ID removing nothing, duplicates
-- removed once). IDs print as the names the probe gave them.
-- members: EditableMesh:BatchAdd, EditableMesh:BatchGetValues, EditableMesh:BatchGetFaceAttributes
-- members: EditableMesh:BatchGetVertexAttributes, EditableMesh:BatchGetVertexFaceAttributes, EditableMesh:BatchSetValues
-- members: EditableMesh:BatchSetFaceAttributes, EditableMesh:BatchSetVertexFaceAttributes, EditableMesh:BatchRemove
local AssetService = game:GetService("AssetService")
local Attr = Enum.MeshAttribute

local Names = {}
local function names(List, Prefix)
	for Index, Id in List do
		Names[Id] = Prefix .. Index
	end
	return List
end
local function show(Id)
	return Names[Id] or (if Id == nil then "nil" else "?")
end
local function ordered(List)
	local Out = {}
	for _, Id in List do
		table.insert(Out, show(Id))
	end
	return table.concat(Out, " ")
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
local function value(Value)
	local Kind = typeof(Value)
	if Kind == "Vector3" then
		return P.f32s(Value.X, Value.Y, Value.Z)
	elseif Kind == "Vector2" then
		return P.f32s(Value.X, Value.Y)
	elseif Kind == "Color3" then
		return P.f32s(Value.R, Value.G, Value.B)
	elseif Kind == "number" then
		return string.format("%.2f", Value)
	end
	return Kind
end
local function values(List)
	if List == nil then
		return "nil"
	end
	local Out = {}
	for _, Item in List do
		table.insert(Out, value(Item))
	end
	return table.concat(Out, " | ")
end
local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
-- the second value BatchGetValues returns ("nil for all attribute types except color")
local function second(_, Second)
	return tostring(Second)
end
local function throws(Label, Call)
	print(Label .. " " .. tostring(not pcall(Call)))
end

-- BatchAdd: "returns their IDs in the same order as the input data"
local Mesh = AssetService:CreateEditableMesh()
local V = names(Mesh:BatchAdd(Attr.Vertex, { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(1, 1, 0), Vector3.new(0, 1, 0), Vector3.new(5, 5, 5) }), "v")
check("add-vertex", function()
	return #V .. " ids; " .. values(Mesh:BatchGetValues(V))
end)
check("get-values-second-vertex", function()
	return second(Mesh:BatchGetValues(V))
end)
local N = names(Mesh:BatchAdd(Attr.Normal, { Vector3.new(1, 0, 0), Vector3.new(0, 1, 0) }), "n")
check("add-normal", function()
	return values(Mesh:BatchGetValues(N)) .. " / second " .. second(Mesh:BatchGetValues(N))
end)
local U = names(Mesh:BatchAdd(Attr.UV, { Vector2.new(0.5, 0.25), Vector2.new(1, 0) }), "u")
check("add-uv", function()
	return values(Mesh:BatchGetValues(U)) .. " / second " .. second(Mesh:BatchGetValues(U))
end)
-- "an array of Color3 followed by a matching array of alpha numbers (same length)"; BatchGetValues gives the alphas second
local K = names(Mesh:BatchAdd(Attr.Color, { Color3.new(1, 0, 0), Color3.new(0, 0, 1) }, { 1, 0.5 }), "k")
check("add-color", function()
	local Colors, Alphas = Mesh:BatchGetValues(K)
	return values(Colors) .. " / alphas " .. values(Alphas)
end)
throws("add-color-unmatched-throws", function()
	Mesh:BatchAdd(Attr.Color, { Color3.new(1, 0, 0), Color3.new(0, 1, 0) }, { 1 })
end)
-- "a 2D array of vertex-ID arrays for Face"
local F = names(Mesh:BatchAdd(Attr.Face, { { V[1], V[2], V[3] }, { V[1], V[3], V[4] } }), "f")
check("add-face", function()
	return #F .. " ids; " .. ordered(Mesh:GetFaceVertices(F[1])) .. " / " .. ordered(Mesh:GetFaceVertices(F[2]))
end)
-- "Passing an empty array returns an empty result"; "Mixing types, or passing face or bone IDs, throws an error"
check("get-values-empty", function()
	return #Mesh:BatchGetValues({})
end)
throws("get-values-mixed-throws", function()
	Mesh:BatchGetValues({ V[1], N[1] })
end)
throws("get-values-face-throws", function()
	Mesh:BatchGetValues({ F[1] })
end)

-- BatchGetFaceAttributes: "one per corner in the same order as GetFaceVertices"; Face "is not supported and throws an error"
check("face-attributes-vertex", function()
	local Result = Mesh:BatchGetFaceAttributes(Attr.Vertex, F)
	return ordered(Result[1]) .. " / " .. ordered(Result[2])
end)
check("face-attributes-normal", function()
	local Result = Mesh:BatchGetFaceAttributes(Attr.Normal, F)
	local Same = true
	for Index, Face in F do
		for Corner, Normal in Mesh:GetFaceNormals(Face) do
			Same = Same and Result[Index][Corner] == Normal
		end
	end
	return #Result .. " faces, as GetFaceNormals " .. tostring(Same)
end)
throws("face-attributes-face-throws", function()
	Mesh:BatchGetFaceAttributes(Attr.Face, F)
end)
-- BatchGetVertexAttributes: Face gives "every face that references each vertex"; Vertex "throws an error"
check("vertex-attributes-face", function()
	local Result = Mesh:BatchGetVertexAttributes(Attr.Face, { V[1], V[2], V[5] })
	return set(Result[1]) .. " / " .. set(Result[2]) .. " / " .. (if #Result[3] == 0 then "none" else set(Result[3]))
end)
throws("vertex-attributes-vertex-throws", function()
	Mesh:BatchGetVertexAttributes(Attr.Vertex, { V[1] })
end)
-- BatchGetVertexFaceAttributes: "the attribute ID at each corner"; Vertex and Face "throw an error"
check("vertex-face-attributes-uv", function()
	local Result = Mesh:BatchGetVertexFaceAttributes(Attr.UV, { V[1], V[3], V[4] }, { F[1], F[2], F[2] })
	return tostring(Result[1] == Mesh:GetVertexFaceUV(V[1], F[1]) and Result[2] == Mesh:GetVertexFaceUV(V[3], F[2]) and Result[3] == Mesh:GetVertexFaceUV(V[4], F[2])) .. " " .. #Result
end)
throws("vertex-face-attributes-vertex-throws", function()
	Mesh:BatchGetVertexFaceAttributes(Attr.Vertex, { V[1] }, { F[1] })
end)
throws("vertex-face-attributes-face-throws", function()
	Mesh:BatchGetVertexFaceAttributes(Attr.Face, { V[1] }, { F[1] })
end)

-- BatchSetValues: "values[i] is written to ids[i]"
check("set-values-positions", function()
	Mesh:BatchSetValues({ V[5], V[4] }, { Vector3.new(7, 8, 9), Vector3.new(0, 2, 0) })
	return values(Mesh:BatchGetValues({ V[4], V[5] }))
end)
check("set-values-uvs", function()
	Mesh:BatchSetValues(U, { Vector2.new(0, 1), Vector2.new(0.25, 0.75) })
	return values(Mesh:BatchGetValues(U))
end)
-- "pass an array of Color3 to set the colors, or an array of numbers to set the alphas"
check("set-values-colors", function()
	Mesh:BatchSetValues(K, { Color3.new(0, 1, 0), Color3.new(1, 1, 1) })
	local Colors, Alphas = Mesh:BatchGetValues(K)
	return values(Colors) .. " / alphas " .. values(Alphas)
end)
check("set-values-alphas", function()
	Mesh:BatchSetValues(K, { 0.25, 0 })
	local Colors, Alphas = Mesh:BatchGetValues(K)
	return values(Colors) .. " / alphas " .. values(Alphas)
end)
throws("set-values-mixed-throws", function()
	Mesh:BatchSetValues(K, { Color3.new(1, 0, 0), 0.5 })
end)
throws("set-values-unequal-throws", function()
	Mesh:BatchSetValues({ V[1], V[2] }, { Vector3.zero })
end)
-- "Pass nil for normal IDs to reset each normal to auto-computed values": f1's corner normals, set by hand, then reset
-- (f1 and f2 lie in the z = 0 plane, counterclockwise seen from +Z)
local Corner = Mesh:GetFaceNormals(F[1])
check("set-values-normals", function()
	Mesh:BatchSetValues(Corner, { Vector3.new(1, 0, 0), Vector3.new(1, 0, 0), Vector3.new(1, 0, 0) })
	return values(Mesh:BatchGetValues(Corner))
end)
check("set-values-normals-reset", function()
	Mesh:BatchSetValues(Corner, nil)
	return values(Mesh:BatchGetValues(Corner))
end)
-- "If a mesh ID is invalid, batching still applies updates to all elements before the invalid ID, then stops"
local Gone = Mesh:AddVertex(Vector3.new(9, 9, 9))
Mesh:RemoveUnused()
check("set-values-invalid-stops", function()
	pcall(Mesh.BatchSetValues, Mesh, { V[1], Gone, V[2] }, { Vector3.new(0, 0, 3), Vector3.new(0, 0, 3), Vector3.new(0, 0, 3) })
	return values(Mesh:BatchGetValues({ V[1], V[2] }))
end)
Mesh:Destroy()

-- BatchSetFaceAttributes: "attrIdArrays[i] is the list of attribute IDs for the corners of faceIds[i]"
local Faces = AssetService:CreateEditableMesh()
local W = names(Faces:BatchAdd(Attr.Vertex, { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(1, 1, 0), Vector3.new(0, 1, 0) }), "w")
local G = names(Faces:BatchAdd(Attr.Face, { { W[1], W[2], W[3] }, { W[1], W[3], W[4] } }), "g")
local M = names(Faces:BatchAdd(Attr.Normal, { Vector3.new(0, 0, 1), Vector3.new(0, 0, 1) }), "m")
local T = names(Faces:BatchAdd(Attr.UV, { Vector2.new(0, 0), Vector2.new(1, 1) }), "t")
check("set-face-attributes", function()
	Faces:BatchSetFaceAttributes(G, { { M[1], M[1], M[1] }, { M[2], M[2], M[2] } })
	return ordered(Faces:GetFaceNormals(G[1])) .. " / " .. ordered(Faces:GetFaceNormals(G[2]))
end)
throws("set-face-attributes-mixed-throws", function()
	Faces:BatchSetFaceAttributes({ G[1] }, { { M[1], T[1], M[1] } })
end)
throws("set-face-attributes-unequal-throws", function()
	Faces:BatchSetFaceAttributes(G, { { M[1], M[1], M[1] } })
end)
-- BatchSetVertexFaceAttributes: "the attribute at corner (vertexIds[i], faceIds[i]) is set to attrIds[i]"; a vertex or face
-- ID as an attribute throws
check("set-vertex-face-attributes", function()
	Faces:BatchSetVertexFaceAttributes({ W[1], W[3] }, { G[1], G[2] }, { T[1], T[2] })
	return show(Faces:GetVertexFaceUV(W[1], G[1])) .. " " .. show(Faces:GetVertexFaceUV(W[3], G[2]))
end)
throws("set-vertex-face-attributes-vertex-throws", function()
	Faces:BatchSetVertexFaceAttributes({ W[1] }, { G[1] }, { W[2] })
end)
throws("set-vertex-face-attributes-face-throws", function()
	Faces:BatchSetVertexFaceAttributes({ W[1] }, { G[1] }, { G[2] })
end)
Faces:Destroy()

-- BatchRemove: removed faces' vertices stay; "An invalid or already-removed ID throws an error and removes nothing;
-- duplicate IDs are collapsed to a single removal"
local Remove = AssetService:CreateEditableMesh()
local R = names(Remove:BatchAdd(Attr.Vertex, { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(1, 1, 0), Vector3.new(0, 1, 0), Vector3.new(2, 0, 0) }), "r")
local H = names(Remove:BatchAdd(Attr.Face, { { R[1], R[2], R[3] }, { R[1], R[3], R[4] }, { R[2], R[5], R[3] } }), "h")
check("batch-remove", function()
	Remove:BatchRemove({ H[1] })
	return set(Remove:GetFaces()) .. " / " .. #Remove:GetVertices() .. " vertices"
end)
check("batch-remove-removed-id", function()
	local Threw = not pcall(Remove.BatchRemove, Remove, { H[2], H[1] })
	return tostring(Threw) .. " " .. set(Remove:GetFaces())
end)
check("batch-remove-duplicates", function()
	local Ok = pcall(Remove.BatchRemove, Remove, { H[3], H[3] })
	return tostring(Ok) .. " " .. set(Remove:GetFaces())
end)
Remove:Destroy()
