-- The items of two enums no property selects any more, as a script sees them: ReplicateInstanceDestroySetting ("This enum has no
-- effect": its Workspace property was removed) and MembershipType's legacy Builders Club tiers ("retained only for backward
-- compatibility"). Each item's Name, Value, EnumType, tostring, place in GetEnumItems, FromName and FromValue, and how it compares;
-- and that Workspace has no ReplicateInstanceDestroySetting any more. No player's membership is read. Every line is a lookup or the
-- Workspace's own member, so it tests the enum system and none of these items.
-- not counted (only lookups of the item: nothing selects it): Enum.ReplicateInstanceDestroySetting.Default, Enum.ReplicateInstanceDestroySetting.Disabled, Enum.ReplicateInstanceDestroySetting.Enabled
-- not counted (only lookups of the item: no account holds one): Enum.MembershipType.BuildersClub, Enum.MembershipType.TurboBuildersClub, Enum.MembershipType.OutrageousBuildersClub
local function Items(Enum_, Names)
	local All = Enum_:GetEnumItems()
	for _, Name in Names do
		print(tostring(Enum_) .. "." .. Name .. " " .. P.try(function()
			local Item = (Enum_ :: any)[Name]
			return Item.Name, Item.Value, Item.EnumType == Enum_, tostring(Item), typeof(Item), table.find(All, Item), #All
		end))
		print(tostring(Enum_) .. "." .. Name .. " from " .. P.try(function()
			local Item = (Enum_ :: any)[Name]
			return Enum_:FromName(Name) == Item, Enum_:FromValue(Item.Value) == Item, Item == Item, Item ~= All[1] or Item == All[1], Item:IsA(tostring(Enum_))
		end))
	end
end
Items(Enum.ReplicateInstanceDestroySetting, { "Default", "Disabled", "Enabled" })
Items(Enum.MembershipType, { "BuildersClub", "TurboBuildersClub", "OutrageousBuildersClub" })
print("membership order " .. P.try(function()
	local Names = {}
	for _, Item in Enum.MembershipType:GetEnumItems() do
		table.insert(Names, Item.Name .. "=" .. Item.Value)
	end
	return table.concat(Names, " ")
end))
print("workspace property " .. P.try(function()
	return (workspace :: any).ReplicateInstanceDestroySetting
end))
print("cross compare " .. P.try(function()
	return Enum.MembershipType.BuildersClub == Enum.ReplicateInstanceDestroySetting.Disabled, Enum.MembershipType.BuildersClub.Value == Enum.ReplicateInstanceDestroySetting.Disabled.Value
end))
