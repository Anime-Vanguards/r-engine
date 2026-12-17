-- What Roblox's reference states of ListEncryptedAssets after a key is registered
-- (expected/docs_content_provider_conflict.txt names the page), kept apart from docs_content_provider.luau: an older
-- measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: ContentProvider:ListEncryptedAssets, ContentProvider:RegisterEncryptedAsset
-- members: ContentProvider:RegisterDefaultEncryptionKey, ContentProvider:UnregisterEncryptedAsset
local ContentProvider = game:GetService("ContentProvider")

local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local Before = #ContentProvider:ListEncryptedAssets()
-- ListEncryptedAssets has "every asset ID that currently has an encryption key registered"; "The default key ... is not
-- included"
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
ContentProvider:UnregisterEncryptedAsset("rbxassetid://987654321012346")
