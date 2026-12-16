-- DataModel's properties on a client as Roblox's reference states them (expected/docs_data_model.txt names the page):
-- Workspace and RunService always pointing at their services, MatchmakingType Default on every client, ServerRegion empty
-- in client contexts
-- members: DataModel.Workspace, DataModel.RunService, DataModel.MatchmakingType, DataModel.ServerRegion

-- "It always points to Workspace and will never be nil"
print("workspace " .. tostring(game.Workspace == workspace) .. " " .. tostring(game.Workspace ~= nil) .. " " .. game.Workspace.ClassName)
-- "Always points to RunService and is never nil"
print("run-service " .. tostring(game.RunService == game:GetService("RunService")) .. " " .. game.RunService.ClassName)
-- "it will be the Enum.MatchmakingType.Default value for all clients"
print("matchmaking " .. tostring(game.MatchmakingType == Enum.MatchmakingType.Default))
-- "Defaults to an empty string in Studio and client contexts"
print("server-region " .. string.format("%q", game.ServerRegion))
