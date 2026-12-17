-- EditableMesh bones, skinning and FACS poses as Roblox's reference states them (expected/docs_editable_mesh_bones.txt names
-- the page): AddBone's ID and the name, CFrame, virtual flag and parent it stores (0 for no parent), names up to 100
-- characters, AddBone's errors (a name in use, an invalid parent), GetBoneByName (erroring on a missing name), the bone
-- setters, SetBoneParent's cycle check, RemoveBone (and the skinning it clears), vertex bones and weights index by index,
-- and FACS poses: SetFacsPose replacing a pose, needing virtual bones, SetFacsBonePose, GetFacsPoses, and a corrective
-- mixing left and right action units throwing. IDs print as the names the probe gave them.
-- members: EditableMesh:AddBone, EditableMesh:GetBones, EditableMesh:GetBoneName, EditableMesh:GetBoneCFrame
-- members: EditableMesh:GetBoneIsVirtual, EditableMesh:GetBoneParent, EditableMesh:GetBoneByName, EditableMesh:RemoveBone
-- members: EditableMesh:SetBoneName, EditableMesh:SetBoneCFrame, EditableMesh:SetBoneIsVirtual, EditableMesh:SetBoneParent
-- members: EditableMesh:SetVertexBones, EditableMesh:SetVertexBoneWeights, EditableMesh:GetVertexBones
-- members: EditableMesh:GetVertexBoneWeights, EditableMesh:SetFacsPose, EditableMesh:GetFacsPose, EditableMesh:GetFacsPoses
-- members: EditableMesh:SetFacsBonePose, EditableMesh:SetFacsCorrectivePose, EditableMesh:GetFacsCorrectivePoses
local AssetService = game:GetService("AssetService")
local Facs = Enum.FacsActionUnit

local Names = { [0] = "0" }
local function name(Id, Name)
	Names[Id] = Name
	return Id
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
	local Out = {}
	for _, Item in List do
		table.insert(Out, if typeof(Item) == "EnumItem" then Item.Name else show(Item))
	end
	table.sort(Out)
	return table.concat(Out, " ")
end
local function cf(Value)
	return P.f32s(Value:GetComponents())
end
local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local function throws(Label, Call)
	print(Label .. " " .. tostring(not pcall(Call)))
end

local Mesh = AssetService:CreateEditableMesh()
check("bones-empty", function()
	return #Mesh:GetBones()
end)
-- AddBone "returns a bone ID"; Name, ParentId (optional), CFrame "in the bind pose", Virtual
local B1 = name(Mesh:AddBone({ Name = "b1", CFrame = CFrame.new(1, 2, 3), Virtual = false }), "b1")
check("bone-id-type", function()
	return typeof(B1)
end)
check("bone-name", function()
	return Mesh:GetBoneName(B1)
end)
check("bone-cframe", function()
	return cf(Mesh:GetBoneCFrame(B1))
end)
check("bone-virtual", function()
	return Mesh:GetBoneIsVirtual(B1)
end)
-- "If the bone has no parent, returns 0"
check("bone-parent-root", function()
	return show(Mesh:GetBoneParent(B1))
end)
local B2
check("bone-parent-child", function()
	B2 = name(Mesh:AddBone({ Name = "b2", ParentId = B1, CFrame = CFrame.new(0, 1, 0), Virtual = true }), "b2")
	return show(Mesh:GetBoneParent(B2)) .. " virtual " .. tostring(Mesh:GetBoneIsVirtual(B2))
end)
if not B2 then
	-- AddBone refused the parent: the same bone made without it, so the lines below still test what they name
	B2 = name(Mesh:AddBone({ Name = "b2", CFrame = CFrame.new(0, 1, 0), Virtual = true }), "b2")
	pcall(Mesh.SetBoneParent, Mesh, B2, B1)
end
check("bones", function()
	return set(Mesh:GetBones())
end)
check("bone-by-name", function()
	return show(Mesh:GetBoneByName("b2"))
end)
-- "Errors if no bone with that name exists"
throws("bone-by-name-missing-throws", function()
	Mesh:GetBoneByName("nope")
end)
-- "An error is thrown if the bone name is already in use, the parent ID is invalid, ..."
throws("add-bone-name-in-use-throws", function()
	Mesh:AddBone({ Name = "b1", CFrame = CFrame.new(), Virtual = false })
end)
local Removed = Mesh:AddBone({ Name = "gone", CFrame = CFrame.new(), Virtual = false })
Mesh:RemoveBone(Removed)
check("remove-bone", function()
	return set(Mesh:GetBones())
end)
throws("add-bone-invalid-parent-throws", function()
	Mesh:AddBone({ Name = "orphan", ParentId = Removed, CFrame = CFrame.new(), Virtual = false })
end)
-- "the maximum length is 100 characters"
check("bone-name-100", function()
	local Long = name(Mesh:AddBone({ Name = string.rep("x", 100), CFrame = CFrame.new(), Virtual = false }), "long")
	return #Mesh:GetBoneName(Long)
end)

