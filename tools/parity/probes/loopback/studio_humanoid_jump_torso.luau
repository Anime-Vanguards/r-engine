-- parity: loopback place=studio physics=on
-- A player's own character jumps: whether its torso collides in each state it goes through, on its own client, which moves it, and on the
-- server, which only hears of it. Three jumps, read at each StateChanged and at each Heartbeat
-- (a server can miss a short state, so it only says what it never saw).
local RunService = game:GetService("RunService")
local Never = { Running = "off", Jumping = "on", Freefall = "off", Landed = "off" }
local function Watch(Side, Humanoid, Jump)
	local Torso = Humanoid.Parent:WaitForChild("UpperTorso", 5) or Humanoid.Parent:WaitForChild("Torso", 5)
	local Seen = { changes = {}, heartbeats = {} }
	local function Note(Where, State)
		local Now = if Torso.CanCollide then "on" else "off"
		Seen[Where][`{State.Name} {Now}`] = true
	end
	local Heard = {
		Humanoid.StateChanged:Connect(function(_, New)
			Note("changes", New)
		end),
		RunService.Heartbeat:Connect(function()
			Note("heartbeats", Humanoid:GetState())
		end),
	}
	for Number = 1, 3 do
		P.meet(`jump {Number}`)
		if Jump then
			Jump()
		end
		P.meet(`landed {Number}`)
	end
	task.wait(0.5)
	for _, Each in Heard do
		Each:Disconnect()
	end
	for _, Where in { "changes", "heartbeats" } do
		for _, State in { "Running", "Jumping", "Freefall", "Landed" } do
			print(`{Side}, {Where}, {State} with the torso {Never[State]}: {Seen[Where][`{State} {Never[State]}`] == true}`)
		end
	end
	return Seen
end
--- server
local Me = P.player()
local Floor = Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Duration, Floor.Parent = true, Vector3.new(60, 2, 60), Vector3.new(500, 50, 0), 0, workspace
while Me.Character == nil do
	task.wait()
end
Me:LoadCharacterAsync()
P.meet("spawned")
P.meet("stands")
Watch("server", Me.Character:WaitForChild("Humanoid"))
P.meet("done")
--- client
P.meet("spawned")
local Player = game:GetService("Players").LocalPlayer
local Deadline = os.clock() + 30
local Humanoid
repeat
	task.wait()
	Humanoid = Player.Character and Player.Character:FindFirstChildOfClass("Humanoid")
until Humanoid and Humanoid.FloorMaterial ~= Enum.Material.Air and Humanoid:GetState() == Enum.HumanoidStateType.Running or os.clock() > Deadline
task.wait(1)
P.meet("stands")
local Seen = Watch("client", Humanoid, function()
	local Until = os.clock() + 15
	repeat
		Humanoid.Jump = true
		RunService.PreSimulation:Wait()
	until Humanoid:GetState() == Enum.HumanoidStateType.Freefall or os.clock() > Until
	while Humanoid:GetState() ~= Enum.HumanoidStateType.Running and os.clock() < Until do
		task.wait()
	end
end)
print(`client: it jumped {Seen.changes["Jumping off"] == true}, fell {Seen.changes["Freefall on"] == true} and landed {Seen.changes["Landed on"] == true}`)
P.meet("done")
