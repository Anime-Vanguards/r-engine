-- What a mover does to a Humanoid's character that stands or walks: the Humanoid's own forces are the ones it would use alone, and the
-- mover's come on top. One with enough force lifts it off its feet at once, a sideways force drives it at a steady speed, one that holds
-- it still stops its walk, and one that turns it does so whatever AutoRotate says. A BodyForce or BodyThrust the Humanoid counts as it
-- does gravity, and holds against, sideways with no more than its grip on the floor. It works two 240 Hz ticks at a time, and one where
-- a constraint is solved on it, where it is pushed more than a fifth of a stud down, or where it stands on a loose platform that is
-- awake: then the same force drives it slower, and a BodyForce not at all. (One at rest falls asleep after half a second and wakes again
-- a moment later, so only a turning one is here.) In the air it works tick by tick too and counts no force. A part that only follows it
-- is no mover of its own.
-- Lines are after 0.4 s; "ticks" lines give the height that many 240 Hz ticks after the force came. Heights that
-- settle, and speeds, are to 0.01, or to 0.02 where Studio's and r-engine's are 0.003 apart. On the way there Studio moves a body by the end speed of the Humanoid's two ticks, r-engine by each
-- tick's own, up to 0.05 studs apart, so a rising character's are coarser. Studio's heights after 8, 16, 24, 32 and 56 ticks, to 0.001:
--   VectorForce of 1.1 weights: 0.068 0.091 0.084 0.079 0.078; 1.3: 0.095 0.178 0.130 0.108 0.104; 1.4: 0.109 0.266 0.175 0.126 0.117;
--   1.7: 0.150 0.452 0.907 1.515; 3: 0.327 1.090 2.289 3.924
--   BodyForce of 1.5 weights: 0.018 0.026 0.028 0.029 0.029; 3: 0.037 0.052 0.057 0.058 0.058; 10: 0.122 0.173 0.188 0.193 0.194
-- parity: physics=on
-- members: LinearVelocity.MaxForce, AlignPosition.Position, VectorForce.Force, AlignOrientation.CFrame
-- members: AngularVelocity.AngularVelocity, AlignPosition.ReactionForceEnabled
-- a server's rigs reach the clients: theirs stand elsewhere
local Level = if game:GetService("RunService"):IsServer() then 1500 else 2100
local Count = 0
local function Rig(R15)
	Count += 1
	local At = Vector3.new(Count * 30, Level, 0)
	local Floor = Instance.new("Part")
	Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(28, 2, 400), At - Vector3.new(0, 1, 0), workspace
	local Model = Instance.new("Model")
	local Parts = {}
	local function Limb(Name, Size, Offset, To)
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.CanCollide, Part.Parent = Name, Size, At + Vector3.new(0, 3, 0) + Offset, Name ~= "HumanoidRootPart", Model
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
		for Side, X in { Left = -1, Right = 1 } do
			Limb(`{Side}UpperArm`, Vector3.new(1, 1, 1), Vector3.new(X * 1.5, 0.5, 0), "UpperTorso")
			Limb(`{Side}LowerArm`, Vector3.new(1, 0.7, 1), Vector3.new(X * 1.5, -0.35, 0), `{Side}UpperArm`)
			Limb(`{Side}Hand`, Vector3.new(1, 0.3, 1), Vector3.new(X * 1.5, -0.85, 0), `{Side}LowerArm`)
			Limb(`{Side}UpperLeg`, Vector3.new(1, 0.9, 1), Vector3.new(X * 0.5, -1.45, 0), "LowerTorso")
			Limb(`{Side}LowerLeg`, Vector3.new(1, 0.8, 1), Vector3.new(X * 0.5, -2.3, 0), `{Side}UpperLeg`)
			Limb(`{Side}Foot`, Vector3.new(1, 0.3, 1), Vector3.new(X * 0.5, -2.85, 0), `{Side}LowerLeg`)
		end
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
	Humanoid.HipHeight = if R15 then 2 else 0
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
end
local Waiting = 0
local Lines = {}
local RunService = game:GetService("RunService")
local Reads = {
	height = function(_, Moved) return `height {Round(Moved.Y, 0.01)}` end,
	held = function(_, Moved) return `height {Round(Moved.Y, 0.02)}` end,
	sunk = function(_, Moved) return `height {Round(Moved.Y, 0.1)}` end,
	rise = function(_, _, Speed) return `rising {Round(Speed.Y, 0.01)}` end,
	speed = function(_, _, Speed) return `speed {Round(-Speed.Z, 0.01)}` end,
	pace = function(_, _, Speed) return `speed {Round(-Speed.Z, 0.1)}` end,
	up = function(_, Moved) return `up {Round(Moved.Y, 1)}` end,
	state = function() return "" end,
	spin = function(One) return `spin {Round(One.Root.AssemblyAngularVelocity.Y, 0.01)}` end,
	turn = function(One)
		local _, Turned = One.Root.CFrame:ToEulerAnglesYXZ()
		return `turned {Round(Turned, 0.05)} spin {Round(One.Root.AssemblyAngularVelocity.Y, 0.1)}`
	end,
	lean = function(One) return `up vector {Round(One.Root.CFrame.UpVector.Y, 0.05)}` end,
}
local function Case(Name, Read, Body, R15)
	Waiting += 1
	local Index = Waiting
	local One = Rig(R15)
	task.delay(2, function()
		local From = One.Root.Position
		Body(One)
		task.wait(0.4)
		local Text = Reads[Read](One, One.Root.Position - From, One.Root.AssemblyLinearVelocity)
		Lines[Index] = string.gsub(`{Name}: {One.Humanoid:GetState().Name} {Text}`, " +$", "")
		One.Model:Destroy()
		One.Floor:Destroy()
		Waiting -= 1
	end)
