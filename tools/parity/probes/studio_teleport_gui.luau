-- What a Studio play test's client answers for TeleportService:SetTeleportGui's argument (expected/studio_teleport_gui.txt names
-- the recording): "This function sets the custom teleport GUI that will be shown to the local user during teleportation". A
-- play test never reaches a teleport's destination, where the GUI is shown, so what is checked is what the call takes and
-- refuses: a ScreenGui, another Instance, nil, no argument, values that are no Instance, and a self of another class; and that
-- GetArrivingTeleportGui stays nil after it.
-- members: TeleportService:SetTeleportGui
local Teleport = game:GetService("TeleportService")
local function Say(Label, Function, ...)
	print(`{Label}: {P.try(Function, ...)}`)
end
Say("screen-gui", function() return Teleport:SetTeleportGui(Instance.new("ScreenGui")) end)
Say("folder", function() return Teleport:SetTeleportGui(Instance.new("Folder")) end)
Say("nil", function() return Teleport:SetTeleportGui(nil) end)
Say("none", function() return Teleport:SetTeleportGui() end)
Say("number", function() return Teleport:SetTeleportGui(5) end)
Say("text", function() return Teleport:SetTeleportGui("ScreenGui") end)
Say("table", function() return Teleport:SetTeleportGui({}) end)
Say("self-part", function() return Teleport.SetTeleportGui(Instance.new("Part"), Instance.new("ScreenGui")) end)
Say("arriving-after", function() return Teleport:GetArrivingTeleportGui() end)
