-- PlayerScripts as Roblox's reference states it (expected/docs_player_scripts.txt names the page): the client's own
-- player has one (created when the player joins), and its movement-mode Register and Clear methods take their documented
-- enum and return nothing
-- not counted (only type, existence, no-error or a read-back): PlayerScripts:RegisterComputerCameraMovementMode, PlayerScripts:RegisterComputerMovementMode, PlayerScripts:RegisterTouchCameraMovementMode, PlayerScripts:RegisterTouchMovementMode, PlayerScripts:ClearComputerCameraMovementModes, PlayerScripts:ClearComputerMovementModes, PlayerScripts:ClearTouchCameraMovementModes, PlayerScripts:ClearTouchMovementModes
local Player = game:GetService("Players").LocalPlayer
if not Player then
	print("no local player")
	return
end
local Scripts = Player:FindFirstChildOfClass("PlayerScripts")
print("has-player-scripts " .. tostring(Scripts ~= nil))
if not Scripts then
	return
end
local function Returns(Method, ...)
	local Results = table.pack(pcall((Scripts :: any)[Method], Scripts, ...))
	return if Results[1] then "ok " .. tostring(Results.n - 1) else "error"
end
print("register-computer-camera " .. Returns("RegisterComputerCameraMovementMode", Enum.ComputerCameraMovementMode.Classic))
print("register-computer-movement " .. Returns("RegisterComputerMovementMode", Enum.ComputerMovementMode.KeyboardMouse))
print("register-touch-camera " .. Returns("RegisterTouchCameraMovementMode", Enum.TouchCameraMovementMode.Classic))
print("register-touch-movement " .. Returns("RegisterTouchMovementMode", Enum.TouchMovementMode.Thumbstick))
print("clear-computer-camera " .. Returns("ClearComputerCameraMovementModes"))
print("clear-computer-movement " .. Returns("ClearComputerMovementModes"))
print("clear-touch-camera " .. Returns("ClearTouchCameraMovementModes"))
print("clear-touch-movement " .. Returns("ClearTouchMovementModes"))
