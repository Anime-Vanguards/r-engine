-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- When a Humanoid that comes down on a seat sits: before it lands there, once the seat is the floor it senses, or only as it lands
-- (studio_seat_touch has who sits down at all). A rig without a player comes into the Workspace so many studs above a seat of its own, with
-- something off or on, and the line says whether it sits after its first step, later or not in a second and a half. Then a seat changes under
-- one that stands there. The rigs are the server's: no character is near
-- members: Humanoid.SeatPart, Humanoid.PlatformStand, Humanoid.EvaluateStateMachine, Humanoid:SetStateEnabled, Seat.Disabled, BasePart.CanTouch, BasePart.CanCollide
--- server
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local V = Vector3.new
Players.CharacterAutoLoads = false
P.player()
P.meet("ready")
local function Limb(Model, Name, Size, Position, Solid)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.Position, Part.CanCollide, Part.Parent = Name, Size, Position, Solid, Model
	return Part
end
local function Rig(Position)
	local Model = Instance.new("Model")
	local function Motor(Name, First, Second)
		local Joint = Instance.new("Motor6D")
		Joint.Name, Joint.Part0, Joint.Part1 = Name, First, Second
		Joint.C0 = First.CFrame:ToObjectSpace(Second.CFrame)
		Joint.Parent = First
	end
	local Root = Limb(Model, "HumanoidRootPart", V(2, 2, 1), Position, false)
	local Torso = Limb(Model, "Torso", V(2, 2, 1), Position, true)
	Motor("RootJoint", Root, Torso)
	Motor("Neck", Torso, Limb(Model, "Head", V(2, 1, 1), Position + V(0, 1.5, 0), true))
	for _, Side in { -1, 1 } do
		local Prefix = if Side < 0 then "Left" else "Right"
		Motor(Prefix .. " Shoulder", Torso, Limb(Model, Prefix .. " Arm", V(1, 2, 1), Position + V(Side * 1.5, 0, 0), false))
		Motor(Prefix .. " Hip", Torso, Limb(Model, Prefix .. " Leg", V(1, 2, 1), Position + V(Side * 0.5, -2, 0), false))
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType = Enum.HumanoidRigType.R6
	Humanoid.Parent = Model
	Model.PrimaryPart = Root
	return Humanoid, Root, Model
end
local Lines, Count, Left = {}, 0, 0
local function Legs(Model, Name, Value)
	for _, Part in { Model["Left Leg"], Model["Right Leg"] } do
		Part[Name] = Value
	end
end
-- a rig `Up` studs over a seat; `Before` sets both up, `After` runs once it stands there or sat for a second and a half
local function Case(Name, Up, Before, After, Class)
	Count += 1
	Left += 1
	local Slot = Count
	task.spawn(function()
		local X, Z = (Slot % 6) * 20 - 50, math.floor(Slot / 6) * 20
		local Seat = Instance.new(Class or "Seat")
		Seat.Anchored, Seat.Size, Seat.Position = true, V(3, 1, 3), V(X, 8, Z)
		local Humanoid, Root, Model = Rig(V(X, 11.5 + Up, Z))
		if Before then
			Before(Seat, Humanoid, Root, Model)
		end
		Seat.Parent = workspace
		task.wait(0.5)
		Model.Parent = workspace
		RunService.Heartbeat:Wait()
		RunService.Heartbeat:Wait()
		local First = Humanoid.SeatPart == Seat
		task.wait(1.5)
		local Says = if First then "after its first step" elseif Humanoid.SeatPart == Seat then "later" else "no"
		if After then
			After(Seat, Humanoid, Root, Model)
			task.wait(0.5)
			Says ..= if Humanoid.SeatPart == Seat then ", then yes" else ", then no"
		end
		Lines[Slot] = `{Name}, {Up} up: {Says}`
		Model:Destroy()
		Seat:Destroy()
		Left -= 1
	end)
end
for _, Up in { 0, 0.05, 0.25, 0.5, 1, 1.5, 3 } do
	Case("a seat", Up)
