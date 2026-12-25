-- parity: loopback
-- AutoJumpEnabled as the reference states it: a joining player takes StarterPlayer's (as it does its camera and name distances),
-- and a spawning character's Humanoid the player's.
-- members: Player.AutoJumpEnabled, StarterPlayer.AutoJumpEnabled
local Players = game:GetService("Players")
--- server
Players.CharacterAutoLoads = false
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#AutoJumpEnabled: "When the player joins the experience, the `Class.StarterPlayer.AutoJumpEnabled` value determines the initial state of this property."
game:GetService("StarterPlayer").AutoJumpEnabled = false
game:GetService("StarterPlayer").CameraMaxZoomDistance = 77
game:GetService("StarterPlayer").NameDisplayDistance = 33
local Player = P.player()
P.meet("ready")
print("a player who joined with StarterPlayer's false: " .. tostring(Player.AutoJumpEnabled))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#CameraMaxZoomDistance: "The default value of this property is set by `Class.StarterPlayer.CameraMaxZoomDistance`."
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#NameDisplayDistance: "This property is set to `Class.StarterPlayer.NameDisplayDistance` by default."
print("with its CameraMaxZoomDistance of 77 and NameDisplayDistance of 33: " .. Player.CameraMaxZoomDistance .. " " .. Player.NameDisplayDistance)
local function Spawned()
	Player:LoadCharacterAsync()
	task.wait(0.5)
	local Humanoid = Player.Character and Player.Character:FindFirstChildOfClass("Humanoid")
	return tostring(Humanoid and Humanoid.AutoJumpEnabled)
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#AutoJumpEnabled: "this property determines the value of the `Class.Humanoid.AutoJumpEnabled` property of the `Class.Player.Character|Character` on spawn"
print("the Humanoid of the character it spawns: " .. Spawned())
Player.AutoJumpEnabled = true
print("and after the player's is set to true: " .. Spawned())
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
