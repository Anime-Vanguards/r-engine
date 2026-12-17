-- parity: loopback streaming=banning-off
-- The ban methods in a place whose Players.BanningEnabled is off (set in the Players properties window): each raises, naming the
-- property. UserIds is empty so that nobody is banned.
-- members: Players.BanningEnabled
local Players = game:GetService("Players")
local function Try(Label, Function, ...)
	local Results = table.pack(pcall(Function, ...))
	for Index = 1, Results.n do
		Results[Index] = tostring(Results[Index])
	end
	print(Label .. ": " .. table.concat(Results, " | "))
end
--- server
P.player()
P.meet("ready")
Try("BanAsync", Players.BanAsync, Players, { UserIds = {}, Duration = 60, DisplayReason = "docs", PrivateReason = "docs" })
Try("UnbanAsync", Players.UnbanAsync, Players, { UserIds = {} })
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
