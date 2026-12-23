-- parity: loopback place=studio
-- How high a character spawns when something stands in its place (src/world/lift.rs, src/lua/server.luau Place): with no spawn, on a
-- spawn too small for a random point and on a large one; and what lifts it: loose parts, other characters, collision groups, Terrain,
-- turned parts
local Players = game:GetService("Players")
local StarterPlayer = game:GetService("StarterPlayer")
--- server
local Me = P.player()
local Deadline = os.clock() + 30
while (Me.Character == nil or not Me:HasAppearanceLoaded()) and os.clock() < Deadline do
	task.wait()
end
task.wait(0.2)
Players.CharacterAutoLoads = false
Me.CanLoadCharacterAppearance = false
local Custom = Instance.new("Model")
Custom.Name = "StarterCharacter"
local Root = Instance.new("Part")
Root.Name = "HumanoidRootPart"
Root.Size = Vector3.new(2, 2, 1)
Root.Position = Vector3.new(0, 3, 0)
Root.Parent = Custom
Instance.new("Humanoid").Parent = Custom
Custom.PrimaryPart = Root
Custom.Parent = StarterPlayer
local function Block(Size, At, Change)
	local Made = Instance.new("Part")
	Made.Anchored = true
	Made.Size = Size
	Made.Position = At
	if Change then
		Change(Made)
	end
	Made.Parent = workspace
	return Made
end
local function Load(Label, ...)
	local Out = {}
	for _ = 1, 2 do
		Me:LoadCharacter()
		local At = Me.Character.HumanoidRootPart.Position
		table.insert(Out, P.f32s(At.Y))
	end
	print(Label, table.concat(Out, " "))
	for _, Each in { ... } do
		Each:Destroy()
	end
end
Load("no spawn, nothing there")
Load("no spawn, a block there", Block(Vector3.new(6, 2, 6), Vector3.new(0, 101, 0)))
Load("no spawn, a roof half a stud over the feet", Block(Vector3.new(6, 1, 6), Vector3.new(0, 101.5, 0)))
local Spawn = Instance.new("SpawnLocation")
Spawn.Anchored = true
Spawn.Duration = 0
Spawn.Size = Vector3.new(1, 3, 1)
Spawn.Position = Vector3.new(50, 10, 50)
Spawn.Parent = workspace
Load("small, nothing there")
Load("small, a block on it", Block(Vector3.new(6, 2, 6), Vector3.new(50, 12.5, 50)))
Load("small, a block beside it in reach", Block(Vector3.new(1, 5, 1), Vector3.new(51, 12, 50)))
Load("small, a block that cannot collide", Block(Vector3.new(6, 2, 6), Vector3.new(50, 12.5, 50), function(Made) Made.CanCollide = false end))
Load("small, a roof over it", Block(Vector3.new(6, 1, 6), Vector3.new(50, 13, 50)))
Load("small, a roof clear of it", Block(Vector3.new(6, 1, 6), Vector3.new(50, 14.1, 50)))
Spawn.CanCollide = false
Load("small and passed through")
Spawn.CanCollide = true
Spawn.Size = Vector3.new(12, 1, 12)
Load("large, nothing there")
Load("large, covered by a block", Block(Vector3.new(20, 2, 20), Vector3.new(50, 11.5, 50)))
Load("large, a low roof", Block(Vector3.new(20, 1, 20), Vector3.new(50, 12, 50)))
Load("large, two blocks", Block(Vector3.new(20, 2, 20), Vector3.new(50, 11.5, 50)), Block(Vector3.new(20, 2, 20), Vector3.new(50, 14, 50)))
Load("large, a block that cannot collide", Block(Vector3.new(20, 2, 20), Vector3.new(50, 11.5, 50), function(Made) Made.CanCollide = false end))
Spawn.Size = Vector3.new(1, 3, 1)
workspace.Gravity = 0
local At = Vector3.new(50, 12.5, 50)
Load("a loose part", Block(Vector3.new(6, 2, 6), At, function(Made) Made.Anchored = false end))
local function Dummy(Name, Anchored)
	local M = Instance.new("Model")
	M.Name = Name
	local Body = Instance.new("Part")
	Body.Name = "HumanoidRootPart"
	Body.Size = Vector3.new(6, 2, 6)
	Body.Position = At
	Body.Anchored = Anchored
	Body.Parent = M
	Instance.new("Humanoid").Parent = M
	M.PrimaryPart = Body
	M.Parent = workspace
	return M
end
Load("another character, anchored", Dummy("Other", true))
Load("another character, loose", Dummy("Other", false))
Load("a character of the player's name", Dummy(Me.Name, true))
local PhysicsService = game:GetService("PhysicsService")
PhysicsService:RegisterCollisionGroup("Apart")
PhysicsService:CollisionGroupSetCollidable("Apart", "Default", false)
Load("a block of a group that passes through", Block(Vector3.new(6, 2, 6), At, function(Made) Made.CollisionGroup = "Apart" end))
Load("a block out of queries", Block(Vector3.new(6, 2, 6), At, function(Made) Made.CanCollide = true Made.CanQuery = false end))
Load("an unseen block", Block(Vector3.new(6, 2, 6), At, function(Made) Made.Transparency = 1 end))
Load("a turned block", Block(Vector3.new(6, 2, 6), At, function(Made) Made.Orientation = Vector3.new(20, 30, 0) end))
Load("a ball", Block(Vector3.new(4, 4, 4), At, function(Made) Made.Shape = Enum.PartType.Ball end))
workspace.Terrain:FillBlock(CFrame.new(48, 14, 48), Vector3.new(16, 8, 16), Enum.Material.Grass)
Load("grass")
workspace.Terrain:Clear()
workspace.Terrain:FillBlock(CFrame.new(48, 14, 48), Vector3.new(16, 8, 16), Enum.Material.Water)
Load("water")
workspace.Terrain:Clear()
Spawn.Orientation = Vector3.new(0, 30, 0)
Load("a turned spawn")
Spawn.Orientation = Vector3.new(0, 30, 20)
Load("a tilted spawn")
Spawn.Orientation = Vector3.new(0, 0, 0)
Spawn.Size = Vector3.new(1, 0.2, 1)
for _, Height in { 0.1, 3.3, 25.7, 400.45, 0.1 + 1 / 3 } do
	Spawn.Position = Vector3.new(50, Height, 50)
	Load("a thin spawn at " .. Height)
end
