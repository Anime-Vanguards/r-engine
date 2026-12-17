-- CharacterMesh as Roblox's reference states it (expected/docs_character_mesh.txt names the pages): the three Content
-- properties default to empty Content (SourceType None), each stays in sync with its legacy int64 id (a Content from
-- an asset id sets the id; an id sets a Uri Content), and BodyPart takes the BodyPart items
-- members: CharacterMesh.BaseTextureContent, CharacterMesh.BaseTextureId, CharacterMesh.MeshContent
-- members: CharacterMesh.MeshId, CharacterMesh.OverlayTextureContent, CharacterMesh.OverlayTextureId
-- not counted (only type, existence, no-error or a read-back): CharacterMesh.BodyPart
local Mesh = Instance.new("CharacterMesh")
local Pairs = {
	{ "BaseTextureContent", "BaseTextureId", "base-texture" },
	{ "MeshContent", "MeshId", "mesh" },
	{ "OverlayTextureContent", "OverlayTextureId", "overlay-texture" },
}
for Index, Pair in Pairs do
	local ContentName, IdName, Key = Pair[1], Pair[2], Pair[3]
	-- "Defaults to empty Content."
	local Default = Mesh[ContentName]
	print(Key .. "-content-default " .. typeof(Default) .. " " .. Default.SourceType.Name)
	-- "Underlying storage for legacy <Id>: the two stay in sync."
	Mesh[ContentName] = Content.fromAssetId(1000 + Index)
	print(Key .. "-content-to-id " .. P.num(Mesh[IdName]))
	Mesh[IdName] = 2000 + Index
	print(Key .. "-id " .. P.num(Mesh[IdName]))
	print(Key .. "-id-to-content " .. Mesh[ContentName].SourceType.Name)
end

for _, Part in { Enum.BodyPart.Head, Enum.BodyPart.Torso, Enum.BodyPart.LeftArm, Enum.BodyPart.RightLeg } do
	Mesh.BodyPart = Part
	print("body-part " .. Mesh.BodyPart.Name)
end
