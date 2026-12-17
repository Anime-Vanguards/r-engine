-- Content as Roblox's reference states it: Content.none's None source type with nil Uri and Object, fromUri's Uri
-- source type and string (an empty URI giving none), fromAssetId's rbxassetid:// URI (0 giving none, non-finite IDs
-- throwing), and fromObject's Object source type (nil throwing)
-- (fromAssetId of 0, and fromObject of an Instance: docs_content_conflict.luau)
-- members: Content.none, Content.fromUri, Content.SourceType, Content.Uri
local function Describe(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri) .. " " .. (if Value.Object == nil then "nil" else "object")
end

-- "An empty Content value with SourceType of None"; Uri and Object are nil unless their source type is set
print("none " .. Describe(Content.none))
print("none-type " .. typeof(Content.none))
-- "SourceType will be Uri, and Uri will contain a non-nil string value"
print("from-uri " .. Describe(Content.fromUri("rbxassetid://123")))
print("from-uri-http " .. Describe(Content.fromUri("rbxasset://textures/face.png")))
-- "If uri is empty, Content.none will be returned instead"
print("from-uri-empty " .. Describe(Content.fromUri("")))
-- "equivalent to calling Content.fromUri("rbxassetid://" .. tostring(assetId))"
print("from-asset-id " .. Describe(Content.fromAssetId(123)))
print("from-asset-id-large " .. Describe(Content.fromAssetId(9876543210)))
-- "Throws if assetId is non-finite, for example math.huge() or 0/0"
print("from-asset-id-huge-throws " .. tostring(not pcall(Content.fromAssetId, math.huge)))
print("from-asset-id-nan-throws " .. tostring(not pcall(Content.fromAssetId, 0 / 0)))
print("from-asset-id-negative-huge-throws " .. tostring(not pcall(Content.fromAssetId, -math.huge)))
-- "Throws if object is nil"
print("from-object-nil-throws " .. tostring(not pcall(Content.fromObject, nil)))
