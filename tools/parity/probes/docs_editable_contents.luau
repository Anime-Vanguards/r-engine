-- What an EditableMesh and an EditableImage keep and let go, as Roblox's reference states it (expected/docs_editable_contents.txt names
-- the pages): a corrective FACS pose reads back its bones and their CFrames, and Destroy "destroys the contents ..., immediately
-- reclaiming used memory"
-- members: EditableMesh:GetFacsCorrectivePose, EditableMesh:Destroy, EditableImage:Destroy
local AssetService = game:GetService("AssetService")
local Facs = Enum.FacsActionUnit
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Mesh = AssetService:CreateEditableMesh()
local Bone = Mesh:AddBone({ Name = "Jaw", CFrame = CFrame.identity, Virtual = true })
local Other = Mesh:AddBone({ Name = "Lip", CFrame = CFrame.identity, Virtual = true })
for _, Action in { Facs.JawDrop, Facs.Pucker } do
	Mesh:SetFacsPose(Action, { Bone }, { CFrame.new(0, -1, 0) })
end
-- "Returns bone IDs and bone CFrames for all bones in a specific FACS corrective pose"
Show("corrective-pose", function()
	Mesh:SetFacsCorrectivePose({ Facs.JawDrop, Facs.Pucker }, { Bone, Other }, { CFrame.new(0, -2, 0), CFrame.new(0, 0, 3) })
	local Bones, Frames = Mesh:GetFacsCorrectivePose({ Facs.JawDrop, Facs.Pucker })
	local Lines = {}
	for At, Id in Bones do
		table.insert(Lines, (if Id == Bone then "jaw" elseif Id == Other then "lip" else "?") .. ` {Frames[At].Position}`)
	end
	table.sort(Lines)
	return table.concat(Lines, " / ")
end)
Show("corrective-poses", function()
	return #Mesh:GetFacsCorrectivePoses()
end)

-- "Destroys the contents of the mesh": what it held is not there to read any more
Mesh:AddVertex(Vector3.new(1, 2, 3))
local function Held(Function)
	local Ok, Value = pcall(Function)
	return Ok and Value > 0
end
Show("mesh-destroyed", function()
	local Before = Held(function()
		return #Mesh:GetVertices()
	end)
	Mesh:Destroy()
	return `{Before} {Held(function()
		return #Mesh:GetVertices()
	end)}`
end)
local Size = Vector2.new(8, 8)
local Image = AssetService:CreateEditableImage({ Size = Size })
Image:DrawRectangle(Vector2.zero, Size, Color3.new(1, 1, 1), 0, Enum.ImageCombineType.Overwrite)
Show("image-destroyed", function()
	local function Lit()
		return Held(function()
			return buffer.readu8(Image:ReadPixelsBuffer(Vector2.new(4, 4), Vector2.one), 0)
		end)
	end
	local Before = Lit()
	Image:Destroy()
	return `{Before} {Lit()}`
end)
