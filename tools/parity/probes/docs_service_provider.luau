-- ServiceProvider's lookups as Roblox's reference states them (expected/docs_service_provider.txt names the page): GetService
-- returning the one instance of a service (RunService's name being "Run Service"), nil for a class that is not a service,
-- and FindService returning a created service, raising an error for a name that is not a service's
-- members: ServiceProvider:GetService, ServiceProvider:FindService
local RunService = game:GetService("RunService")

-- "can also be used for services that have unusual names, e.g. RunService's name is "Run Service""
print("run-service " .. RunService.ClassName .. " / " .. RunService.Name)
print("same-instance " .. tostring(game:GetService("RunService") == RunService))
print("workspace " .. tostring(game:GetService("Workspace") == workspace))
print("debris " .. game:GetService("Debris").ClassName)
print("replicated-storage " .. game:GetService("ReplicatedStorage").ClassName)
print("replicated-first " .. game:GetService("ReplicatedFirst").ClassName)
-- "This function will return nil if the className parameter is an existing class, but the class is not a service"
print("not-a-service " .. P.try(function()
	return game:GetService("Part")
end))
print("not-a-service-folder " .. P.try(function()
	return game:GetService("Folder")
end))
-- FindService: "Returns the service with the given class name only if it has already been created"
print("find-created " .. tostring(game:FindService("RunService") == RunService))
print("find-workspace " .. tostring(game:FindService("Workspace") == workspace))
-- "If className is not a valid service name, the method throws an error"
print("find-invalid-ok " .. tostring((pcall(game.FindService, game, "DocsNoSuchService"))))
print("find-not-a-service-ok " .. tostring((pcall(game.FindService, game, "Part"))))
