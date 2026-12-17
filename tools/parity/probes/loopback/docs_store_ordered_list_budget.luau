-- parity: loopback
-- The OrderedList request type as the reference states it: it takes a rate limit, and its request budget reads 0.
-- members: Enum.DataStoreRequestType.OrderedList, DataStoreService:GetRequestBudgetForRequestType
--- server
local Stores = game:GetService("DataStoreService")
-- docs: https://create.roblox.com/docs/reference/engine/enums/DataStoreRequestType: "with this enum will return`0`."
print("GetRequestBudgetForRequestType(OrderedList): " .. P.num(Stores:GetRequestBudgetForRequestType(Enum.DataStoreRequestType.OrderedList)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#SetRateLimitForRequestType: "| OrderedList             | [0, 10000]            | [0, 200]                   |"
local function Set(Base, PerPlayer)
	return if pcall(Stores.SetRateLimitForRequestType, Stores, Enum.DataStoreRequestType.OrderedList, Base, PerPlayer) then "ok" else "error"
end
print("OrderedList [0, 10000] [0, 200]: " .. Set(10000, 200) .. " " .. Set(10001, 200) .. " " .. Set(10000, 201) .. " " .. Set(-1, 200))
