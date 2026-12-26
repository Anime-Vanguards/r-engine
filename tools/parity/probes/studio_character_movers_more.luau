-- What a mover does to a Humanoid's character in the air, with long legs, with twice the mass and at a fast walk (studio_character_movers
-- has the standing one): a jump under a BodyForce, a push down with a HipHeight, a push sideways past the grip and a weak BodyVelocity at a
-- WalkSpeed of 24.
-- "after ticks" lines give the value that many 240 Hz ticks after the change.
-- parity: physics=on
-- a server's rigs reach the clients: theirs stand elsewhere
local RunService = game:GetService("RunService")
local Level = if RunService:IsServer() then 2700 else 3300
local Count = 0
local function Rig(Options)
	Count += 1
	local Hip, R15 = Options.Hip or 0, Options.R15
	local At = Vector3.new((Count % 60) * 30, Level + Count // 60 * 100, 0)
	local Floor = Instance.new("Part")
	Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(28, 2, 400), At - Vector3.new(0, 1, 0), workspace
	local Model = Instance.new("Model")
	local Parts = {}
	local function Limb(Name, Size, Offset, To)
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.CanCollide, Part.Parent = Name, Size, At + Vector3.new(0, 3 + Hip, 0) + Offset, Name ~= "HumanoidRootPart", Model
		if Options.Density then
			Part.CustomPhysicalProperties = PhysicalProperties.new(Options.Density, 0.3, 0.5)
		end
		Parts[Name] = Part
		if To then
			local Joint = Instance.new("Motor6D")
			Joint.Name = if Name == "Head" then "Neck" else Name
			Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = Parts[To], Part, CFrame.new(Part.Position - Parts[To].Position), Parts[To]
		end
		return Part
	end
	local Root = Limb("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.zero)
	if R15 then
		Limb("LowerTorso", Vector3.new(2, 0.4, 1), Vector3.new(0, -0.8, 0), "HumanoidRootPart")
		Limb("UpperTorso", Vector3.new(2, 1.6, 1), Vector3.new(0, 0.2, 0), "LowerTorso")
		Limb("Head", Vector3.new(1, 1, 1), Vector3.new(0, 1.5, 0), "UpperTorso")
	else
		Limb("Torso", Vector3.new(2, 2, 1), Vector3.zero, "HumanoidRootPart")
		Limb("Head", Vector3.new(1, 1, 1), Vector3.new(0, 1.5, 0), "Torso")
		for Side, X in { Left = -1, Right = 1 } do
			Limb(`{Side} Arm`, Vector3.new(1, 2, 1), Vector3.new(X * 1.5, 0, 0), "Torso")
			Limb(`{Side} Leg`, Vector3.new(1, 2, 1), Vector3.new(X * 0.5, -2, 0), "Torso")
		end
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Model.PrimaryPart = if R15 then Enum.HumanoidRigType.R15 else Enum.HumanoidRigType.R6, Root
	Humanoid.HipHeight = if R15 then 2 + Hip else Hip
	Humanoid.Parent, Model.Parent = Model, workspace
	return { Model = Model, Root = Root, Humanoid = Humanoid, Floor = Floor }
end
local function Round(Number, Unit)
	local Text = string.format("%.2f", math.round(Number / Unit) * Unit)
	return if Text == "-0.00" then "0.00" else Text
end
local function Add(One, Class, Values)
	local Object = Instance.new(Class) :: any
	if not string.find(Class, "^Body") then
		Object.Attachment0 = Instance.new("Attachment", One.Root)
	end
	for Name, Value in Values do
		Object[Name] = Value
	end
	Object.Parent = One.Root
	return Object
end
local Waiting, Lines = 0, {}
local function Later(Body)
	Waiting += 1
	table.insert(Lines, "")
	local Index = #Lines
	task.spawn(function()
		Lines[Index] = Body()
		Waiting -= 1
	end)
end
local function Gone(One)
	One.Model:Destroy()
	One.Floor:Destroy()
end
-- a value after 0.4 s
local function Case(Name, Options, Body, Read)
	Later(function()
		local One = Rig(Options)
		task.wait(2)
		local From = One.Root.Position
		Body(One)
		task.wait(0.4)
		local Line = `{Name}: {One.Humanoid:GetState().Name} {Read(One, One.Root.Position - From)}`
		Gone(One)
		return Line
	end)
end
-- the value after so many ticks, with new rigs until a frame has ended on each of them
local function Ticks(Name, Options, Wanted, Unit, Before, Start, Read)
	Later(function()
		local Values, Missing = {}, #Wanted
		for _ = 1, 25 do
			local One = Rig(Options)
			task.wait(1.5)
			Before(One)
			task.wait(0.5)
			RunService.PostSimulation:Wait()
			local From, Passed = One.Root.Position.Y, 0
			local Watch = RunService.PreSimulation:Connect(function(Delta) Passed += Delta * 240 end)
			Start(One)
			while Passed < Wanted[#Wanted] do
				RunService.PostSimulation:Wait()
				local At = table.find(Wanted, math.round(Passed))
				if At and not Values[At] then
					Values[At] = Round(Read(One, From), Unit)
					Missing -= 1
				end
			end
			Watch:Disconnect()
			Gone(One)
			if Missing == 0 then break end
		end
		local Out = {}
		for At, Tick in Wanted do Out[At] = `{Tick} {Values[At]}` end
		return `{Name} after ticks: {table.concat(Out, ", ")}`
	end)
end
local Up, Side = Vector3.yAxis, -Vector3.zAxis
local function Nothing() end
local function Weight(One) return One.Root.AssemblyMass * workspace.Gravity end
local function Height(One, From) return One.Root.Position.Y - From end

for _, Weights in { 0, 0.8, 1.1, 1.5, 3 } do
	Ticks(`jump with a BodyForce of {Weights} weights up, height`, {}, { 8, 16, 32, 60 }, 0.1, function(One)
		if Weights > 0 then
			Add(One, "BodyForce", { Force = Up * Weight(One) * Weights })
		end
	end, function(One) One.Humanoid.Jump = true end, Height)
end

local function Sunk(_, Moved) return `height {Round(Moved.Y, 0.01)}` end
for _, Each in { { "R6", {} }, { "R6, HipHeight 2", { Hip = 2 } }, { "R15", { R15 = true } }, { "R15, HipHeight 4", { R15 = true, Hip = 2 } } } do
	Case(`{Each[1]}, VectorForce of 3.5 weights down`, Each[2], function(One)
		Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = Enum.ActuatorRelativeTo.World, Force = -Up * Weight(One) * 3.5 })
	end, Sunk)
end

for _, Each in { { 0.7, 12500 }, { 1.4, 20000 }, { 1.4, 50000 } } do
	Ticks(`density {Each[1]}, BodyForce of {Each[2]} sideways, speed`, { Density = Each[1] }, { 8, 24 }, 0.1, Nothing, function(One)
		Add(One, "BodyForce", { Force = Side * Each[2] })
	end, function(One) return -One.Root.AssemblyLinearVelocity.Z end)
end

for _, Held in { false, true } do
	Case(`WalkSpeed 24{if Held then ", held weakly" else ""}`, {}, function(One)
		One.Humanoid.WalkSpeed = 24
		if Held then
			Add(One, "BodyVelocity", { MaxForce = Vector3.one * 1000, Velocity = Vector3.zero })
		end
		One.Humanoid:Move(Side)
	end, function(One) return `speed {Round(-One.Root.AssemblyLinearVelocity.Z, 0.01)}` end)
end

while Waiting > 0 do
	task.wait()
end
for _, Line in Lines do
	print(Line)
end