end
-- the height (or the speed sideways) after so many ticks, to so much: with new rigs until a frame has ended on each of them
local function Ticks(Name, Wanted, Unit, Body, Speed, Falling)
	Waiting += 1
	local Index = Waiting
	task.spawn(function()
		local Heights = {}
		local Missing = #Wanted
		for _ = 1, 40 do
			local One = Rig()
			task.wait(1.5)
			if Falling then
				One.Floor:Destroy()
				task.wait(0.3)
			end
			RunService.PostSimulation:Wait()
			local From, Count = One.Root.Position.Y, 0
			local Watch = RunService.PreSimulation:Connect(function(Delta) Count += Delta * 240 end)
			Body(One)
			while Count < Wanted[#Wanted] do
				RunService.PostSimulation:Wait()
				local At = table.find(Wanted, math.round(Count))
				if At and not Heights[At] then
					Heights[At] = Round(if Speed then -One.Root.AssemblyLinearVelocity.Z else One.Root.Position.Y - From, Unit)
					Missing -= 1
				end
			end
			Watch:Disconnect()
			One.Model:Destroy()
			One.Floor:Destroy()
			if Missing == 0 then break end
		end
		local Out = {}
		for At, Tick in Wanted do Out[At] = `{Tick} {Heights[At]}` end
		Lines[Index] = `{Name}, {if Speed then "speed" else "height"} after ticks: {table.concat(Out, ", ")}`
		Waiting -= 1
	end)
end
local All, Up, Side = Vector3.one, Vector3.yAxis, -Vector3.zAxis
local World = Enum.ActuatorRelativeTo.World
for _, Force in { 1e5, 20000, 3000, 2700 } do
	Case(`BodyVelocity up with {Force}`, if Force > 5000 then "rise" else "height", function(One)
		Add(One, "BodyVelocity", { MaxForce = All * Force, Velocity = Up * 20 })
	end)
end
Case("LinearVelocity up", "rise", function(One) Add(One, "LinearVelocity", { MaxForce = 1e5, VectorVelocity = Up * 20 }) end)
Case("LinearVelocity up slowly", "rise", function(One) Add(One, "LinearVelocity", { MaxForce = 1e5, VectorVelocity = Up * 5 }) end)
Case("AlignPosition up", "up", function(One)
	Add(One, "AlignPosition", { Mode = Enum.PositionAlignmentMode.OneAttachment, MaxForce = 1e5, Responsiveness = 50, Position = One.Root.Position + Up * 5 })
end)
for _, Weights in { 1.1, 1.3, 1.4, 1.7, 2, 3 } do
	Case(`VectorForce of {Weights} weights up`, if Weights < 1.6 then "height" else "state", function(One)
		Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Up * One.Root.AssemblyMass * workspace.Gravity * Weights })
	end)
end
for _, Weights in { 1.5, 3, 10 } do
	Case(`BodyForce of {Weights} weights up`, "height", function(One)
		Add(One, "BodyForce", { Force = Up * One.Root.AssemblyMass * workspace.Gravity * Weights })
	end)
end
Case("BodyThrust of 10 weights up", "height", function(One)
	Add(One, "BodyThrust", { Force = Up * One.Root.AssemblyMass * workspace.Gravity * 10 })
end)
Case("BodyForce sideways", "speed", function(One) Add(One, "BodyForce", { Force = Side * 3000 }) end)
for _, Force in { 1e5, 5000, 2000, 1000 } do
	Case(`BodyVelocity sideways with {Force}`, "speed", function(One) Add(One, "BodyVelocity", { MaxForce = Vector3.new(Force, 0, Force), Velocity = Side * 50 }) end)
