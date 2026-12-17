-- What Roblox's reference states of fromAssetId of 0, and fromObject of an Instance (expected/docs_content_conflict.txt
-- names the page), kept apart from docs_content.luau: an older measurement kept by r-engine's tests disagrees, so
-- r-engine stays as it is until Studio is recorded.
-- members: Content.fromAssetId, Content.fromObject, Content.Object
local function Describe(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri) .. " " .. (if Value.Object == nil then "nil" else "object")
end
-- "If assetId is 0, Content.none will be returned instead"
print("from-asset-id-zero " .. Describe(Content.fromAssetId(0)))
-- "SourceType will be Object, and Object will contain a non-nil Object reference"
-- (a Folder is an Instance, and Instance inherits from Object)
local Target = Instance.new("Folder")
local Ok, FromObject = pcall(Content.fromObject, Target)
print("from-object " .. (if Ok then Describe(FromObject) else "error"))
print("from-object-same " .. tostring(Ok and FromObject.Object == Target))
