-- TeleportService as Roblox's reference states it (expected/docs_teleport_service.txt names the page): teleport settings
-- on a client (nil for a key never set, the page's isCrouching example, the allowed value types read back, a later value
-- overwriting an earlier one) and the server-only methods refusing a client
-- members: TeleportService:GetTeleportSetting, TeleportService:SetTeleportSetting, TeleportService:TeleportAsync
-- members: TeleportService:GetPlayerPlaceInstanceAsync
local TeleportService = game:GetService("TeleportService")
local Players = game:GetService("Players")

-- "If no teleport setting exists under the given key, this function will return nil"
print("setting-missing " .. tostring(TeleportService:GetTeleportSetting("ProbeNeverSet")))
-- the page's example
TeleportService:SetTeleportSetting("isCrouching", false)
print("setting-bool " .. tostring(TeleportService:GetTeleportSetting("isCrouching")))
-- "If data is already stored under the given key, the previous value will be overwritten by the new value"
TeleportService:SetTeleportSetting("ProbeNumber", 5)
TeleportService:SetTeleportSetting("ProbeNumber", 7.5)
print("setting-overwrite " .. P.num(TeleportService:GetTeleportSetting("ProbeNumber")))
-- "Primitives: a bool, a number, or a string"; "Value types such as Vector3 ... Enum items"; "A table without mixed keys
-- (all strings or all integers) containing only the allowed types above"
TeleportService:SetTeleportSetting("ProbeString", "hello")
print("setting-string " .. tostring(TeleportService:GetTeleportSetting("ProbeString")))
TeleportService:SetTeleportSetting("ProbeVector", Vector3.new(1, 2, 3))
local Vector = TeleportService:GetTeleportSetting("ProbeVector")
print("setting-vector3 " .. typeof(Vector) .. " " .. P.nums(Vector.X, Vector.Y, Vector.Z))
TeleportService:SetTeleportSetting("ProbeEnum", Enum.Material.Grass)
print("setting-enum " .. tostring(TeleportService:GetTeleportSetting("ProbeEnum") == Enum.Material.Grass))
TeleportService:SetTeleportSetting("ProbeDictionary", { Level = 3, Name = "Ana", Spawn = Vector3.new(0, 5, 0) })
local Dictionary = TeleportService:GetTeleportSetting("ProbeDictionary")
print("setting-dictionary " .. typeof(Dictionary) .. " " .. P.num(Dictionary.Level) .. " " .. tostring(Dictionary.Name) .. " "
	.. P.num(Dictionary.Spawn.Y))
TeleportService:SetTeleportSetting("ProbeArray", { 10, 20, 30 })
local Array = TeleportService:GetTeleportSetting("ProbeArray")
print("setting-array " .. typeof(Array) .. " " .. #Array .. " " .. P.nums(Array[1], Array[2], Array[3]))

-- TeleportAsync: "This method can only be called from the server" ("TeleportAsync called from Client")
print("teleport-async-client " .. tostring((pcall(function()
	return TeleportService:TeleportAsync(1818, { Players.LocalPlayer })
end))))
-- GetPlayerPlaceInstanceAsync: "This function can only be called by the server"; "If there is a problem during lookup,
-- such as the user being offline, an error is thrown"
print("player-place-instance-client " .. tostring((pcall(function()
	return TeleportService:GetPlayerPlaceInstanceAsync(1)
end))))
