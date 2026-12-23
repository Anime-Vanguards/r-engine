-- How near its point a MoveTo ends: within 1 stud across the ground, or within a sixteenth of the root's speed when that is more,
-- whichever way the root goes. WalkSpeed has no part in it. Each root stands still, stands still with a velocity written to it, or
-- drifts straight up with nothing holding it, so that its distance across the ground stays the same.
-- parity: physics=on
-- members: Humanoid.MoveToFinished
P.sync()
local RunService = game:GetService("RunService")
local V = Vector3.new
workspace.Gravity = 0
type Try = { Model: Model, Got: string }
local Tries: { Try } = {}
local function Start(Speed: number, Distance: number, Velocity: Vector3?, Free: boolean?): Try
	local Model = Instance.new("Model")
	local Root = Instance.new("Part")
	Root.Name, Root.Anchored, Root.CanCollide = "HumanoidRootPart", not Free, false
	Root.Position, Root.Parent = V(0, 300 + #Tries * 5, 0), Model
	local Humanoid = Instance.new("Humanoid")
	Humanoid.WalkSpeed, Humanoid.EvaluateStateMachine, Humanoid.Parent = Speed, not Free, Model
	Model.PrimaryPart = Root
	Model.Parent = workspace
	local Its = { Model = Model, Got = "no" }
	table.insert(Tries, Its)
	task.spawn(function()
		RunService.Heartbeat:Wait()
		RunService.Heartbeat:Wait()
		if Velocity then
			Root.AssemblyLinearVelocity = Velocity
		end
		Humanoid.MoveToFinished:Connect(function(Reached: boolean)
			Its.Got = tostring(Reached)
		end)
		Humanoid:MoveTo(Root.Position + V(Distance, 0, 0))
	end)
	return Its
end
local Lines: { { any } } = {}
local function Line(Label: string, Speed: number, Distances: { number }, Velocity: Vector3?, Free: boolean?)
	local Row: { any } = { Label }
	for _, Distance in Distances do
		table.insert(Row, { Distance, Start(Speed, Distance, Velocity, Free) })
	end
	table.insert(Lines, Row)
end
for _, Speed in { 0, 1, 8, 15, 16, 17, 20, 24, 32, 40, 64, 100, 250 } do
	Line(`WalkSpeed {Speed}`, Speed, { 0.98, 1.02, Speed / 16 * 0.98, Speed / 16 * 1.02, Speed / 16 * 1.5 })
end
for _, Velocity in { V(8, 0, 0), V(15, 0, 0), V(17, 0, 0), V(32, 0, 0), V(64, 0, 0), V(-64, 0, 0), V(0, 0, 64), V(0, 64, 0), V(0, -64, 0), V(48, 0, 64), V(30, 40, -120), V(250, 0, 0) } do
	for _, Speed in { 0, 16, 100 } do
		local Reach = Velocity.Magnitude / 16
		Line(`held at {Velocity}, WalkSpeed {Speed}`, Speed, { 0.98, 1.02, Reach * 0.98, Reach * 1.02 }, Velocity)
	end
end
for _, Rise in { 8, 15, 17, 32, 64, 100, 250, -64 } do
	local Reach = math.abs(Rise) / 16
	Line(`rising at {Rise}`, 16, { 0.98, 1.02, Reach * 0.98, Reach * 1.02 }, V(0, Rise, 0), true)
end
task.wait(0.5)
for _, Row in Lines do
	local Out = {}
	for Index = 2, #Row do
		table.insert(Out, `{string.format("%.4g", Row[Index][1])} {Row[Index][2].Got}`)
	end
	print(`{Row[1]}: {table.concat(Out, ", ")}`)
end
for _, Try in Tries do
	Try.Model:Destroy()
end
