-- The data limits Roblox's data store guide states, on a server (a client can't reach a data store): the data store name, the
-- scope and the key name take at most 50 characters, a value at most 4,194,304 characters once serialized as JSON, and
-- user-defined metadata a key of at most 50 characters, a value of at most 250 and 300 characters in all. Each line says
-- whether the request goes through; the error texts are not documented and are left out.
local DSS = game:GetService("DataStoreService")
local function Try(Label, F)
	local Ok = pcall(F)
	print(Label .. ": " .. (if Ok then "ok" else "error"))
end
Try("data store name of 50 characters", function() DSS:GetDataStore(string.rep("n", 50)) end)
Try("data store name of 51 characters", function() DSS:GetDataStore(string.rep("n", 51)) end)
Try("scope of 50 characters", function() DSS:GetDataStore("limits", string.rep("s", 50)) end)
Try("scope of 51 characters", function() DSS:GetDataStore("limits", string.rep("s", 51)) end)
local Store = DSS:GetDataStore("limits")
Try("SetAsync key of 50 characters", function() Store:SetAsync(string.rep("k", 50), 1) end)
Try("SetAsync key of 51 characters", function() Store:SetAsync(string.rep("k", 51), 1) end)
-- (a string of n characters serializes to n + 2: its quotes)
Try("SetAsync value serialized to 4,194,304 characters", function() Store:SetAsync("big", string.rep("v", 4194302)) end)
Try("SetAsync value serialized to 4,194,305 characters", function() Store:SetAsync("big", string.rep("v", 4194303)) end)
local function WithMetadata(Metadata)
	return function()
		local Options = Instance.new("DataStoreSetOptions")
		Options:SetMetadata(Metadata)
		Store:SetAsync("meta", 1, nil, Options)
	end
end
Try("metadata key of 50 characters", WithMetadata({ [string.rep("m", 50)] = "x" }))
Try("metadata key of 51 characters", WithMetadata({ [string.rep("m", 51)] = "x" }))
Try("metadata value of 250 characters", WithMetadata({ a = string.rep("x", 250) }))
Try("metadata value of 251 characters", WithMetadata({ a = string.rep("x", 251) }))
Try("metadata of 4 pairs, 440 characters in all", WithMetadata({ aaaaaaaaa1 = string.rep("x", 100), aaaaaaaaa2 = string.rep("x", 100), aaaaaaaaa3 = string.rep("x", 100), aaaaaaaaa4 = string.rep("x", 100) }))