end
Case("a VehicleSeat", 0.5, nil, nil, "VehicleSeat")
Case("the root's CanTouch off", 1, function(_, _, Root)
	Root.CanTouch = false
end)
Case("the legs' CanTouch off", 1, function(_, _, _, Model)
	Legs(Model, "CanTouch", false)
end)
Case("all but the root's CanTouch off", 1, function(_, _, Root, Model)
	for _, Part in Model:GetChildren() do
		if Part:IsA("BasePart") and Part ~= Root then
			Part.CanTouch = false
		end
	end
end)
Case("the root's and the legs' CanTouch off", 1, function(_, _, Root, Model)
	Root.CanTouch = false
	Legs(Model, "CanTouch", false)
end)
Case("every part's CanTouch off", 1, function(_, _, _, Model)
	for _, Part in Model:GetChildren() do
		if Part:IsA("BasePart") then
			Part.CanTouch = false
		end
	end
end)
Case("the seat's CanTouch off, then on", 1, function(Seat)
	Seat.CanTouch = false
end, function(Seat)
	Seat.CanTouch = true
end)
Case("the same, the legs' off", 1, function(Seat, _, _, Model)
	Seat.CanTouch = false
	Legs(Model, "CanTouch", false)
end, function(Seat)
	Seat.CanTouch = true
end)
Case("the seat's CanCollide off", 1, function(Seat)
	Seat.CanCollide = false
end)
Case("the seat Disabled, then not", 1, function(Seat)
	Seat.Disabled = true
end, function(Seat)
	Seat.Disabled = false
end)
Case("PlatformStand", 1, function(_, Humanoid)
	Humanoid.PlatformStand = true
end)
Case("EvaluateStateMachine off", 1, function(_, Humanoid)
	Humanoid.EvaluateStateMachine = false
end)
Case("Seated off, then on", 1, function(_, Humanoid)
	Humanoid:SetStateEnabled(Enum.HumanoidStateType.Seated, false)
end, function(_, Humanoid)
	Humanoid:SetStateEnabled(Enum.HumanoidStateType.Seated, true)
end)
Case("the root anchored", 0.5, function(_, _, Root)
	Root.Anchored = true
end)
Case("the root anchored on it", 0, function(_, _, Root)
	Root.Anchored = true
end)
Case("the root anchored, then not", 0.5, function(_, _, Root)
	Root.Anchored = true
end, function(_, _, Root)
	Root.Anchored = false
end)
Case("stands on it, Disabled goes off, lifted 0.8", 0, function(Seat)
	Seat.Disabled = true
end, function(Seat, _, Root, Model)
	Seat.Disabled = false
	Model:PivotTo(Root.CFrame + V(0, 0.8, 0))
end)
Case("the same, lifted 3", 0, function(Seat)
	Seat.Disabled = true
end, function(Seat, _, Root, Model)
	Seat.Disabled = false
	Model:PivotTo(Root.CFrame + V(0, 3, 0))
	task.wait(0.5)
end)
Case("the same, lifted 0.8, the legs' CanTouch off", 0, function(Seat, _, _, Model)
	Seat.Disabled = true
	Legs(Model, "CanTouch", false)
end, function(Seat, _, Root, Model)
	Seat.Disabled = false
	Model:PivotTo(Root.CFrame + V(0, 0.8, 0))
end)
Case("the same, lifted 3, the legs' CanTouch off", 0, function(Seat, _, _, Model)
	Seat.Disabled = true
	Legs(Model, "CanTouch", false)
end, function(Seat, _, Root, Model)
	Seat.Disabled = false
	Model:PivotTo(Root.CFrame + V(0, 3, 0))
	task.wait(0.5)
end)
Case("the root's CanTouch off, then on, the legs' off", 0, function(_, _, Root, Model)
	Root.CanTouch = false
	Legs(Model, "CanTouch", false)
end, function(_, _, Root)
	Root.CanTouch = true
end)
Case("over a part beside a seat, carried over the seat", 1, function(Seat)
	Seat.Position += V(6, 0, 0)
	local Block = Instance.new("Part")
	Block.Anchored, Block.Size, Block.Position, Block.Parent = true, V(3, 1, 3), Seat.Position - V(6, 0, 0), workspace
end, function(Seat, _, Root, Model)
	Model:PivotTo(Root.CFrame + V(6, 0.8, 0))
	RunService.Heartbeat:Wait()
	RunService.Heartbeat:Wait()
	RunService.Heartbeat:Wait()
end)
while Left > 0 do
	RunService.Heartbeat:Wait()
end
for _, Line in Lines do
	print(Line)
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
