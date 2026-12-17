-- Player as Roblox's reference states it (expected/docs_player.txt names the pages), on the client's own player: the
-- properties whose default is "set by" a StarterPlayer property, CameraMode's third-person default, CharacterAppearanceId
-- defaulting to UserId, the camera zoom limits pushing each other, the enum and value types the page gives, the
-- read-only members refusing a script's write, GetMouse's Mouse, IsVerified erroring on a client, and the replication
-- focus methods doing nothing from a client (no identity, character or account-dependent value is printed)
-- members: Player.CameraMaxZoomDistance, Player.CameraMinZoomDistance, Player.CameraMode, Player.CanLoadCharacterAppearance
-- members: Player.CharacterAppearanceId, Player.DevCameraOcclusionMode, Player.DevComputerCameraMode, Player.DevComputerMovementMode
-- members: Player.DevEnableMouseLock, Player.DevTouchCameraMode, Player.DevTouchMovementMode, Player.HealthDisplayDistance
-- members: Player.NameDisplayDistance, Player.AgeChecked, Player.DeviceTrustLevel
-- members: Player.HasRobloxSubscription, Player.Presence, Player.User
-- members: Player:IsVerified
-- not counted (only type, existence, no-error or a read-back): Player.FrustumStreaming, Player.HasVerifiedBadge, Player:GetMouse, Player:AddReplicationFocus, Player:RemoveReplicationFocus
local Players = game:GetService("Players")
local StarterPlayer = game:GetService("StarterPlayer")
local Player = Players.LocalPlayer
if not Player then
	print("no local player")
	return
end
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end

-- "The default value of this property is set by StarterPlayer.<X>" (and StarterPlayer's own stated defaults)
Show("camera-max-from-starter", function()
	return tostring(Player.CameraMaxZoomDistance == StarterPlayer.CameraMaxZoomDistance)
end)
Show("camera-min-from-starter", function()
	return tostring(Player.CameraMinZoomDistance == StarterPlayer.CameraMinZoomDistance)
end)
-- "defaulting to third person": Enum.CameraMode.Classic
Show("camera-mode", function()
	return Player.CameraMode.Name
end)
Show("can-load-appearance-from-starter", function()
	return tostring(Player.CanLoadCharacterAppearance == StarterPlayer.LoadCharacterAppearance)
end)
-- "By default, this property is the UserId"
Show("appearance-id-is-user-id", function()
	return tostring(Player.CharacterAppearanceId == Player.UserId)
end)
-- "The default value is Zoom"
Show("occlusion", function()
	return Player.DevCameraOcclusionMode.Name
end)
Show("occlusion-from-starter", function()
	return tostring(Player.DevCameraOcclusionMode == StarterPlayer.DevCameraOcclusionMode)
end)
Show("computer-camera-from-starter", function()
	return tostring(Player.DevComputerCameraMode == StarterPlayer.DevComputerCameraMovementMode)
end)
Show("computer-movement-from-starter", function()
	return tostring(Player.DevComputerMovementMode == StarterPlayer.DevComputerMovementMode)
end)
Show("touch-camera-from-starter", function()
	return tostring(Player.DevTouchCameraMode == StarterPlayer.DevTouchCameraMovementMode)
end)
Show("touch-movement-from-starter", function()
	return tostring(Player.DevTouchMovementMode == StarterPlayer.DevTouchMovementMode)
end)
-- "By default, this property is set to the value of StarterPlayer.EnableMouseLockOption"
Show("mouse-lock-from-starter", function()
	return tostring(Player.DevEnableMouseLock == StarterPlayer.EnableMouseLockOption)
end)
-- set to StarterPlayer's HealthDisplayDistance / NameDisplayDistance by default, which are 100 studs by default
Show("health-distance", function()
	return P.num(Player.HealthDisplayDistance)
end)
Show("name-distance", function()
	return P.num(Player.NameDisplayDistance)
end)

-- each zoom limit pushes the other: a max below the min is raised to the min, a min above the max lowered to the max
Player.CameraMaxZoomDistance = 100
Player.CameraMinZoomDistance = 10
Player.CameraMaxZoomDistance = 100
Show("zoom-set", function()
	return P.nums(Player.CameraMinZoomDistance, Player.CameraMaxZoomDistance)
end)
Player.CameraMaxZoomDistance = 5
Show("zoom-max-below-min", function()
	return P.nums(Player.CameraMinZoomDistance, Player.CameraMaxZoomDistance)
end)
Player.CameraMaxZoomDistance = 100
Player.CameraMinZoomDistance = 200
Show("zoom-min-above-max", function()
	return P.nums(Player.CameraMinZoomDistance, Player.CameraMaxZoomDistance)
end)

-- the types the page gives
Show("age-checked-enum", function()
	return tostring(Player.AgeChecked.EnumType == Enum.AgeCheckStatus)
end)
Show("device-trust-enum", function()
	return tostring(Player.DeviceTrustLevel.EnumType == Enum.PlayerDeviceTrustLevel)
end)
Show("frustum-enum", function()
	return tostring(Player.FrustumStreaming.EnumType == Enum.FrustumStreamingMode)
end)
Show("presence-enum", function()
	return tostring(Player.Presence.EnumType == Enum.PlayerPresence)
end)
Show("subscription-type", function()
	return typeof(Player.HasRobloxSubscription)
end)
Show("verified-badge-type", function()
	return typeof(Player.HasVerifiedBadge)
end)
Show("user-type", function()
	return typeof(Player.User)
end)

-- "set by the server and cannot be changed by scripts" (AgeChecked, HasRobloxSubscription, Presence; User is
-- read-only), and DeviceTrustLevel is a read-only property
local function Refused(Property, Value)
	if not pcall(function()
		return (Player :: any)[Property]
	end) then
		return "unreadable"
	end
	return tostring(not pcall(function()
		(Player :: any)[Property] = Value
	end))
end
Show("age-checked-write-refused", function()
	return Refused("AgeChecked", Enum.AgeCheckStatus.Checked)
end)
Show("subscription-write-refused", function()
	return Refused("HasRobloxSubscription", not Player.HasRobloxSubscription)
end)
Show("presence-write-refused", function()
	return Refused("Presence", Enum.PlayerPresence.Connected)
end)
Show("user-write-refused", function()
	return Refused("User", Player.User)
end)
Show("device-trust-write-refused", function()
	return Refused("DeviceTrustLevel", Enum.PlayerDeviceTrustLevel.Pending)
end)

-- "returns the Mouse being used by the client"
Show("mouse", function()
	return tostring(Player:GetMouse():IsA("Mouse"))
end)
-- "the method can only be called on the backend server. Calling it client-side results in an error."
print("is-verified-client-errors " .. tostring(not pcall(function()
	return Player:IsVerified()
end)))
-- "It has no effect when called from a LocalScript" (both return nothing)
local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local function Returns(Function)
	local Results = table.pack(pcall(Function))
	return if Results[1] then "ok " .. tostring(Results.n - 1) else "error"
end
print("add-focus " .. Returns(function()
	return Player:AddReplicationFocus(Part)
end))
print("remove-focus " .. Returns(function()
	return Player:RemoveReplicationFocus(Part)
end))
Part:Destroy()
