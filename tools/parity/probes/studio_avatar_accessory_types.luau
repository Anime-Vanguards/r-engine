-- AvatarEditorService:GetAccessoryType for every Enum.AvatarAssetType (to be recorded in a Studio play test): the reference
-- names only HairAccessory, ShirtAccessory, animations and body parts; this lists the rest of the mapping
-- members: AvatarEditorService:GetAccessoryType
local AvatarEditorService = game:GetService("AvatarEditorService")
for _, Item in Enum.AvatarAssetType:GetEnumItems() do
	print(Item.Name .. " " .. P.try(function()
		return AvatarEditorService:GetAccessoryType(Item).Name
	end))
end
