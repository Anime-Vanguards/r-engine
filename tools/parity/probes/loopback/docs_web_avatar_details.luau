-- parity: loopback web
-- AvatarEditorService's rules, outfit details and recommendations as Roblox's reference states them
-- (expected/loopback/docs_web_avatar_details.txt names the page): the fields each answer has, an outfit's own id and its body
-- colours as Color3s, a recommendation by the context asset unless it has none, then by the asset type, and a bundle's items
-- saying whether the player owns each.
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: AvatarEditorService:GetAvatarRulesAsync, AvatarEditorService:GetOutfitDetailsAsync
-- members: AvatarEditorService:GetRecommendedAssetsAsync, AvatarEditorService:GetRecommendedBundlesAsync
local function Keys(Table)
	local List = {}
	for Key in Table do
		table.insert(List, tostring(Key))
	end
	table.sort(List)
	return table.concat(List, " ")
end
--- server
P.player()
P.meet("done")
--- client
local Editor = game:GetService("AvatarEditorService")

-- "The returned table includes the following fields": PlayerAvatarTypes, Scales, WearableAssetTypes (MaxNumber, Id, Name),
-- BodyColorsPalette, BasicBodyColorsPalette, MinimumDeltaEBodyColorDifference, ProportionsAndBodyTypeEnabledForUser,
-- DefaultClothingAssetLists (DefaultShirtAssetIds, DefaultPantAssetIds), BundlesEnabledForUser, EmotesEnabledForUser
local Rules = Editor:GetAvatarRulesAsync()
print("rules", Keys(Rules))
print("rules wearable", Keys(Rules.WearableAssetTypes[1]))
print("rules clothing", Keys(Rules.DefaultClothingAssetLists))
print("rules flags", typeof(Rules.ProportionsAndBodyTypeEnabledForUser), typeof(Rules.BundlesEnabledForUser), typeof(Rules.EmotesEnabledForUser))

-- "returns the outfit details for the given outfit": Assets (AssetType with Id and Name, CurrentVersionId, Id, Name,
-- SupportsHeadShapes), BodyColors ("HeadColor": Color3(204, 142, 105), ...), Id, IsEditable, Name, OutfitType, PlayerAvatarType,
-- Scale (BodyType, Depth, Head, Height, Proportion, Width)
local Details = Editor:GetOutfitDetailsAsync(995000001)
print("outfit", Keys(Details))
print("outfit id", Details.Id == 995000001)
print("outfit asset", Keys(Details.Assets[1]), "/", Keys(Details.Assets[1].AssetType))
print("outfit colors", Keys(Details.BodyColors), typeof(Details.BodyColors.HeadColor), typeof(Details.BodyColors.TorsoColor))
print("outfit scale", Keys(Details.Scale))

-- "a list of recommended assets based on a given Enum.AssetType and asset ID": each with Item (AssetId, Name, Price,
-- PremiumPrice), Creator (CreatorId, CreatorType, Name) and Product (Id, PriceInRobux, IsForSale, IsResellable, IsLimited,
-- IsLimitedUnique, TotalPrivateSales, OffsaleDeadline, IsFree); assetType "Only affects the response when item based
-- recommendations don't exist for the given contextAssetId"
local function Assets(List)
	local Ids = {}
	for _, Entry in List do
		table.insert(Ids, string.format("%.0f", Entry.Item.AssetId))
	end
	return `{#List}: {table.concat(Ids, " ")}`
end
local ByAsset = Editor:GetRecommendedAssetsAsync(Enum.AvatarAssetType.Hat, 997000001)
print("assets by asset", Assets(ByAsset))
print("assets entry", Keys(ByAsset[1]), "/", Keys(ByAsset[1].Item), "/", Keys(ByAsset[1].Creator), "/", Keys(ByAsset[1].Product))
print("assets other type same asset", Assets(Editor:GetRecommendedAssetsAsync(Enum.AvatarAssetType.Shirt, 997000001)))
print("assets by type", Assets(Editor:GetRecommendedAssetsAsync(Enum.AvatarAssetType.Shirt, 997000003)))
print("assets no context", Assets(Editor:GetRecommendedAssetsAsync(Enum.AvatarAssetType.Hat)))

-- "a list of recommended bundles for a given bundle id": Id, Name, Description, BundleType, Items (Owned, Id, Name, Type,
-- AssetType, SupportsHeadShapes), Creator (Id, Name, Type), Product (Id, Type, IsPublicDomain, IsForSale, PriceInRobux,
-- PremiumPricing with PremiumDiscountPercentage and PremiumPriceInRobux); GetItemDetailsAsync's Owned: "Whether the item is
-- owned by the current user"
local Bundles = Editor:GetRecommendedBundlesAsync(950000002)
print("bundles", #Bundles, Keys(Bundles[1]))
print("bundles item", Keys(Bundles[1].Items[1]), "/", Keys(Bundles[1].Creator), "/", Keys(Bundles[1].Product), "/", Keys(Bundles[1].Product.PremiumPricing))
local Owned = {}
for _, Item in Bundles[1].Items do
	table.insert(Owned, string.format("%.0f %s", Item.Id, tostring(Item.Owned)))
end
print("bundles owned", table.concat(Owned, ", "))
P.meet("done")
