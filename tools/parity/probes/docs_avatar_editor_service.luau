-- AvatarEditorService as Roblox's reference states it (expected/docs_avatar_editor_service.txt names the pages): the
-- GetAccessoryType mappings the page names (HairAccessory to Hair, ShirtAccessory to Shirt, animations and body parts to
-- Unknown), returned without yielding, and GetBatchItemDetailsAsync refusing more than 100 ids
-- members: AvatarEditorService:GetAccessoryType, AvatarEditorService:GetBatchItemDetailsAsync
local AvatarEditorService = game:GetService("AvatarEditorService")

-- "Enum.AvatarAssetType.HairAccessory maps to Enum.AccessoryType.Hair, and layered-clothing types such as
-- Enum.AvatarAssetType.ShirtAccessory map to Enum.AccessoryType.Shirt"
print("hair " .. tostring(AvatarEditorService:GetAccessoryType(Enum.AvatarAssetType.HairAccessory)))
print("shirt " .. tostring(AvatarEditorService:GetAccessoryType(Enum.AvatarAssetType.ShirtAccessory)))
-- "An Enum.AvatarAssetType that does not correspond to an accessory (for example, an animation or a body part) returns
-- Enum.AccessoryType.Unknown"
for _, Name in { "RunAnimation", "ClimbAnimation", "EmoteAnimation", "Torso", "LeftArm", "RightLeg" } do
	print("unknown-" .. Name .. " " .. tostring(AvatarEditorService:GetAccessoryType(Enum.AvatarAssetType[Name])))
end
-- "This method returns immediately; it does not yield": it runs where a yield is refused (a sort comparator)
local Line
table.sort({ 2, 1 }, function(A, B)
	if not Line then
		Line = P.try(function()
			return AvatarEditorService:GetAccessoryType(Enum.AvatarAssetType.HairAccessory)
		end)
	end
	return A < B
end)
print("no-yield " .. Line)

-- "You can request up to 100 item IDs per call. If itemIds contains more than 100 IDs, this method raises an error."
local Ids = {}
for Index = 1, 101 do
	Ids[Index] = Index
end
print("batch-over-100 " .. tostring((pcall(function()
	return AvatarEditorService:GetBatchItemDetailsAsync(Ids, Enum.AvatarItemType.Asset)
end))))
