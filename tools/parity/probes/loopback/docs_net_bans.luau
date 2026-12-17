-- parity: loopback
-- The ban methods as the reference states them: their limits, checked before any request, and a client's calls, which raise.
-- members: Players:BanAsync, Players:UnbanAsync, Players:GetBanHistoryAsync
local Players = game:GetService("Players")
local function Try(Label, Method, ...)
	print(Label .. ": " .. (if pcall((Players :: any)[Method], Players, ...) then "ok" else "error"))
end
--- server
local function Ban(Changes)
	local Config = { UserIds = { 900000001 }, Duration = 60, DisplayReason = "docs", PrivateReason = "docs" }
	for Key, Value in Changes do
		(Config :: any)[Key] = Value
	end
	return Config
end
local Many = {}
for Index = 1, 51 do
	Many[Index] = 900000000 + Index
end
P.player()
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BanAsync: "of players to be banned. Max size is `50`."
Try("BanAsync of 51 users", "BanAsync", Ban({ UserIds = Many }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BanAsync: "Permanent bans should have a value of `-1`. `0` and all other negative values are invalid."
Try("Duration 0", "BanAsync", Ban({ Duration = 0 }))
Try("Duration -2", "BanAsync", Ban({ Duration = -2 }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BanAsync: "`DisplayReason` can have a maximum length of 400 characters"
Try("DisplayReason of 401 characters", "BanAsync", Ban({ DisplayReason = string.rep("d", 401) }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BanAsync: "`PrivateReason` which can be up to 1000 characters"
Try("PrivateReason of 1001 characters", "BanAsync", Ban({ PrivateReason = string.rep("p", 1001) }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#UnbanAsync: "Max size is <code>50</code>."
Try("UnbanAsync of 51 users", "UnbanAsync", { UserIds = Many, ApplyToUniverse = true })
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetBanHistoryAsync: "This function call will only succeed on production servers and not on client devices or in Studio."
Try("GetBanHistoryAsync in Studio", "GetBanHistoryAsync", 900000001)
P.meet("done")
--- client
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#BanAsync: "this method may only be called on the backend experience server (client-side calls will result in an error)"
Try("BanAsync", "BanAsync", { UserIds = { 900000001 }, Duration = 60, DisplayReason = "docs", PrivateReason = "docs" })
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#UnbanAsync: "Client side calls will result in an error."
Try("UnbanAsync", "UnbanAsync", { UserIds = { 900000001 }, ApplyToUniverse = true })
Try("GetBanHistoryAsync", "GetBanHistoryAsync", 900000001)
P.meet("done")
