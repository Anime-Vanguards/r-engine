-- parity: loopback web
-- Product infos and audio metadata, as Roblox's reference states them (expected/loopback/docs_web_products.txt names the pages).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: MarketplaceService:GetProductInfoAsync, AssetService:GetAudioMetadataAsync
local Market, Assets = game:GetService("MarketplaceService"), game:GetService("AssetService")
-- "provides information about an asset, developer product, or pass based on the asset ID and the InfoType", whose default is Asset;
-- AssetId: "The asset ID if" the InfoType is Asset, ProductId: "The product ID if" it is Product (one id, two items)
local Asset = Market:GetProductInfoAsync(990000001)
local Product = Market:GetProductInfoAsync(990000001, Enum.InfoType.Product)
print("asset", Asset.Name, Asset.AssetId, Asset.PriceInRobux)
print("product", Product.Name, Product.ProductId, Product.PriceInRobux)
print("pass", Market:GetProductInfoAsync(990000002, Enum.InfoType.GamePass).Name)
-- "If an item with the given ID does not exist, this method throws an error."
print("no such asset", (pcall(Market.GetProductInfoAsync, Market, 990000002)))
print("no such pass", (pcall(Market.GetProductInfoAsync, Market, 990000001, Enum.InfoType.GamePass)))
-- "Array of dictionary tables in the same order as the request", AssetId (string); "Max batch size is 30."
for _, Ids in { { 990000011, 990000012 }, { 990000012, 990000011 } } do
	local Titles = {}
	for _, Info in Assets:GetAudioMetadataAsync(Ids) do
		table.insert(Titles, `{typeof(Info.AssetId)} {Info.AssetId} {Info.Title}`)
	end
	print("audio", table.concat(Titles, ", "))
end
print("30 and 31 ids", (pcall(Assets.GetAudioMetadataAsync, Assets, table.create(30, 990000011))), (pcall(Assets.GetAudioMetadataAsync, Assets, table.create(31, 990000011))))
