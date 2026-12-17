-- parity: loopback streaming=legacy
-- StreamingIntegrityMode Disabled as its page states it: the character moved 4,000 studs, where nothing is streamed in yet, never
-- pauses the game.
-- members: Enum.StreamingIntegrityMode.Disabled
--- server
local Part = Instance.new("Part")
Part.Name = "DocsThere"
Part.Anchored = true
Part.Position = Vector3.new(4000, 0, 0)
Part.Parent = workspace
P.meet("ready")
local Character = P.player().Character or P.player().CharacterAdded:Wait()
P.meet("looked")
Character.HumanoidRootPart.Anchored = true
Character:PivotTo(CFrame.new(4000, 10, 0))
P.meet("done")
--- client
local Player = game:GetService("Players").LocalPlayer
P.meet("ready")
workspace:WaitForChild("Baseplate", 10)
task.wait(2)
local Paused = {}
Player:GetPropertyChangedSignal("GameplayPaused"):Connect(function()
	table.insert(Paused, tostring(Player.GameplayPaused))
end)
P.meet("looked")
print("the part there streams in: " .. tostring(workspace:WaitForChild("DocsThere", 10) ~= nil))
task.wait(2)
-- docs: https://create.roblox.com/docs/reference/engine/enums/StreamingIntegrityMode: "Simulation of the replication focus is never paused, regardless of the amount of content streamed in on the client."
print("GameplayPaused went: " .. (if #Paused == 0 then "nowhere" else table.concat(Paused, " ")))
print("GameplayPaused: " .. tostring(Player.GameplayPaused))
P.meet("done")
