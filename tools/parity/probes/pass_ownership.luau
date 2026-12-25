-- What MarketplaceService:GetPassOwnershipAsync answers for a pass the player doesn't have, and what it asks of its player (asks Roblox's
-- web: recorded online, signed out). A pass the player has: probes/loopback/docs_web_ownership.luau.
do
	P.sync()
	local Market = game:GetService("MarketplaceService")
	local Player = game:GetService("Players").LocalPlayer or game:GetService("Players"):GetPlayers()[1] or (Context and Context.Join())
	local function Try(Label, ...)
		local Fine, Answer = pcall(Market.GetPassOwnershipAsync, Market, ...)
		if not Fine then
			print(Label, "raises", Answer)
			return
		end
		local Fields = {}
		for Key, Value in Answer do
			table.insert(Fields, `{Key} {typeof(Value)} {Value}`)
		end
		table.sort(Fields)
		print(Label, table.concat(Fields, ", "))
	end
	for _, Id in { 1, 2, 0, -1, 1.5 } do
		Try(`pass {Id}`, Player, Id)
	end
	Try("a pass as text", Player, "1")
	Try("one argument more", Player, 1, true)
	Try("no pass", Player)
	Try("no player", nil, 1)
	Try("a number for the player", 1, 1)
	Try("the Workspace for the player", workspace, 1)
	Try("a Folder for the player", Instance.new("Folder"), 1)
end
