-- The tick after a jump: a Humanoid that stood still, vertically, has no gravity in it. What it stands on, a mover and a written speed change.
-- parity: physics=on
local RunService = game:GetService("RunService")
local Level = if RunService:IsServer() then 200 else 500
local Count = 0
local function Rig(Build: (Vector3) -> (), R15: boolean?)
	Count += 1
	local At = Vector3.new((Count % 40) * 30, Level + Count // 40 * 60, 0)
	Build(At)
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
	return { Model = Model, Root = Root, Humanoid = Humanoid }
end

local Cases, Counts, Waiting = {}, {}, 0
local Repeats = 4
local function Ticks(Number: number)
	local Passed = 0
	while Passed < Number do Passed += RunService.PostSimulation:Wait() * 240 end
end
local function Block(At: Vector3, Size: Vector3, Anchored: boolean): Part
	local Part = Instance.new("Part")
	Part.Anchored, Part.Size, Part.Position, Part.Parent = Anchored, Size, At, workspace
	return Part
end
local function Slope(Degrees: number)
	return function(At: Vector3)
		local Part = Block(At, Vector3.new(24, 2, 40), true)
		Part.CFrame = CFrame.new(At) * CFrame.Angles(0, 0, math.rad(Degrees)) * CFrame.new(0, -1, 0)
		return nil
	end
end
local function Stair(Offset: number, Height: number)
	return function(At: Vector3)
		Block(At + Vector3.new(Offset - 6, -1, 0), Vector3.new(12, 2, 20), true)
		if Height > 0 then Block(At + Vector3.new(Offset + 6, -1 - Height, 0), Vector3.new(12, 2, 20), true) end
		return nil
	end
end
local function Conveyor(At: Vector3)
	Block(At - Vector3.yAxis, Vector3.new(28, 2, 40), true).AssemblyLinearVelocity = Vector3.zAxis * 3
	return nil
end
local function Carried(At: Vector3)
	local Part = Block(At - Vector3.yAxis, Vector3.new(16, 2, 16), true)
	return function() Part.CFrame += Vector3.zAxis / 20 end
end
local function Loose(At: Vector3)
	Block(At - Vector3.yAxis, Vector3.new(16, 2, 16), false)
	Block(At - Vector3.yAxis * 3, Vector3.new(20, 2, 20), true)
	return nil
end
type Options = { Build: ((Vector3) -> (() -> ())?)?, R15: boolean?, Height: boolean?, Walk: Vector3?, Stops: boolean?, Force: number?, Write: number?, Again: boolean? }
-- How many ticks after the launch had no gravity: from the rise and the speed of one sample, whatever the launch's own speed was.
local function Launch(Humanoid: Humanoid, Root: BasePart): number
	local From, Passed = Root.Position.Y, 0
	Humanoid.Jump = true
	for _ = 1, 20 do
		Passed += RunService.PostSimulation:Wait() * 240
		local Speed, Number = Root.AssemblyLinearVelocity.Y, math.round(Passed)
		if Speed > 30 and Number >= 2 then
			return math.round(Number * (Number - 1) / 2 - ((Root.Position.Y - From) * 240 - Number * Speed) / (workspace.Gravity / 240)) + 0
		end
	end
	return -1
end
local function Jump(Name: string, Options: Options)
	table.insert(Cases, Name)
	Counts[Name] = {}
	for Repeat = 1, Repeats do
		Waiting += 1
		task.spawn(function()
			for _ = 1, Repeat * 5 do RunService.PostSimulation:Wait() end
			local Step: (() -> ())?
			local One = Rig(function(At) Step = (Options.Build or Slope(0))(At) end, Options.R15)
			local Humanoid, Root = One.Humanoid, One.Root
			Humanoid.UseJumpPower, Humanoid.JumpPower, Humanoid.JumpHeight = not Options.Height, 50, 7.2
			local Moves = Step and RunService.PreSimulation:Connect(Step)
			if Options.Force then
				local Force = Instance.new("BodyForce")
				Force.Force, Force.Parent = Vector3.yAxis * Root.AssemblyMass * workspace.Gravity * Options.Force, Root
			end
			Ticks(480)
			if Options.Walk then
				Humanoid:Move(Options.Walk)
				Ticks(120)
				if Options.Stops then
					Humanoid:Move(Vector3.zero)
					Ticks(120)
				end
			end
			if Options.Again then
				Launch(Humanoid, Root)
				Ticks(480)
			end
			if Options.Write then Root.AssemblyLinearVelocity = Vector3.yAxis * Options.Write end
			table.insert(Counts[Name], Launch(Humanoid, Root))
			if Moves then Moves:Disconnect() end
			One.Model:Destroy()
			Waiting -= 1
		end)
	end
end

Jump("R6, JumpPower", {})
Jump("R6, JumpHeight", { Height = true })
Jump("R15, JumpPower", { R15 = true })
Jump("R15, JumpHeight", { R15 = true, Height = true })
Jump("R6, walking", { Walk = Vector3.zAxis })
Jump("R15, walking", { Walk = Vector3.zAxis, R15 = true })
Jump("R6, after a walk", { Walk = Vector3.zAxis, Stops = true })
Jump("R15, after a walk", { Walk = Vector3.zAxis, Stops = true, R15 = true })
Jump("R6, after a jump", { Again = true })
Jump("R15, after a jump", { Again = true, R15 = true })
for _, Degrees in { 10, 25, 40 } do
	Jump(`on a slope of {Degrees}`, { Build = Slope(Degrees) })
end
Jump("across a slope of 25", { Build = Slope(25), Walk = Vector3.zAxis })
for _, Offset in { 0.6, 0.2, -0.2, -0.6 } do
	Jump(`on a stair of 1, {Offset} from its edge`, { Build = Stair(Offset, 1) })
end
Jump("at the end of a floor, 0.2 from it", { Build = Stair(0.2, 0) })
Jump("at the end of a floor, 0.3 past it", { Build = Stair(-0.3, 0) })
Jump("on a conveyor", { Build = Conveyor })
Jump("on a floor its CFrame moves sideways", { Build = Carried })
Jump("on a loose platform", { Build = Loose })
for _, Force in { 0, 0.02 } do
	Jump(`BodyForce of {Force} weights`, { Force = Force })
end
for _, Speed in { 0, 1e-6, 4e-6, 8e-6, 1.4e-5, 3e-5, 8e-5, 3e-4, 9e-4, 2e-3, 0.01, 0.1, 1, -1e-6, -1.4e-5, -0.01 } do
	Jump(string.format("%g studs/s up written as it jumps", Speed), { Write = Speed })
end
repeat task.wait() until Waiting == 0
print(`{#Cases} cases, {Repeats} jumps each: how many ticks after the launch have no gravity`)
for _, Name in Cases do
	table.sort(Counts[Name])
	print(`{Name}: {table.concat(Counts[Name], " ")}`)
end
