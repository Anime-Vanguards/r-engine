-- What a client's write to the players lane's guarded members does, where the reference says only that it "cannot be
-- set" from a LocalScript or by scripts: the Dev* camera and movement modes and DevEnableMouseLock on the client's own
-- player, the read-only AgeChecked, HasRobloxSubscription, Presence, User and DeviceTrustLevel (their messages), a
-- Dialog's InUse, IsVerified's client error, and StarterPlayer's layered-clothing methods (no expected file: Studio
-- records it; no identity is printed)
-- members: Player.DevComputerCameraMode, Player.DevComputerMovementMode, Player.DevTouchCameraMode
-- members: Player.DevTouchMovementMode, Player.DevEnableMouseLock, Player.AgeChecked, Player.HasRobloxSubscription
-- members: Player.Presence, Player.User, Player.DeviceTrustLevel, Player:IsVerified, Dialog.InUse
-- members: StarterPlayer:GetLoadCharacterLayeredClothing, StarterPlayer:SetLoadCharacterLayeredClothing
local Player = game:GetService("Players").LocalPlayer
if not Player then
	print("no local player")
	return
end
-- the value comes from a function: an enum the engine lacks prints an error line and the rest still run. With Private, the
-- value read back is not printed: it is the signed-in account's (its age check, its subscription, its device's trust), and no
-- account's data goes into an expected file
local function Write(Label, Object, Property, MakeValue, Private)
	local Made, Value = pcall(MakeValue)
	if not Made then
		print(Label .. " value error " .. P.err(Value))
		return
	end
	local Ok, Message = pcall(function()
		Object[Property] = Value
	end)
	local Read, After = pcall(function()
		return Object[Property]
	end)
	local Shown
	if not Read then
		Shown = "unreadable"
	elseif typeof(After) == "EnumItem" then
		Shown = After.Name
	elseif typeof(After) == "boolean" then
		Shown = tostring(After)
	else
		Shown = typeof(After)
	end
	print(Label .. " " .. (if Ok then "ok" else "error " .. P.err(Message)) .. (if Private then "" else " -> " .. Shown))
end
Write("dev-computer-camera", Player, "DevComputerCameraMode", function()
	return Enum.DevComputerCameraMovementMode.Follow
end)
Write("dev-computer-movement", Player, "DevComputerMovementMode", function()
	return Enum.DevComputerMovementMode.ClickToMove
end)
Write("dev-touch-camera", Player, "DevTouchCameraMode", function()
	return Enum.DevTouchCameraMovementMode.Follow
end)
Write("dev-touch-movement", Player, "DevTouchMovementMode", function()
	return Enum.DevTouchMovementMode.Thumbstick
end)
Write("dev-mouse-lock", Player, "DevEnableMouseLock", function()
	return not Player.DevEnableMouseLock
end)
Write("age-checked", Player, "AgeChecked", function()
	return Enum.AgeCheckStatus.Unchecked
end, true)
Write("subscription", Player, "HasRobloxSubscription", function()
	return false
end, true)
Write("presence", Player, "Presence", function()
	return Enum.PlayerPresence.Loading
end)
Write("user", Player, "User", function()
	return Player.User
end)
Write("device-trust", Player, "DeviceTrustLevel", function()
	return Enum.PlayerDeviceTrustLevel.Pending
end, true)
Write("dialog-in-use", Instance.new("Dialog"), "InUse", function()
	return true
end)
print("is-verified " .. P.try(function()
	return Player:IsVerified()
end))
local StarterPlayer = game:GetService("StarterPlayer")
print("get-layered-clothing " .. P.try(function()
	return StarterPlayer:GetLoadCharacterLayeredClothing().EnumType == Enum.LoadCharacterLayeredClothing
end))
print("set-layered-clothing " .. P.try(function()
	return StarterPlayer:SetLoadCharacterLayeredClothing(StarterPlayer:GetLoadCharacterLayeredClothing())
end))
