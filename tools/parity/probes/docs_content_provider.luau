-- ContentProvider as Roblox's reference states it (expected/docs_content_provider.txt names the pages): BaseUrl and
-- RequestQueueSize (a string and a non-negative integer, both read-only), GetAssetFetchStatus of content the engine never
-- tried to load (None), GetAssetFetchStatusChangedSignal and AssetFetchFailed as signals, the encryption-key registry
-- (ListEncryptedAssets gaining a registered asset, not the default key, and losing it when unregistered; unregistering an
-- unknown asset having no effect; an invalid asset ID throwing), and PreloadAsync with nothing to load
-- members: ContentProvider.BaseUrl, ContentProvider.RequestQueueSize, ContentProvider:GetAssetFetchStatus
-- members: ContentProvider:ListEncryptedAssets, ContentProvider:RegisterEncryptedAsset, ContentProvider:UnregisterEncryptedAsset
-- members: ContentProvider:RegisterDefaultEncryptionKey, ContentProvider:PreloadAsync
-- not counted (only type, existence, no-error or a read-back): ContentProvider:GetAssetFetchStatusChangedSignal, ContentProvider.AssetFetchFailed, ContentProvider:UnregisterDefaultEncryptionKey
local ContentProvider = game:GetService("ContentProvider")

local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local function throws(Label, Call)
	print(Label .. " " .. tostring(not pcall(Call)))
end

-- BaseUrl: a string property, read-only; RequestQueueSize: "the number of items in the ContentProvider request queue", an
-- int, read-only
check("base-url-type", function()
	return typeof(ContentProvider.BaseUrl)
end)
throws("base-url-write-throws", function()
	ContentProvider.BaseUrl = "https://example.com/"
end)
check("request-queue-size", function()
	local Size = ContentProvider.RequestQueueSize
	return typeof(Size) .. " " .. tostring(Size >= 0 and Size == math.floor(Size))
end)
throws("request-queue-size-write-throws", function()
	ContentProvider.RequestQueueSize = 5
end)

-- AssetFetchStatus.None: "The engine has no information about this asset. The engine never tried to load it."
check("fetch-status-never-loaded", function()
	local Status = ContentProvider:GetAssetFetchStatus("rbxassetid://987654321012345")
	return tostring(Status.EnumType == Enum.AssetFetchStatus) .. " " .. Status.Name
end)
-- "A signal that fires when the Enum.AssetFetchStatus of the provided content changes"
check("fetch-status-signal", function()
	local Signal = ContentProvider:GetAssetFetchStatusChangedSignal("rbxassetid://987654321012345")
	local Connection = Signal:Connect(function() end)
	local Line = typeof(Signal) .. " " .. typeof(Connection)
	Connection:Disconnect()
	return Line
end)
check("asset-fetch-failed-type", function()
	return typeof(ContentProvider.AssetFetchFailed)
end)

-- the key registry: ListEncryptedAssets has "every asset ID that currently has an encryption key registered"; "The default
-- key ... is not included"; UnregisterEncryptedAsset: "If no key is registered for the asset, the call has no effect"
local Before
check("list-encrypted-type", function()
	local List = ContentProvider:ListEncryptedAssets()
	Before = #List
	return typeof(List)
end)
check("register-encrypted-asset", function()
	ContentProvider:RegisterEncryptedAsset("rbxassetid://987654321012346", "probe-key")
	return #ContentProvider:ListEncryptedAssets() - Before
end)
check("register-default-key", function()
	ContentProvider:RegisterDefaultEncryptionKey("probe-default-key")
	return #ContentProvider:ListEncryptedAssets() - Before
end)
check("unregister-default-key", function()
	ContentProvider:UnregisterDefaultEncryptionKey()
	return #ContentProvider:ListEncryptedAssets() - Before
end)
check("unregister-encrypted-asset", function()
	ContentProvider:UnregisterEncryptedAsset("rbxassetid://987654321012346")
	return #ContentProvider:ListEncryptedAssets() - Before
end)
check("unregister-unknown-asset", function()
	ContentProvider:UnregisterEncryptedAsset("rbxassetid://987654321012347")
	return #ContentProvider:ListEncryptedAssets() - Before
end)
-- "The method throws an error if assetId isn't a valid asset ID"
throws("register-invalid-asset-throws", function()
	ContentProvider:RegisterEncryptedAsset("not an asset id", "probe-key")
end)

-- PreloadAsync: "For each requested asset, the callback function runs"; a Folder links to no content, so it never runs
check("preload-empty", function()
	ContentProvider:PreloadAsync({})
	return "returned"
end)
check("preload-no-content", function()
	local Calls = 0
	ContentProvider:PreloadAsync({ Instance.new("Folder") }, function()
		Calls += 1
	end)
	return Calls
end)