end
Case("VectorForce sideways", "speed", function(One) Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Side * 3000 }) end)
Case("walking, held", "speed", function(One)
	Add(One, "BodyVelocity", { MaxForce = All * 1e5, Velocity = Vector3.zero })
	One.Humanoid:Move(Side)
end)
Case("walking, held weakly", "speed", function(One)
	Add(One, "BodyVelocity", { MaxForce = All * 1000, Velocity = Vector3.zero })
	One.Humanoid:Move(Side)
end)
Case("walking, lifted", "rise", function(One)
	One.Humanoid:Move(Side)
	Add(One, "BodyVelocity", { MaxForce = Vector3.new(0, 1e5, 0), Velocity = Up * 20 })
end)
for _, Auto in { true, false } do
	local Words = if Auto then "AutoRotate" else "no AutoRotate"
	Case(`AlignOrientation, {Words}`, "turn", function(One)
		One.Humanoid.AutoRotate = Auto
		Add(One, "AlignOrientation", { Mode = Enum.OrientationAlignmentMode.OneAttachment, MaxTorque = 1e6, Responsiveness = 200, CFrame = CFrame.Angles(0, 2, 0) })
	end)
	Case(`AlignOrientation walking, {Words}`, "turn", function(One)
		One.Humanoid.AutoRotate = Auto
		One.Humanoid:Move(Side)
		Add(One, "AlignOrientation", { Mode = Enum.OrientationAlignmentMode.OneAttachment, MaxTorque = 1e6, Responsiveness = 200, CFrame = CFrame.Angles(0, 2, 0) })
	end)
	Case(`AngularVelocity, {Words}`, "spin", function(One)
		One.Humanoid.AutoRotate = Auto
		Add(One, "AngularVelocity", { MaxTorque = 1e6, AngularVelocity = Up * 7 })
	end)
end
Case("AngularVelocity with 10000", "spin", function(One) Add(One, "AngularVelocity", { MaxTorque = 10000, AngularVelocity = Up * 20 }) end)
Case("AlignOrientation leaning", "lean", function(One)
	Add(One, "AlignOrientation", { Mode = Enum.OrientationAlignmentMode.OneAttachment, MaxTorque = 1e6, Responsiveness = 200, CFrame = CFrame.Angles(0.6, 0, 0) })
end)
for _, Class in { "RopeConstraint", "SpringConstraint" } do
	Case(`{Class} from above`, "up", function(One)
		local Hook = Instance.new("Attachment", One.Floor)
		Hook.WorldPosition = One.Root.Position + Up * 8
		local Values: any = { Attachment1 = Hook }
		if Class == "RopeConstraint" then
			Values.Length = 5
		else
			Values.FreeLength, Values.Stiffness, Values.Damping = 1, 2000, 200
		end
		Add(One, Class, Values)
	end)
end
-- tick by tick: what the pair of ticks does (src/world/physics/humanoid/motion.rs compares its own with these)
local function Weigh(Class, Weights)
	return function(One)
		local Force = Up * One.Root.AssemblyMass * workspace.Gravity * Weights
		Add(One, Class, if Class == "BodyForce" then { Force = Force } else { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Force })
	end
end
for _, Weights in { 1.1, 1.3, 1.4 } do
	Ticks(`VectorForce of {Weights} weights`, { 56 }, 0.01, Weigh("VectorForce", Weights))
end
Ticks("VectorForce of 1.7 weights", { 24, 32 }, 0.1, Weigh("VectorForce", 1.7))
Ticks("VectorForce of 3 weights", { 8, 16 }, 0.5, Weigh("VectorForce", 3))
for _, Weights in { 1.5, 3, 10 } do
	Ticks(`BodyForce of {Weights} weights`, { 8, 24, 32, 56 }, 0.01, Weigh("BodyForce", Weights))
end
-- with a constraint solved on it, and on a loose platform
local function Hold(One)
	Add(One, "AlignOrientation", { Mode = Enum.OrientationAlignmentMode.OneAttachment, MaxTorque = 1e6, Responsiveness = 200, CFrame = One.Root.CFrame.Rotation })
end
Case("VectorForce sideways, held upright", "speed", function(One)
	Hold(One)
	Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Side * 3000 })
end)
Case("BodyForce sideways, held upright", "speed", function(One)
	Hold(One)
	Add(One, "BodyForce", { Force = Side * 3000 })
end)
Case("BodyForce of 3 weights up, turning", "height", function(One)
	Add(One, "AngularVelocity", { MaxTorque = 1e6, AngularVelocity = Up * 7 })
	Weigh("BodyForce", 3)(One)
end)
-- past what its feet hold, and in the air (at more than about 150 studs/s Studio works tick by tick, which moves what a tick reads)
local function Slide(Class, Newtons, Held)
	return function(One)
		if Held then Hold(One) end
		Add(One, Class, if Class == "BodyForce" then { Force = Side * Newtons } else { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Side * Newtons })
	end
