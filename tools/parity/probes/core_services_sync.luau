-- What a game script gets of CoreScriptSyncService, as core_services.luau asks of the other services Roblox keeps for its own scripts.
-- In a probe of its own, as the engine reference does not list it.
local function Kind(Value)
	return typeof(Value)
end
for _, Name in { "CoreScriptSyncService" } do
	local Ok, Service = pcall(game.GetService, game, Name)
	if not Ok then
		print(Name .. " get-error " .. P.err(Service))
		print(Name .. " find " .. P.try(function()
			return Kind(game:FindService(Name))
		end))
		continue
	end
	print(Name .. " get " .. Kind(Service) .. " | name " .. P.try(function()
		return Service.Name
	end) .. " | class " .. P.try(function()
		return Service.ClassName
	end) .. " | tostring " .. P.try(tostring, Service) .. " | parent " .. P.try(function()
		return Service.Parent == game
	end) .. " | child " .. P.try(function()
		return Kind(Service:FindFirstChild("NoSuchChild"))
	end) .. " | isa " .. P.try(function()
		return Service:IsA("Instance")
	end) .. " | missing " .. P.try(function()
		return Service.NoSuchMember
	end))
end
print("sync-path " .. P.try(function()
	return game:GetService("CoreScriptSyncService"):GetScriptFilePath(Instance.new("ModuleScript"))
end))
print("jest-probe " .. P.try(function()
	local Service = game:GetService("CoreScriptSyncService")
	local _ = Service.Name
	return Kind(Service)
end))
