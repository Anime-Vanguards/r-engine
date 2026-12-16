-- Members of the script and service classes whose outcome on a client's game script the reference leaves open:
-- ModuleScript.Source at identity 2, RunContext on a LocalScript ("Only available for Scripts"), Actor:BindToMessage from a
-- script outside the Actor ("Only the scripts which are descendants of an Actor may bind"), Actor:SendMessage with no
-- binding, DataModel:IsLoaded and BindToClose on a client, LogService:GetLogHistoryAsync outside a Team Test,
-- CollectionService:CreateCollection's value, and the errors GetService and FindService raise. No expected file: it waits
-- for a Studio play test's client to record it.
-- members: ModuleScript.Source, BaseScript.RunContext, Actor:BindToMessage, Actor:BindToMessageParallel, Actor:SendMessage
-- members: DataModel:IsLoaded, DataModel:BindToClose, LogService:GetLogHistoryAsync, CollectionService:CreateCollection
-- members: ServiceProvider:GetService, ServiceProvider:FindService
P.sync()

local Module = Instance.new("ModuleScript")
print("module-source-read " .. P.try(function()
	return Module.Source
end))
print("module-source-write " .. P.try(function()
	Module.Source = "return 1"
end))
local Local = Instance.new("LocalScript")
print("local-run-context " .. P.try(function()
	Local.RunContext = Enum.RunContext.Client
	return Local.RunContext.Name
end))

local Actor = Instance.new("Actor")
Actor.Parent = workspace
print("actor-bind " .. P.try(function()
	return typeof(Actor:BindToMessage("DocsTopic", function() end))
end))
print("actor-bind-parallel " .. P.try(function()
	return typeof(Actor:BindToMessageParallel("DocsTopic", function() end))
end))
print("actor-send " .. P.try(function()
	Actor:SendMessage("DocsTopic", 1, "two")
end))
print("actor-send-function " .. P.try(function()
	Actor:SendMessage("DocsTopic", function() end)
end))
Actor:Destroy()

print("is-loaded " .. P.try(function()
	return game:IsLoaded()
end))
print("bind-to-close " .. P.try(function()
	game:BindToClose(function() end)
end))
print("log-history-async " .. P.try(function()
	return typeof(game:GetService("LogService"):GetLogHistoryAsync(User.fromId(0)))
end))
print("create-collection " .. P.try(function()
	return typeof(game:GetService("CollectionService"):CreateCollection("Part.DocsCollectionTag"))
end))
print("get-service-unknown " .. P.try(function()
	return game:GetService("DocsNoSuchService")
end))
print("find-service-unknown " .. P.try(function()
	return game:FindService("DocsNoSuchService")
end))
print("find-service-part " .. P.try(function()
	return game:FindService("Part")
end))
