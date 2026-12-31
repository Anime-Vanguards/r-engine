-- parity: loopback physics=on project=stepping-fixed
-- parity-page: physics group="Humanoids"
-- How a character's spin about the vertical dies out when its Humanoid has nowhere to face: a script gives its root part a spin, and each
-- line says what a tick leaves of it (at the first frame's end and at the last one's within twelve ticks, "missing" where no frame ends
-- there: never one frame's end twice) and how far it turned until it was at rest, as the time the whole spin would take for that. On the
-- server R6 and R15 rigs: AutoRotate on and off, spins of 0.05 to 100 rad/s, one that stands, that walks without turning, that walked and
-- turned before, that falls and that walks as it falls; and a spin of 0.001, about what a bounce on the floor leaves a rig with, whose turn
-- is too small to measure. On the client the player's own character. With Fixed stepping (a tick is always 1/240 s); a part that flies on
-- at 240 studs/s counts the ticks.
-- members: BasePart.AssemblyAngularVelocity, Humanoid.AutoRotate
local RunService, Players = game:GetService("RunService"), game:GetService("Players")
local V = Vector3.new
-- (the first frames of a session are long, and one can be over twelve ticks)
local function ShortFrames(Count)
	local Short = 0
	while Short < Count do
		Short = if RunService.PostSimulation:Wait() < 0.03 then Short + 1 else 0
	end
end
local function Spin(Cases)
	ShortFrames(20)
	local Clock = Instance.new("Part")
	Clock.CanCollide, Clock.Position, Clock.Parent = false, V(0, 3000, 0), workspace
	RunService.PreSimulation:Wait()
	Clock.CFrame, Clock.AssemblyLinearVelocity = CFrame.new(0, 3000, 0), V(240, 0, 0)
	for _, Case in Cases do
		Case.Root.AssemblyAngularVelocity = V(0, Case.Spin, 0)
		Case.State = Case.Root.Parent.Humanoid:GetState().Name
		Case.Facing = Case.Root.CFrame
	end
	local Ticks = 0
	repeat
		RunService.PostSimulation:Wait()
		Ticks = math.round(Clock.Position.X)
		for _, Case in Cases do
			if Ticks > 0 and Ticks <= 12 and Ticks ~= Case.Tick then
				table.insert(Case, string.format("%.3f", math.max(Case.Root.AssemblyAngularVelocity.Y / Case.Spin, 0) ^ (1 / Ticks)))
				Case.Tick = Ticks
			end
		end
	until Ticks >= 60
	for _, Case in Cases do
		local _, Turned = Case.Facing:ToObjectSpace(Case.Root.CFrame):ToOrientation()
		local Far = if Case.Spin >= 0.05 then string.format("; turned by %.5f s of it", math.max(Turned / Case.Spin, 0)) else ""
		print(string.format("%s, spin %g: a tick leaves %s of it, %s%s (%s)", Case.Name, Case.Spin, Case[1] or "missing", if #Case > 1 then Case[#Case] else "missing", Far, Case.State))
	end
	Clock:Destroy()
end
--- server
Players.CharacterAutoLoads = false
local Floor = Instance.new("Part")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(2000, 1, 2000), V(0, -0.5, 0), workspace
local Spawn = Instance.new("SpawnLocation")
Spawn.Anchored, Spawn.Position, Spawn.Parent = true, V(0, 0.5, 600), workspace
local Cases = {}
local function Up(Root)
	Root.Parent:PivotTo(CFrame.new(Root.Position + V(0, 600, 0)))
end
for _, Type in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	local Master = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Type)
	if Master:FindFirstChild("Animate") then
		Master.Animate:Destroy()
	end
	local function Case(Name, Turns, Speed, Do)
		local Rig = Master:Clone()
		Rig:PivotTo(CFrame.new(#Cases % 10 * 60 - 300, 3.1, #Cases // 10 * 60))
		Rig.Humanoid.AutoRotate, Rig.Parent = Turns, workspace
		table.insert(Cases, { Name = `{Type.Name}, AutoRotate {if Turns then "on" else "off"}, {Name}`, Root = Rig.HumanoidRootPart, Spin = Speed, Do = Do })
	end
	for _, Turns in { false, true } do
		for _, Speed in { 0.001, 0.05, 1, 10, 100 } do
			Case("stands", Turns, Speed)
		end
		Case("falls", Turns, 1, Up)
		Case("falls", Turns, 0.001, Up)
	end
	Case("walks", false, 1, function(Root, Humanoid)
		Humanoid:Move(V(1, 0, 0))
	end)
	Case("walks as it falls", false, 1, function(Root, Humanoid)
		Up(Root)
		Humanoid:Move(V(1, 0, 0))
	end)
	Case("walked before", true, 1, function(Root, Humanoid)
		Humanoid:Move(V(1, 0, 0))
		task.wait(0.5)
		Humanoid:Move(V(0, 0, 0))
	end)
end
task.wait(1.5)
ShortFrames(60)
for _, Case in Cases do
	if Case.Do then
		task.spawn(Case.Do, Case.Root, Case.Root.Parent.Humanoid)
	end
end
task.wait(1)
Spin(Cases)
local Player = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
Player:LoadCharacterAsync()
P.meet("spawned")
P.meet("over")
--- client
P.meet("spawned")
local Character = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
local Root, Humanoid = Character:WaitForChild("HumanoidRootPart"), Character:WaitForChild("Humanoid")
task.wait(2)
for _, Turns in { true, false } do
	Humanoid.AutoRotate = Turns
	for _, Speed in { 0.001, 1, 10 } do
		Spin({ { Name = `the player's own, AutoRotate {if Turns then "on" else "off"}, stands`, Root = Root, Spin = Speed } })
	end
end
Character:PivotTo(CFrame.new(Root.Position + V(0, 200, 0)))
task.wait(0.5)
Spin({ { Name = "the player's own, AutoRotate off, falls", Root = Root, Spin = 1 } })
P.meet("over")
