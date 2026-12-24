-- TeleportService:GetArrivingTeleportGui on a client that did not arrive by a teleport: what it returns (how many values, of what
-- type), again after SetTeleportGui, and that it neither yields nor raises.
local TeleportService = game:GetService("TeleportService")
P.sync()
local function Show(Label, ...)
	local Values = table.pack(...)
	local Types = {}
	for Index = 1, Values.n do
		table.insert(Types, typeof(Values[Index]))
	end
	print(Label .. ": " .. Values.n .. " [" .. table.concat(Types, ",") .. "]")
end
-- (a thread deferred before the calls runs as soon as one of them yields)
local Yielded = false
task.defer(function()
	Yielded = true
end)
Show("arriving", TeleportService:GetArrivingTeleportGui())
Show("arriving pcall", pcall(TeleportService.GetArrivingTeleportGui, TeleportService))
Show("arriving dot", pcall(function() return TeleportService.GetArrivingTeleportGui(TeleportService, 1, "x") end))
local Gui = Instance.new("ScreenGui")
Gui.Name = "Loading"
Show("set", pcall(TeleportService.SetTeleportGui, TeleportService, Gui))
Show("arriving after set", TeleportService:GetArrivingTeleportGui())
print("yielded", Yielded)