-- the setters
check("set-bone-name", function()
	Mesh:SetBoneName(B2, "renamed")
	return Mesh:GetBoneName(B2) .. " " .. show(Mesh:GetBoneByName("renamed"))
end)
check("set-bone-cframe", function()
	Mesh:SetBoneCFrame(B2, CFrame.new(4, 5, 6))
	return cf(Mesh:GetBoneCFrame(B2))
end)
check("set-bone-virtual", function()
	Mesh:SetBoneIsVirtual(B1, true)
	local First = Mesh:GetBoneIsVirtual(B1)
	Mesh:SetBoneIsVirtual(B1, false)
	return tostring(First) .. " " .. tostring(Mesh:GetBoneIsVirtual(B1))
end)
-- "Pass a valid bone ID to parent the bone, or 0 to make it a root bone"; a cycle or an invalid parent throws
throws("set-bone-parent-cycle-throws", function()
	Mesh:SetBoneParent(B1, B2)
end)
throws("set-bone-parent-invalid-throws", function()
	Mesh:SetBoneParent(B2, Removed)
end)
check("set-bone-parent-root", function()
	Mesh:SetBoneParent(B2, 0)
	return show(Mesh:GetBoneParent(B2))
end)
check("set-bone-parent", function()
	Mesh:SetBoneParent(B1, B2)
	return show(Mesh:GetBoneParent(B1))
end)

-- skinning: "GetVertexBoneWeights(vertexId)[i] is the weight on this vertex for GetVertexBones(vertexId)[i]"
local B3 = name(Mesh:AddBone({ Name = "b3", CFrame = CFrame.new(), Virtual = false }), "b3")
local Vertex = Mesh:AddVertex(Vector3.zero)
check("vertex-bones", function()
	Mesh:SetVertexBones(Vertex, { B1, B3 })
	Mesh:SetVertexBoneWeights(Vertex, { 0.75, 0.25 })
	local Weights = {}
	for _, Weight in Mesh:GetVertexBoneWeights(Vertex) do
		table.insert(Weights, string.format("%.2f", Weight))
	end
	return ordered(Mesh:GetVertexBones(Vertex)) .. " / " .. table.concat(Weights, " ")
end)
-- RemoveBone: "Any vertex skinning weights that referenced the removed bone are also cleared"
check("remove-bone-clears-skinning", function()
	Mesh:RemoveBone(B3)
	return tostring(table.find(Mesh:GetVertexBones(Vertex), B3) ~= nil) .. " " .. set(Mesh:GetBones())
end)

-- FACS: none on a new mesh
check("facs-poses-empty", function()
	return #Mesh:GetFacsPoses() .. " " .. #Mesh:GetFacsCorrectivePoses()
end)
-- SetFacsPose: "All referenced bones must be virtual (non-virtual bones throw an error). This replaces any previously
-- defined pose for the given action unit." b2 is virtual, b1 is not
check("set-facs-pose", function()
	Mesh:SetFacsPose(Facs.JawDrop, { B2 }, { CFrame.new(0, -1, 0) })
	local Bones, Frames = Mesh:GetFacsPose(Facs.JawDrop)
	return set(Mesh:GetFacsPoses()) .. " / " .. ordered(Bones) .. " " .. cf(Frames[1])
end)
check("set-facs-pose-replaces", function()
	Mesh:SetFacsPose(Facs.JawDrop, { B2 }, { CFrame.new(0, -2, 0) })
	local Bones, Frames = Mesh:GetFacsPose(Facs.JawDrop)
	return ordered(Bones) .. " " .. cf(Frames[1])
end)
throws("set-facs-pose-non-virtual-throws", function()
	Mesh:SetFacsPose(Facs.Pucker, { B1 }, { CFrame.new(0, 1, 0) })
end)
-- SetFacsBonePose: one bone of one action unit's pose
check("set-facs-bone-pose", function()
	Mesh:SetFacsBonePose(Facs.Funneler, B2, CFrame.new(1, 0, 0))
	local Bones, Frames = Mesh:GetFacsPose(Facs.Funneler)
	return set(Mesh:GetFacsPoses()) .. " / " .. ordered(Bones) .. " " .. cf(Frames[1])
end)
-- "using LeftCheekPuff and RightEyeClosed together in a corrective pose is not currently possible"; SetFacsCorrectivePose
-- "Throws if the action combination is not a valid corrective"
throws("corrective-left-right-throws", function()
	Mesh:SetFacsCorrectivePose({ Facs.LeftCheekPuff, Facs.RightEyeClosed }, { B2 }, { CFrame.new(0, 1, 0) })
end)
Mesh:Destroy()
