-- parity: loopback web
-- The avatar catalog's searches and the avatar rules, as Roblox's reference states them (expected/loopback/docs_web_catalog.txt names the
-- pages).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: AvatarEditorService:SearchCatalogAsync, AvatarEditorService:GetItemDetailsAsync, AvatarEditorService:GetBatchItemDetailsAsync
-- members: AvatarEditorService:GetBundlesByAssetIdAsync, AvatarEditorService:CheckApplyDefaultClothingAsync
-- members: AvatarEditorService:ConformToAvatarRulesAsync, CatalogSearchParams.SearchKeyword, CatalogSearchParams.CreatorName
--- client
local Editor = game:GetService("AvatarEditorService")
local Asset, Bundle = Enum.AvatarItemType.Asset, Enum.AvatarItemType.Bundle
local function Search(Label, Set)
	local Params = CatalogSearchParams.new()
	for Name, Value in Set do
		Params[Name] = Value
	end
	local Names = {}
	for _, Item in Editor:SearchCatalogAsync(Params):GetCurrentPage() do
		table.insert(Names, Item.Name)
	end
	if Set.SortType == nil then
		table.sort(Names)
	end
	print("search", Label, #Names, if #Names == 0 then "none" else table.concat(Names, ", "))
end
-- "The keyword to search for catalog results with."; "Whether off sale items should be included in the results.", false by default
Search("keyword", { SearchKeyword = "Crown" })
Search("off sale too", { SearchKeyword = "Crown", IncludeOffSale = true })
-- "The minimum item price to search for.", "The maximum item price to search for."
Search("price", { MinPrice = 20, MaxPrice = 50 })
-- "An array containing Enum.AvatarAssetType values to filter the search by.", "An array containing Enum.BundleType values"
Search("hats", { AssetTypes = { Enum.AvatarAssetType.Hat } })
Search("bodies", { BundleTypes = { Enum.BundleType.BodyParts } })
-- "Search for items with the given creator name. Specify whether to search users, groups, or both with CatalogSearchParams.CreatorType."
Search("creator", { CreatorName = "FakeMaker" })
Search("creator as a group", { CreatorName = "FakeMaker", CreatorType = Enum.CreatorTypeFilter.Group })
Search("creator id", { CreatorId = 970000001, CreatorType = Enum.CreatorTypeFilter.Group })
-- "Searching by CatalogSearchParams.CreatorId with Enum.CreatorTypeFilter.All results in a HTTP 400 Bad Request error."
local Wrong = CatalogSearchParams.new()
Wrong.CreatorId = 970000001
print("creator id of any type", (pcall(Editor.SearchCatalogAsync, Editor, Wrong)))
-- "Sorts catalog results from the highest price to the lowest price.", "from the lowest price to the highest price"
Search("dear first", { AssetTypes = { Enum.AvatarAssetType.Hat, Enum.AvatarAssetType.Shirt }, SortType = Enum.CatalogSortType.PriceHighToLow })
Search("cheap first", { AssetTypes = { Enum.AvatarAssetType.Hat, Enum.AvatarAssetType.Shirt }, SortType = Enum.CatalogSortType.PriceLowToHigh })
-- "If CatalogSearchParams.SalesTypeFilter is set to the deprecated SalesTypeFilter.TimedOptions, no results are returned."
Search("timed", { SalesTypeFilter = Enum.SalesTypeFilter.TimedOptions })

-- Owned: "Whether the item is owned by the current user."
print("details", Editor:GetItemDetailsAsync(950000001, Bundle).Owned, Editor:GetItemDetailsAsync(950000002, Bundle).Owned, Editor:GetItemDetailsAsync(997000001, Asset).Name)
-- "You can request up to 100 item IDs per call. If `itemIds` contains more than 100 IDs, this method raises an error."
print("batch", #Editor:GetBatchItemDetailsAsync({ 997000001, 997000003 }, Asset), (pcall(Editor.GetBatchItemDetailsAsync, Editor, table.create(101, 997000001), Asset)))
-- "Returns a paginated list of bundles that contain the specified asset. Results are returned in ascending order by date created."
local Found = {}
for _, Item in Editor:GetBundlesByAssetIdAsync(997000009):GetCurrentPage() do
	table.insert(Found, Item.Name)
end
print("bundles", table.concat(Found, ", "))

-- "Default clothing is necessary if the HumanoidDescription does not currently have Shirt and Pants equipped and the body colors are too
-- similar."; "Returns `nil` if default clothing was not needed."
local function Dressed(Torso, Legs, Shirt, Pants)
	local Description = Instance.new("HumanoidDescription")
	Description.TorsoColor, Description.LeftLegColor, Description.RightLegColor = Torso, Legs, Legs
	Description.Shirt, Description.Pants = Shirt, Pants
	local Given = Editor:CheckApplyDefaultClothingAsync(Description)
	return if Given then `{Given ~= Description} {Given.Shirt} {Given.Pants}` else "nil"
end
local White, Black = Color3.new(1, 1, 1), Color3.new()
print("one colour", Dressed(White, White, 0, 0))
print("two colours", Dressed(White, Black, 0, 0))
print("dressed", Dressed(White, White, 5, 6))
-- "adjusts scale values, accessory counts, accessory adjustments, default clothing, and layered-clothing limits to comply with the platform
-- Avatar rules"; "A new HumanoidDescription that conforms to the platform Avatar rules." Checked here: the count of hats, which the
-- rules give as WearableAssetTypes' "MaxNumber" (2 in this profile), and the default clothing.
local Description = Instance.new("HumanoidDescription")
Description.HatAccessory = "1,2,3"
Description.TorsoColor, Description.LeftLegColor, Description.RightLegColor = White, White, White
local Conformed = Editor:ConformToAvatarRulesAsync(Description)
print("conformed", Conformed ~= Description, "hats", #string.split(Conformed.HatAccessory, ","), "clothes", Conformed.Shirt, Conformed.Pants)
