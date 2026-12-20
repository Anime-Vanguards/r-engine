-- parity: loopback streaming=default
-- parity-page: networking group="Documented: instance streaming"
-- What StreamingIntegrityMode's Default does, which its page leaves open ("Default behavior (subject to change)"): in a place with
-- streaming on and the mode never set, the character is moved 4,000 studs, where nothing is streamed in yet. Disabled never pauses the
-- game there and the two pausing modes do (docs_stream_integrity_disabled, _radius and _area); Player.GameplayPaused tells which.
-- A game script may not read the mode itself. Only GameplayPaused in this one case is checked: Default may differ from Disabled elsewhere.
-- members: Enum.StreamingIntegrityMode.Default
--- server
local Part = Instance.new("Part")
Part.Name = "DocsThere"
Part.Anchored = true
Part.Position = Vector3.new(4000, 0, 0)
Part.Parent = workspace
P.meet("ready")
local Character = P.player().Character or P.player().CharacterAdded:Wait()
local Root = Character:WaitForChild("HumanoidRootPart")
P.meet("looked")
Root.Anchored = true
Character:PivotTo(CFrame.new(4000, 10, 0))
P.meet("done")
--- client
local Player = game:GetService("Players").LocalPlayer
print("streaming on: " .. tostring(workspace.StreamingEnabled))
P.meet("ready")
workspace:WaitForChild("Baseplate", 10)
task.wait(2)
print("the part there before the move: " .. tostring(workspace:FindFirstChild("DocsThere")))
print("GameplayPaused before the move: " .. tostring(Player.GameplayPaused))
local Paused = {}
Player:GetPropertyChangedSignal("GameplayPaused"):Connect(function()
	table.insert(Paused, tostring(Player.GameplayPaused))
end)
P.meet("looked")
print("the part there streams in: " .. tostring(workspace:WaitForChild("DocsThere", 20) ~= nil))
task.wait(3)
print("GameplayPaused went: " .. (if #Paused == 0 then "nowhere" else table.concat(Paused, " ")))
print("GameplayPaused: " .. tostring(Player.GameplayPaused))
P.meet("done")
