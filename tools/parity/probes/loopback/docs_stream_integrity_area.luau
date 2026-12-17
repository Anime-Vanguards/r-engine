-- parity: loopback streaming=loaded-area-pause
-- StreamingIntegrityMode PauseOutsideLoadedArea as its page states it: the character moved 4,000 studs, outside what is streamed in,
-- sets GameplayPaused until the region there is.
-- members: Enum.StreamingIntegrityMode.PauseOutsideLoadedArea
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
print("GameplayPaused by the spawn: " .. tostring(Player.GameplayPaused))
local Paused = {}
Player:GetPropertyChangedSignal("GameplayPaused"):Connect(function()
	table.insert(Paused, tostring(Player.GameplayPaused))
end)
P.meet("looked")
print("the part there streams in: " .. tostring(workspace:WaitForChild("DocsThere", 10) ~= nil))
task.wait(2)
-- docs: https://create.roblox.com/docs/reference/engine/enums/StreamingIntegrityMode: "Simulation of the replication focus is paused when any part of its bounding box is not in a streamed-in area."
-- docs: https://create.roblox.com/docs/workspace/streaming: "the `Class.Player.GameplayPaused` property indicates the player's current pause state"
print("GameplayPaused went: " .. table.concat(Paused, " "))
P.meet("done")
