-- parity: loopback
-- What StarterPlayer gives a player, as Roblox's reference states it
-- (expected/loopback/docs_starter_player_copies.txt names the pages): EnableMouseLockOption "sets the value of
-- Player.DevEnableMouseLock"; the four movement mode properties set the player's modes (AutoJumpEnabled: docs_net_auto_jump.luau)
-- members: StarterPlayer.EnableMouseLockOption
-- members: StarterPlayer.DevComputerMovementMode, StarterPlayer.DevComputerCameraMovementMode
-- members: StarterPlayer.DevTouchMovementMode, StarterPlayer.DevTouchCameraMovementMode
--- server
local StarterPlayer = game:GetService("StarterPlayer")
StarterPlayer.EnableMouseLockOption = false
StarterPlayer.DevComputerMovementMode = Enum.DevComputerMovementMode.Scriptable
StarterPlayer.DevComputerCameraMovementMode = Enum.DevComputerCameraMovementMode.Classic
StarterPlayer.DevTouchMovementMode = Enum.DevTouchMovementMode.Scriptable
StarterPlayer.DevTouchCameraMovementMode = Enum.DevTouchCameraMovementMode.Classic
local Player = P.player()
P.meet("ready")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Show("mouse-lock", function()
	return Player.DevEnableMouseLock
end)
for _, Name in { "DevComputerMovementMode", "DevComputerCameraMovementMode", "DevTouchMovementMode", "DevTouchCameraMovementMode" } do
	Show(Name, function()
		return Player[if Name == "DevComputerCameraMovementMode" then "DevComputerCameraMode" elseif Name == "DevTouchCameraMovementMode" then "DevTouchCameraMode" else Name].Name
	end)
end
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
