-- parity: loopback place=studio
-- A client's Swimming, Splash and Climbing sounds (src/world/character_sounds.rs): its anchored character's states set by
-- ChangeState with EvaluateStateMachine off, its root at a set speed; each case prints what the Sounds do at the state change,
-- then what they do in the frames after it, and what a change of speed does while the state holds.
local Players = game:GetService("Players")
local V = Vector3.new
--- server
Players.CharacterAutoLoads = false
local Me = P.player()
Me.CanLoadCharacterAppearance = false
local Spawn = Instance.new("SpawnLocation")
Spawn.Anchored = true
Spawn.Size = V(12, 1, 12)
Spawn.CFrame = CFrame.new(0, 0.5, 0)
Spawn.Parent = workspace
P.meet("ready")
Me:LoadCharacter()
Me.Character:WaitForChild("HumanoidRootPart").Anchored = true
P.meet("end")
--- client
local Me = P.player()
P.meet("ready")
local C = Me.Character or Me.CharacterAdded:Wait()
local Human = C:WaitForChild("Humanoid", 10)
local Root = C:WaitForChild("HumanoidRootPart", 10)
task.wait(1)
Human.EvaluateStateMachine = false
local Out = {}
local function Flush()
	local Text = if #Out > 0 then table.concat(Out, " ") else "nothing"
	table.clear(Out)
	return Text
end
local Sounds = {}
for _, Name in { "Swimming", "Splash", "Climbing", "FreeFalling", "Running", "Landing", "GettingUp" } do
	local S = Root:WaitForChild(Name, 10)
	Sounds[Name] = S
	S.Changed:Connect(function(Property)
		if Property == "Playing" then
			table.insert(Out, Name .. (if S.Playing then " plays" else " stops"))
		elseif Property == "Volume" then
			-- (FreeFalling's own climb with the frame time is character_sounds' business)
			if Name ~= "FreeFalling" then
				table.insert(Out, string.format("%s.Volume %.4f", Name, S.Volume))
			end
		elseif Property == "PlaybackSpeed" then
			table.insert(Out, string.format("%s.PlaybackSpeed %.4f", Name, S.PlaybackSpeed))
		elseif Property == "TimePosition" then
			table.insert(Out, Name .. " from " .. (if S.TimePosition == 0 then "the start" else "elsewhere"))
		end
	end)
end
local T = Enum.HumanoidStateType
local function At(Velocity)
	Root.AssemblyLinearVelocity = Velocity
end
local function Go(State)
	Human:ChangeState(State)
	task.wait()
	local First = Flush()
	for _ = 1, 4 do
		task.wait()
	end
	return First .. "; then " .. Flush()
end
local function Case(Label, From, To, Velocity)
	At(V(0, 0, 0))
	Go(From)
	Sounds.Splash:Stop()
	Sounds.Splash.Volume = 0.65
	task.wait()
	table.clear(Out)
	At(Velocity)
	print(Label .. ": " .. Go(To))
end
for _, Speed in { 0, 0.05, 0.09, 0.11, 0.2, 0.4, 0.6, 1, 2, 3, 5, 20, 50, 100, 200, 349, 351, 400 } do
	Case("into the water at -" .. Speed, T.Running, T.Swimming, V(0, -Speed, 0))
end
Case("into the water, going up at 60", T.Running, T.Swimming, V(0, 60, 0))
Case("into the water, sideways at 60", T.Running, T.Swimming, V(60, 0, 0))
Case("into the water from a fall", T.Freefall, T.Swimming, V(0, -60, 0))
Case("into the water from a climb", T.Climbing, T.Swimming, V(0, -60, 0))
At(V(0, 0, 0))
for _ = 1, 4 do
	task.wait()
end
print("swimming, now still: " .. Flush())
At(V(0, 0, 14))
for _ = 1, 4 do
	task.wait()
end
print("swimming, now at 14: " .. Flush())
print("out of the water, running: " .. Go(T.Running))
for _, Velocity in { V(0, 0, 0), V(0, 0.05, 0), V(0, 0.09, 0), V(0, 0.11, 0), V(0, 0.2, 0), V(0, 0.4, 0), V(0, 0.6, 0), V(0, -0.6, 0), V(0, 7, 0), V(0, -7, 0), V(7, 0, 0) } do
	Case(string.format("onto a ladder at %.2f %.2f", Velocity.X, Velocity.Y), T.Running, T.Climbing, Velocity)
end
Case("onto a ladder from the water", T.Swimming, T.Climbing, V(0, 0, 0))
for _, Speed in { 0.05, 0.09, 0.11, 0.2, 0.4, 0.6, 7, 0.6, 0.4, 0.2, 0.11, 0.09, 0.05, 0 } do
	At(V(0, Speed, 0))
	for _ = 1, 4 do
		task.wait()
	end
	print(string.format("climbing, now at %.2f: %s", Speed, Flush()))
end
At(V(0, 7, 0))
task.wait()
print("off the ladder, falling: " .. Go(T.Freefall))
P.meet("end")
