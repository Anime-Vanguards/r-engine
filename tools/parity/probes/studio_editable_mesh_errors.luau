-- EditableMesh cases the reference leaves open, for a Studio recording: the exact errors of the calls it says throw (a face
-- of 2 vertices, the vertex limit, a bone name in use, a missing bone name, mixed batch IDs, an invalid BatchRemove ID,
-- Clear on a fixed-size mesh), a new corner's colour alpha, IdDebugString's full text, whether a vertex shared by two faces
-- is listed once or per corner, MergeVertices' map, a bone name over 100 characters, five bones on a vertex, and the
-- corrective FACS poses that are valid
-- members: EditableMesh:AddFace, EditableMesh:AddVertex, EditableMesh:AddBone, EditableMesh:GetBoneByName
-- members: EditableMesh:BatchGetValues, EditableMesh:BatchRemove, EditableMesh:Clear, EditableMesh:GetColorAlpha
-- members: EditableMesh:IdDebugString, EditableMesh:GetVertexUVs, EditableMesh:GetVerticesWithUV, EditableMesh:MergeVertices
-- members: EditableMesh:SetBoneName, EditableMesh:SetVertexBones, EditableMesh:SetFacsCorrectivePose
-- members: EditableMesh:GetFacsCorrectivePose, EditableMesh:GetFacsCorrectivePoses, EditableMesh:Destroy
local AssetService = game:GetService("AssetService")
local Facs = Enum.FacsActionUnit

