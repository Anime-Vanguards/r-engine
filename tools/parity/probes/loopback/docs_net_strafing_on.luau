-- parity: loopback physics=on project=strafing
-- Players.UseStrafingAnimations on, as the place saves it: where an R15 character faces once it has walked to its side and then backwards.
-- members: Players.UseStrafingAnimations
local Players = game:GetService("Players")
--- server
local Floor = Instance.new("Part")
Floor.Size = Vector3.new(200, 4, 200)
Floor.Position = Vector3.new(0, -2, 0)
Floor.Anchored = true
Floor.Parent = workspace
local Player = P.player()
P.meet("ready")
P.meet("done")
--- client
local Player = Players.LocalPlayer
local Character = Player.Character or Player.CharacterAdded:Wait()
local Root = Character:WaitForChild("HumanoidRootPart")
local Humanoid = Character:WaitForChild("Humanoid")
P.meet("ready")
task.wait(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#UseStrafingAnimations: "strafing sideways and backpedaling while keeping their current facing direction instead of rotating to face whichever direction they move", "must be set in Studio"
print("the character is " .. Humanoid.RigType.Name)
local function Walk(Label, Direction)
	local Facing, From = Root.CFrame.LookVector, Root.Position
	local Until = os.clock() + 1.5
	while os.clock() < Until do
		Humanoid:Move(Direction)
		task.wait()
	end
	Humanoid:Move(Vector3.zero)
	local Now, Moved = Root.CFrame.LookVector, (Root.Position - From) * Vector3.new(1, 0, 1)
	print(`{Label}: walked that way {Moved.Magnitude > 4 and Moved.Unit:Dot(Direction) > 0.95}, faces as before {Now:Dot(Facing) > 0.99}, faces where it walked {Now:Dot(Direction) > 0.99}`)
end
Walk("to its side", Root.CFrame.RightVector)
Walk("backwards", -Root.CFrame.LookVector)
P.meet("done")
