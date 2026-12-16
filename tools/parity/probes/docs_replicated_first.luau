-- ReplicatedFirst on a client as Roblox's reference states it (expected/docs_replicated_first.txt names the page):
-- RemoveDefaultLoadingScreen returns nothing, and the client's storage containers are the services the pages name
-- members: ReplicatedFirst:RemoveDefaultLoadingScreen
local ReplicatedFirst = game:GetService("ReplicatedFirst")

print("remove-loading-screen " .. P.try(function()
	return ReplicatedFirst:RemoveDefaultLoadingScreen()
end))
print("results " .. select("#", ReplicatedFirst:RemoveDefaultLoadingScreen()))
-- both containers are services a client reaches with GetService
print("services " .. ReplicatedFirst.ClassName .. " " .. game:GetService("ReplicatedStorage").ClassName)