end
Case("BodyForce of 8000 sideways", "speed", Slide("BodyForce", 8000))
for _, Class in { "BodyForce", "VectorForce" } do
	Ticks(`{Class} of 20000 sideways`, { 8, 24 }, 0.1, Slide(Class, 20000), true)
end
Ticks("BodyForce of 20000 sideways, held upright", { 8, 24 }, 0.1, Slide("BodyForce", 20000, true), true)
for _, Class in { "BodyForce", "VectorForce" } do
	Ticks(`{Class} of 3000 sideways in the air`, { 24, 56 }, 0.05, Slide(Class, 3000), true, true)
end
Ticks("BodyForce of 3000 sideways in the air, held upright", { 24, 56 }, 0.05, Slide("BodyForce", 3000, true), true, true)
-- down
Case("VectorForce of 1 weight down", "held", Weigh("VectorForce", -1))
Case("VectorForce of 10 weights down", "height", Weigh("VectorForce", -10))
Case("BodyForce of 10 weights down", "height", Weigh("BodyForce", -10))
Case("BodyVelocity down", "sunk", function(One) Add(One, "BodyVelocity", { MaxForce = All * 1e5, Velocity = Up * -20 }) end)
for _, Times in { 2, 50, 2000 } do
	for _, Way in { "up, turning", "strongly up" } do
		Case(`{Times} times its mass under it, pushed {Way}`, if Way == "strongly up" then "rise" else "held", function(One)
			-- (its floor let go on another, small enough to turn beside the next rig's)
			One.Floor.Size = Vector3.new(24, 2, 24)
			local Ground = One.Floor:Clone()
			Ground.Position -= Vector3.yAxis * 2
			Ground.Parent = workspace
			One.Model.Destroying:Once(function() Ground:Destroy() end)
			local Volume = One.Floor.Size.X * One.Floor.Size.Y * One.Floor.Size.Z
			One.Floor.CustomPhysicalProperties = PhysicalProperties.new(math.clamp(One.Root.AssemblyMass * Times / Volume, 0.0001, 100), 0.3, 0.5)
			One.Floor.Anchored = false
			if Way == "strongly up" then
				task.wait(0.5)
				Add(One, "BodyVelocity", { MaxForce = All * 1e5, Velocity = Up * 20 })
			else
				Add({ Root = One.Floor }, "AngularVelocity", { MaxTorque = 1e9, AngularVelocity = Up * 0.2 })
				task.wait(0.5)
				Weigh("VectorForce", 1.3)(One)
			end
		end)
	end
end
-- what follows it, with and without a reaction
for _, Reaction in { false, true } do
	Case(`walking, followed{if Reaction then ", with the reaction" else ""}`, "pace", function(One)
		local Part = Instance.new("Part")
		Part.Size, Part.CanCollide, Part.CFrame, Part.Parent = Vector3.one * 2, false, One.Root.CFrame * CFrame.new(5, 4, 0), One.Model
		local Goal = Instance.new("Attachment", One.Root)
		Goal.Position = Vector3.new(5, 4, 0)
		Add({ Root = Part }, "AlignPosition", { Attachment1 = Goal, MaxForce = 5000, Responsiveness = 50, ReactionForceEnabled = Reaction })
		One.Humanoid:Move(Side)
	end)
end
-- up fast with nothing to stand on, and what a force leaves when it goes
Case("300 studs/s up, pushed sideways", "state", function(One)
	Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Side * 100 })
	One.Root.AssemblyLinearVelocity = Up * 300
end)
Case("BodyForce sideways gone, another push stays", "speed", function(One)
	Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Up * 100 })
	Add(One, "BodyForce", { Force = Side * 3000 })
	task.wait(0.2)
	One.Root:FindFirstChildOfClass("BodyForce"):Destroy()
end)
-- an R15
Case("R15, BodyVelocity up", "rise", function(One) Add(One, "BodyVelocity", { MaxForce = All * 1e5, Velocity = Up * 20 }) end, true)
Case("R15, VectorForce of 1.3 weights up", "height", Weigh("VectorForce", 1.3), true)
Case("R15, BodyForce of 10 weights up", "height", Weigh("BodyForce", 10), true)
Case("R15, VectorForce sideways", "speed", function(One) Add(One, "VectorForce", { ApplyAtCenterOfMass = true, RelativeTo = World, Force = Side * 3000 }) end, true)
Case("R15, AngularVelocity with 10000", "spin", function(One) Add(One, "AngularVelocity", { MaxTorque = 10000, AngularVelocity = Up * 20 }) end, true)
while Waiting > 0 do
	task.wait()
end
for _, Line in Lines do
	print(Line)
end
