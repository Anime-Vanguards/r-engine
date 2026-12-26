-- parity: loopback place=studio physics=on
-- A Humanoid whose character a mover pushes works its force out for two 240 Hz ticks at once, whoever moves the character: a player's own
-- character and a copy of it on the player's client, a copy on the server and the player's character held by the server. A sideways
-- speed is given as so many times what the push alone adds in a tick: 1.60 tick by tick, 2.33 in pairs.
local Along = -Vector3.zAxis

local function Round(Number, Unit)
	return string.format("%.2f", math.round(Number / Unit) * Unit)
end

local function Pushed(Root, Home, Force)
	Root.Parent:PivotTo(Home)
	Root.AssemblyLinearVelocity = Vector3.zero
	task.wait(1.5)
	local From = Root.Position
	local Mover = Instance.new("VectorForce")
	Mover.Attachment0, Mover.ApplyAtCenterOfMass, Mover.RelativeTo = Root:FindFirstChildOfClass("Attachment"), true, Enum.ActuatorRelativeTo.World
	Mover.Force = Force * Root.AssemblyMass
	Mover.Parent = Root
	task.wait(1)
	local Speed, Moved = Root.AssemblyLinearVelocity, Root.Position - From
	Mover:Destroy()
	return Speed, Moved
end

local function Subject(Name, Character, Home)
	local Root = Character:WaitForChild("HumanoidRootPart")
	Character:WaitForChild("Humanoid")
	print(Name, "pushed sideways: speed", Round(Pushed(Root, Home, Along * 252):Dot(Along) / 1.05, 0.05))
	print(Name, "pushed up: height", Round(select(2, Pushed(Root, Home, Vector3.yAxis * workspace.Gravity * 1.3)).Y, 0.01))
end

local function Copy(Character, At)
	Character.Archivable = true
	local Made = Character:Clone()
	Made.Name = "Copy"
	for _, Each in Made:GetDescendants() do
		if Each:IsA("LuaSourceContainer") then
			Each:Destroy()
		end
	end
	Made:PivotTo(At)
	Made.Parent = workspace
	return Made
end
local function Place(Lane)
	return CFrame.new(500 + Lane * 20, 54.5, 150)
end
--- server
local Me = P.player()
local Floor = Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Duration, Floor.Parent = true, Vector3.new(200, 2, 400), Vector3.new(540, 50, 0), 0, workspace
while Me.Character == nil do
	task.wait()
end
Me:LoadCharacterAsync()
P.meet("spawned")
P.meet("client done")
local Mine = Me.Character
local Rig = Copy(Mine, Place(4))
Rig.HumanoidRootPart:SetNetworkOwner(nil)
Subject("a copy on the server", Rig, Place(4))
Mine.HumanoidRootPart:SetNetworkOwner(nil)
task.wait(0.5)
Subject("the player's character held by the server", Mine, Place(6))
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
Subject("the player's own character", Player.Character, Place(0))
Subject("a copy on the client", Copy(Player.Character, Place(2)), Place(2))
P.meet("client done")
P.meet("done")
