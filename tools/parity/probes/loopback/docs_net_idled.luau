-- parity: loopback seconds=200
-- Player.Idled as the reference states it: about two minutes after the player's last input, then every 30 seconds, with the seconds
-- so far, on the client alone.
-- members: Player.Idled
--- server
local Player = P.player()
local Fired = 0
Player.Idled:Connect(function()
	Fired += 1
end)
P.meet("ready")
task.wait(170)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Idled: "This event only fires in client scripts, not server scripts"
print("Idled on the server: " .. Fired)
P.meet("done")
--- client
local Times, Passed = {}, {}
local Began = time()
game:GetService("Players").LocalPlayer.Idled:Connect(function(Seconds)
	table.insert(Times, time())
	table.insert(Passed, Seconds)
end)
P.meet("ready")
task.wait(165)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Idled: "This event fires approximately two minutes after the engine classifies the player as idle."
print("first fired after about two minutes: " .. tostring(Times[1] ~= nil and math.abs(Times[1] - Began - 120) < 10) .. ", passed about 120: " .. tostring(Passed[1] ~= nil and math.abs(Passed[1] - 120) < 10))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#Idled: "The event continues to fire every 30 seconds for as long as the player remains idle."
print("then 30 seconds later: " .. tostring(Times[2] ~= nil and math.abs(Times[2] - Times[1] - 30) < 2) .. ", passed 30 more: " .. tostring(Passed[2] ~= nil and math.abs(Passed[2] - Passed[1] - 30) < 2))
P.meet("done")
