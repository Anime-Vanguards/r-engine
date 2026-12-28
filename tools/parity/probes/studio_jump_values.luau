-- Whether the tick after a jump from exact rest has gravity, by launch speed, weight and height.
-- parity: physics=on
local RunService = game:GetService("RunService")
local Count = 0
local function Rig(Level: number, Head: number)
	Count += 1
	local At = Vector3.new((Count % 40) * 30, Level, Count // 40 * 420)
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
	Limb("Torso", Vector3.new(2, 2, 1), Vector3.zero, "HumanoidRootPart")
	Limb("Head", Vector3.new(Head, 1, 1), Vector3.new(0, 1.5, 0), "Torso")
	for Side, X in { Left = -1, Right = 1 } do
		Limb(`{Side} Arm`, Vector3.new(1, 2, 1), Vector3.new(X * 1.5, 0, 0), "Torso")
		Limb(`{Side} Leg`, Vector3.new(1, 2, 1), Vector3.new(X * 0.5, -2, 0), "Torso")
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Model.PrimaryPart = Enum.HumanoidRigType.R6, Root
	Humanoid.HipHeight = 0
	Humanoid.Parent, Model.Parent = Model, workspace
	return { Model = Model, Root = Root, Humanoid = Humanoid, Floor = Floor }
end

local Lines, Waiting = {}, 0
local function Frames(Number) for _ = 1, Number do RunService.PostSimulation:Wait() end end
type Case = { Power: number?, Height: number?, Level: number, Head: number }
local function Jump(Group: string, Case: Case, Wave: number)
	Waiting += 1
	table.insert(Lines, "")
	local Index = #Lines
	task.spawn(function()
		Frames(Wave * 5)
		local One = Rig(Case.Level, Case.Head)
		local Humanoid, Root = One.Humanoid, One.Root
		Humanoid.UseJumpPower = Case.Power ~= nil
		if Case.Power then Humanoid.JumpPower = Case.Power else Humanoid.JumpHeight = Case.Height end
		local Pull = workspace.Gravity / 240
		local Ticks = 0
		while Ticks < 240 do Ticks += RunService.PostSimulation:Wait() * 240 end
		local Speed0, From, Mass = Root.AssemblyLinearVelocity.Y, Root.Position.Y, Root.AssemblyMass
		Humanoid.Jump = true
		local Passed, Out = 0, "no launch"
		for _ = 1, 20 do
			Passed += RunService.PostSimulation:Wait() * 240
			local Speed, Number, Up = Root.AssemblyLinearVelocity.Y, math.round(Passed), Root.Position.Y - From
			if Speed > 2 and Number >= 2 then
				-- N ticks after the launch at speed s, a tick's fall g: g N (N - 1) / 2 of rise is missing without the extra tick
				Out = `extra {math.abs(math.round(Number * (Number - 1) / 2 - (240 * Up - Number * Speed) / Pull))}`
				break
			end
		end
		Lines[Index] = string.format("%s %s: %s, mass %.9g, moving at %.3g", Group, if Case.Power then `power {Case.Power}` else `height {Case.Height}`, Out, Mass, Speed0)
		One.Model:Destroy()
		One.Floor:Destroy()
		Waiting -= 1
	end)
end
local Wave = 0
local function Next() Wave += 1 return Wave % 8 end
for Power = 10, 100, 2 do
	Jump("light", { Power = Power, Level = 200, Head = 1 }, Next())
	Jump("heavy", { Power = Power, Level = 200, Head = 2 }, Next())
	Jump("low", { Power = Power, Level = 32, Head = 2 }, Next())
end
for Height = 1, 20 do
	Jump("light", { Height = Height, Level = 200, Head = 1 }, Next())
	Jump("heavy", { Height = Height, Level = 200, Head = 2 }, Next())
end
for Head = 1.1, 3, 0.1 do
	Jump(`head {math.round(Head * 10)}`, { Power = 50, Level = 200, Head = Head }, Next())
	Jump(`head {math.round(Head * 10)}`, { Height = 7.2, Level = 200, Head = Head }, Next())
end
repeat task.wait() until Waiting == 0
print(`{#Lines} jumps`)
for _, Line in Lines do print(Line) end