-- (each case's meshes are destroyed after it: a client that has used up its editable memory creates no more, and answers nil)
local Made = {}
local function keep(Mesh)
	table.insert(Made, Mesh)
	return Mesh
end
local function create()
	return keep(AssetService:CreateEditableMesh())
end
local function check(Label, Call)
	local Results = table.pack(pcall(Call))
	if Results[1] then
		local Out = {}
		for Index = 2, Results.n do
			table.insert(Out, tostring(Results[Index]))
		end
		print(Label .. " ok " .. table.concat(Out, " "))
	else
		print(Label .. " error " .. P.err(Results[2]))
	end
	for _, Mesh in Made do
		Mesh:Destroy()
	end
	table.clear(Made)
end
local function triangle()
	local Mesh = create()
	local A, B, C = Mesh:AddVertex(Vector3.new(0, 0, 0)), Mesh:AddVertex(Vector3.new(1, 0, 0)), Mesh:AddVertex(Vector3.new(0, 1, 0))
	return Mesh, A, B, C, Mesh:AddTriangle(A, B, C)
end

check("add-face-2", function()
	local Mesh, A, B = triangle()
	return Mesh:AddFace(A, B) ~= nil
end)
check("vertex-limit", function()
	local Mesh = create()
	for Index = 1, 60000 do
		Mesh:AddVertex(Vector3.new(Index, 0, 0))
	end
	return Mesh:AddVertex(Vector3.zero) ~= nil
end)
check("bone-name-in-use", function()
	local Mesh = create()
	Mesh:AddBone({ Name = "x", CFrame = CFrame.new(), Virtual = false })
	return Mesh:AddBone({ Name = "x", CFrame = CFrame.new(), Virtual = false }) ~= nil
end)
check("bone-by-name-missing", function()
	return create():GetBoneByName("missing")
end)
check("bone-name-101", function()
	local Mesh = create()
	local Bone = Mesh:AddBone({ Name = string.rep("y", 101), CFrame = CFrame.new(), Virtual = false })
	return #Mesh:GetBoneName(Bone)
end)
check("set-bone-name-in-use", function()
	local Mesh = create()
	Mesh:AddBone({ Name = "a", CFrame = CFrame.new(), Virtual = false })
	local B = Mesh:AddBone({ Name = "b", CFrame = CFrame.new(), Virtual = false })
	Mesh:SetBoneName(B, "a")
	return Mesh:GetBoneName(B)
end)
check("vertex-five-bones", function()
	local Mesh, A = triangle()
	local Bones = {}
	for Index = 1, 5 do
		table.insert(Bones, Mesh:AddBone({ Name = "b" .. Index, CFrame = CFrame.new(), Virtual = false }))
	end
	Mesh:SetVertexBones(A, Bones)
	return #Mesh:GetVertexBones(A)
end)
check("batch-get-mixed", function()
	local Mesh, A, B, C, F = triangle()
	return #Mesh:BatchGetValues({ A, Mesh:GetFaceNormals(F)[1] })
end)
check("batch-remove-invalid", function()
	local Mesh, A, B, C, F = triangle()
	Mesh:RemoveFace(F)
	Mesh:BatchRemove({ F })
	return #Mesh:GetFaces()
end)
check("fixed-clear", function()
	local Mesh = triangle()
	local Fixed = keep(AssetService:CreateEditableMeshAsync(Content.fromObject(Mesh)))
	Fixed:Clear()
	return #Fixed:GetVertices()
end)
check("fixed-add-vertex", function()
	local Mesh = triangle()
	local Fixed = keep(AssetService:CreateEditableMeshAsync(Content.fromObject(Mesh)))
	return Fixed:AddVertex(Vector3.zero) ~= nil, #Fixed:GetVertices()
end)
-- a new corner's alpha, IdDebugString's text
check("new-corner-alpha", function()
	local Mesh, A, B, C, F = triangle()
	return Mesh:GetColorAlpha(Mesh:GetFaceColors(F)[1])
end)
check("id-debug-strings", function()
	local Mesh, A, B, C, F = triangle()
	return Mesh:IdDebugString(A) .. " " .. Mesh:IdDebugString(F) .. " " .. Mesh:IdDebugString(Mesh:GetFaceNormals(F)[1]) .. " " .. Mesh:IdDebugString(Mesh:GetFaceUVs(F)[1]) .. " " .. Mesh:IdDebugString(Mesh:GetFaceColors(F)[1]) .. " " .. Mesh:IdDebugString(Mesh:AddBone({ Name = "b", CFrame = CFrame.new(), Virtual = false }))
end)
-- a vertex on two faces: listed once or per corner
check("shared-vertex-lists", function()
	local Mesh, A, B, C, F = triangle()
	local D = Mesh:AddVertex(Vector3.new(1, 1, 0))
	Mesh:AddTriangle(B, D, C)
	local Uv = Mesh:GetVertexFaceUV(B, F)
	return #Mesh:GetVertexUVs(B), #Mesh:GetVerticesWithUV(Uv), #Mesh:GetFacesWithUV(Uv), #Mesh:GetVertexFaces(B)
end)
-- MergeVertices' map
check("merge-map", function()
	local Mesh = create()
	local V = {}
	for Index, Position in { Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(0, 1, 0), Vector3.new(1, 0, 0), Vector3.new(1, 1, 0), Vector3.new(0, 1, 0) } do
		V[Index] = Mesh:AddVertex(Position)
	end
	Mesh:AddTriangle(V[1], V[2], V[3])
	Mesh:AddTriangle(V[4], V[5], V[6])
	local Map = Mesh:MergeVertices(0.001)
	local Entries, Identity = 0, 0
	for Old, New in Map do
		Entries += 1
		if Old == New then
			Identity += 1
		end
	end
	return Entries, Identity, #Mesh:GetVertices()
end)
-- corrective poses: which pairs are valid, and what GetFacsCorrectivePose returns
for _, Pair in { { Facs.JawDrop, Facs.Funneler }, { Facs.LeftCheekPuff, Facs.LeftEyeClosed }, { Facs.LeftEyeClosed, Facs.RightEyeClosed }, { Facs.JawDrop, Facs.JawDrop } } do
	check("corrective-" .. Pair[1].Name .. "-" .. Pair[2].Name, function()
		local Mesh = create()
		local Bone = Mesh:AddBone({ Name = "v", CFrame = CFrame.new(), Virtual = true })
		Mesh:SetFacsCorrectivePose({ Pair[1], Pair[2] }, { Bone }, { CFrame.new(0, 1, 0) })
		local Bones, Frames = Mesh:GetFacsCorrectivePose({ Pair[1], Pair[2] })
		return #Mesh:GetFacsCorrectivePoses(), #Bones, Frames[1] and Frames[1].Y
	end)
end
