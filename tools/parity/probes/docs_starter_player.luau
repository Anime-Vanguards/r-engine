-- StarterPlayer as Roblox's reference states it (expected/docs_starter_player.txt names the page): the character
-- defaults it gives (JumpHeight 7.2, JumpPower 50, MaxSlopeAngle 89, UseJumpPower true, WalkSpeed 16), CameraMode's
-- third-person default, DevCameraOcclusionMode Zoom (0), the 100-stud display distances, LoadCharacterAppearance and
-- CreateDefaultPlayerModule defaulting to true, the camera zoom limits pushing each other, and the enum and value types
-- the page gives for the rest
-- members: StarterPlayer.CharacterJumpHeight, StarterPlayer.CharacterJumpPower, StarterPlayer.CharacterMaxSlopeAngle
-- members: StarterPlayer.CharacterUseJumpPower, StarterPlayer.CharacterWalkSpeed, StarterPlayer.CameraMode
-- members: StarterPlayer.DevCameraOcclusionMode, StarterPlayer.HealthDisplayDistance, StarterPlayer.NameDisplayDistance
-- members: StarterPlayer.LoadCharacterAppearance, StarterPlayer.CreateDefaultPlayerModule
-- members: StarterPlayer.CameraMaxZoomDistance, StarterPlayer.CameraMinZoomDistance
-- not counted (only type, existence, no-error or a read-back): StarterPlayer.DevComputerCameraMovementMode, StarterPlayer.DevComputerMovementMode, StarterPlayer.DevTouchCameraMovementMode, StarterPlayer.DevTouchMovementMode, StarterPlayer.LuaCharacterController, StarterPlayer.AutoJumpEnabled, StarterPlayer.CharacterBreakJointsOnDeath, StarterPlayer.ClassicDeath, StarterPlayer.EnableMouseLockOption, StarterPlayer.UserEmotesEnabled
local StarterPlayer = game:GetService("StarterPlayer")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end

-- "with a default of 7.2" (a float: shown to 5 places)
Show("jump-height", function()
	return string.format("%.5f", StarterPlayer.CharacterJumpHeight)
end)
-- "with a default of 50, minimum of 0, and maximum of 1000"
Show("jump-power", function()
	return P.num(StarterPlayer.CharacterJumpPower)
end)
-- "It defaults to 89"
Show("max-slope-angle", function()
	return P.num(StarterPlayer.CharacterMaxSlopeAngle)
end)
-- "Defaults to true"
Show("use-jump-power", function()
	return tostring(StarterPlayer.CharacterUseJumpPower)
end)
-- "with a default of 16"
Show("walk-speed", function()
	return P.num(StarterPlayer.CharacterWalkSpeed)
end)
-- "In third person mode (default)": Enum.CameraMode.Classic
Show("camera-mode", function()
	return StarterPlayer.CameraMode.Name
end)
-- "The default value is Zoom (0)"
Show("occlusion", function()
	return StarterPlayer.DevCameraOcclusionMode.Name .. " " .. P.num(StarterPlayer.DevCameraOcclusionMode.Value)
end)
-- "This property is set to 100 studs by default" (both)
Show("health-distance", function()
	return P.num(StarterPlayer.HealthDisplayDistance)
end)
Show("name-distance", function()
	return P.num(StarterPlayer.NameDisplayDistance)
end)
-- "By default, this property is set to true"
Show("load-appearance", function()
	return tostring(StarterPlayer.LoadCharacterAppearance)
end)
-- "When set to true (default)"
Show("create-default-player-module", function()
	return tostring(StarterPlayer.CreateDefaultPlayerModule)
end)

-- each zoom limit pushes the other: a max below the min is raised to the min, a min above the max lowered to the max
Show("zoom-set", function()
	StarterPlayer.CameraMaxZoomDistance = 100
	StarterPlayer.CameraMinZoomDistance = 10
	StarterPlayer.CameraMaxZoomDistance = 100
	return P.nums(StarterPlayer.CameraMinZoomDistance, StarterPlayer.CameraMaxZoomDistance)
end)
Show("zoom-max-below-min", function()
	StarterPlayer.CameraMaxZoomDistance = 5
	return P.nums(StarterPlayer.CameraMinZoomDistance, StarterPlayer.CameraMaxZoomDistance)
end)
Show("zoom-min-above-max", function()
	StarterPlayer.CameraMaxZoomDistance = 100
	StarterPlayer.CameraMinZoomDistance = 200
	return P.nums(StarterPlayer.CameraMinZoomDistance, StarterPlayer.CameraMaxZoomDistance)
end)

-- the types the page gives
Show("computer-camera-enum", function()
	return tostring(StarterPlayer.DevComputerCameraMovementMode.EnumType == Enum.DevComputerCameraMovementMode)
end)
Show("computer-movement-enum", function()
	return tostring(StarterPlayer.DevComputerMovementMode.EnumType == Enum.DevComputerMovementMode)
end)
Show("touch-camera-enum", function()
	return tostring(StarterPlayer.DevTouchCameraMovementMode.EnumType == Enum.DevTouchCameraMovementMode)
end)
Show("touch-movement-enum", function()
	return tostring(StarterPlayer.DevTouchMovementMode.EnumType == Enum.DevTouchMovementMode)
end)
Show("character-controller-enum", function()
	return tostring(StarterPlayer.LuaCharacterController.EnumType == Enum.CharacterControlMode)
end)
Show("auto-jump-type", function()
	return typeof(StarterPlayer.AutoJumpEnabled)
end)
Show("break-joints-type", function()
	return typeof(StarterPlayer.CharacterBreakJointsOnDeath)
end)
Show("classic-death-type", function()
	return typeof(StarterPlayer.ClassicDeath)
end)
Show("mouse-lock-type", function()
	return typeof(StarterPlayer.EnableMouseLockOption)
end)
Show("user-emotes-type", function()
	return typeof(StarterPlayer.UserEmotesEnabled)
end)
