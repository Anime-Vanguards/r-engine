-- The asset-loading methods' argument casts, checked before any request (InsertService:LoadAsset, LoadAssetVersion,
-- GetLatestAssetVersionAsync and AssetService:LoadAssetAsync with a string that is no number). The Studio harness runs no
-- asset-loading call: recorded with our own automation tool.
-- members: InsertService:LoadAsset, InsertService:LoadAssetVersion, InsertService:GetLatestAssetVersionAsync
-- members: AssetService:LoadAssetAsync
local AssetService = game:GetService("AssetService")
local InsertService = game:GetService("InsertService")

local function check(Label, Call)
	local Results = table.pack(pcall(Call))
	if Results[1] then
		local Out = {}
		for Index = 2, Results.n do
			local Value = Results[Index]
			table.insert(Out, if typeof(Value) == "Instance" then Value.ClassName else tostring(Value))
		end
		print(Label .. " ok " .. table.concat(Out, " "))
	else
		print(Label .. " error " .. P.err(Results[2]))
	end
end

-- casts checked before any request
check("insert-load-asset-cast", function()
	return InsertService:LoadAsset("not a number")
end)
check("insert-load-asset-version-cast", function()
	return InsertService:LoadAssetVersion("not a number")
end)
check("insert-latest-version-cast", function()
	return InsertService:GetLatestAssetVersionAsync("not a number")
end)
check("asset-load-asset-async-cast", function()
	return AssetService:LoadAssetAsync("not a number")
end)
