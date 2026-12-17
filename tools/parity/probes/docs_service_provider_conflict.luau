-- What Roblox's reference states of FindService of a class that is no service
-- (expected/docs_service_provider_conflict.txt names the page), kept apart from docs_service_provider.luau: an older
-- measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: ServiceProvider:FindService
-- "If className is not a valid service name, the method throws an error"
print("find-not-a-service-ok " .. tostring((pcall(game.FindService, game, "Part"))))
