-- CatalogSearchParams as Roblox's reference states it: the blank constructor's defaults (prices 0 to 2147483647,
-- Relevance, AllTime, no category, all sales types, no bundle types, off-sale items left out, all creator types,
-- creator ID 0, limit 30), the page's example setting the keyword, prices and bundle types, and the BundleTypes and
-- AssetTypes tables it returns being read-only
-- members: CatalogSearchParams.new, CatalogSearchParams.MinPrice
-- members: CatalogSearchParams.MaxPrice, CatalogSearchParams.SortType, CatalogSearchParams.SortAggregation
-- members: CatalogSearchParams.CategoryFilter, CatalogSearchParams.SalesTypeFilter, CatalogSearchParams.BundleTypes
-- members: CatalogSearchParams.AssetTypes, CatalogSearchParams.IncludeOffSale
-- members: CatalogSearchParams.CreatorType, CatalogSearchParams.CreatorId, CatalogSearchParams.Limit
-- not counted (only type, existence, no-error or a read-back): CatalogSearchParams.SearchKeyword, CatalogSearchParams.CreatorName
local Params = CatalogSearchParams.new()
print("new-type " .. typeof(Params))
-- the page's stated defaults
print("min-price-default " .. P.num(Params.MinPrice))
print("max-price-default " .. P.num(Params.MaxPrice))
print("sort-type-default " .. Params.SortType.Name)
print("sort-aggregation-default " .. Params.SortAggregation.Name)
print("category-filter-default " .. Params.CategoryFilter.Name)
print("sales-type-filter-default " .. Params.SalesTypeFilter.Name)
print("bundle-types-default " .. P.num(#Params.BundleTypes))
print("include-off-sale-default " .. tostring(Params.IncludeOffSale))
print("creator-type-default " .. Params.CreatorType.Name)
print("creator-id-default " .. P.num(Params.CreatorId))
-- "Defaults to 30"
print("limit-default " .. P.num(Params.Limit))

-- the page's example
Params.SearchKeyword = "Test"
Params.MinPrice = 5000
Params.MaxPrice = 10000
Params.BundleTypes = { Enum.BundleType.Animations, Enum.BundleType.BodyParts }
print("search-keyword " .. Params.SearchKeyword)
print("prices " .. P.num(Params.MinPrice) .. " " .. P.num(Params.MaxPrice))
local Types = Params.BundleTypes
local Names = {}
for _, Value in Types do
	table.insert(Names, Value.Name)
end
table.sort(Names)
print("bundle-types " .. P.num(#Types) .. " " .. table.concat(Names, ","))
-- "the returned table will be read-only": table.insert "would not work because the table is read only"
print("bundle-types-read-only " .. tostring(not pcall(table.insert, Types, Enum.BundleType.Animations)) .. " " .. P.num(#Params.BundleTypes))
Params.AssetTypes = { Enum.AvatarAssetType.Hat }
local Assets = Params.AssetTypes
print("asset-types " .. P.num(#Assets) .. " " .. Assets[1].Name)
print("asset-types-read-only " .. tostring(not pcall(table.insert, Assets, Enum.AvatarAssetType.Shirt)) .. " " .. P.num(#Params.AssetTypes))
-- the other members take what is written
Params.SortType = Enum.CatalogSortType.MostFavorited
Params.SortAggregation = Enum.CatalogSortAggregation.PastWeek
Params.CategoryFilter = Enum.CatalogCategoryFilter.Featured
Params.SalesTypeFilter = Enum.SalesTypeFilter.Premium
Params.IncludeOffSale = true
Params.CreatorName = "Roblox"
Params.CreatorType = Enum.CreatorTypeFilter.Group
Params.CreatorId = 0
Params.Limit = 120
print("sort " .. Params.SortType.Name .. " " .. Params.SortAggregation.Name)
print("filters " .. Params.CategoryFilter.Name .. " " .. Params.SalesTypeFilter.Name .. " " .. tostring(Params.IncludeOffSale))
print("creator " .. Params.CreatorName .. " " .. Params.CreatorType.Name .. " " .. P.num(Params.CreatorId))
print("limit " .. P.num(Params.Limit))
