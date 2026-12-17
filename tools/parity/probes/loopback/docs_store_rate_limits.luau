-- parity: loopback
-- DataStoreService:SetRateLimitForRequestType's constraints as the reference's table states them: each request type takes a base
-- limit and a limit per player from 0 to the table's figure, and UpdateAsync and OnUpdate take none. Each line: the largest pair,
-- the base one past it, the player limit one past it, and a base of -1.
-- members: DataStoreService:SetRateLimitForRequestType, Enum.DataStoreRequestType.GetAsync, Enum.DataStoreRequestType.SetIncrementAsync
-- members: Enum.DataStoreRequestType.UpdateAsync, Enum.DataStoreRequestType.GetSortedAsync, Enum.DataStoreRequestType.SetIncrementSortedAsync
-- members: Enum.DataStoreRequestType.OnUpdate, Enum.DataStoreRequestType.ListAsync, Enum.DataStoreRequestType.GetVersionAsync
-- members: Enum.DataStoreRequestType.RemoveVersionAsync, Enum.DataStoreRequestType.StandardRead, Enum.DataStoreRequestType.StandardWrite
-- members: Enum.DataStoreRequestType.StandardList, Enum.DataStoreRequestType.StandardRemove, Enum.DataStoreRequestType.OrderedRead
-- members: Enum.DataStoreRequestType.OrderedWrite, Enum.DataStoreRequestType.OrderedRemove
--- server
local Stores = game:GetService("DataStoreService")
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#SetRateLimitForRequestType: "The `baseLimit` and `perPlayerLimit` have different constraints depending on the request type. See the table below for more information."
local function Set(Type, Base, PerPlayer)
	return if pcall(Stores.SetRateLimitForRequestType, Stores, Type, Base, PerPlayer) then "ok" else "error"
end
local function Row(Type, Base, PerPlayer)
	print(Type.Name .. " [0, " .. Base .. "] [0, " .. PerPlayer .. "]: " .. Set(Type, Base, PerPlayer) .. " " .. Set(Type, Base + 1, PerPlayer) .. " " .. Set(Type, Base, PerPlayer + 1) .. " " .. Set(Type, -1, PerPlayer))
end
Row(Enum.DataStoreRequestType.GetAsync, 60, 40)
Row(Enum.DataStoreRequestType.SetIncrementAsync, 60, 40)
Row(Enum.DataStoreRequestType.GetSortedAsync, 5, 2)
Row(Enum.DataStoreRequestType.SetIncrementSortedAsync, 30, 5)
Row(Enum.DataStoreRequestType.ListAsync, 5, 2)
Row(Enum.DataStoreRequestType.GetVersionAsync, 5, 2)
Row(Enum.DataStoreRequestType.RemoveVersionAsync, 5, 2)
Row(Enum.DataStoreRequestType.StandardRead, 10000, 200)
Row(Enum.DataStoreRequestType.StandardWrite, 10000, 200)
Row(Enum.DataStoreRequestType.StandardList, 10000, 200)
Row(Enum.DataStoreRequestType.StandardRemove, 10000, 200)
Row(Enum.DataStoreRequestType.OrderedRead, 10000, 200)
Row(Enum.DataStoreRequestType.OrderedWrite, 10000, 200)
Row(Enum.DataStoreRequestType.OrderedRemove, 10000, 200)
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#SetRateLimitForRequestType: "cannot be configured with this function. Calling this API with those request types will result in an error."
print("UpdateAsync: " .. Set(Enum.DataStoreRequestType.UpdateAsync, 1, 1))
print("OnUpdate: " .. Set(Enum.DataStoreRequestType.OnUpdate, 1, 1))
