-- A Humanoid that runs, lands or climbs with its root's up vector below 0.7 (45.57 degrees) falls over: FallingDown at its next step, and
-- 3 s later GettingUp, which lasts until the up vector is over 0.9 (25.84 degrees). One in Freefall or GettingUp, or with FallingDown
-- disabled, doesn't fall. One with its root anchored at a tilt falls too and gets up for as long as it lies so. And which limbs collide
-- in each state: all but the head and the root in FallingDown, Ragdoll, Physics, Swimming and Flying, none in Jumping, else the torso
-- alone. Every change of state sets them, one between two states with the same limbs too; the root's is set only by a death with
-- BreakJointsOnDeath on, even where RequiresNeck is off and the joints hold, the head's by none.
-- parity: physics=on
-- members: Humanoid:GetState, Humanoid:ChangeState, Humanoid:SetStateEnabled, Humanoid.StateChanged, BasePart.CanCollide
local RunService = game:GetService("RunService")
local States = Enum.HumanoidStateType
-- a server's rigs reach the clients: theirs stand elsewhere
local Level = if RunService:IsServer() then 1700 else 2400
local Count = 0
local function Rig(R15)
	Count += 1
	local At = Vector3.new(Count * 40, Level, 0)
	local Floor = Instance.new("Part")
	Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, Vector3.new(38, 2, 38), At - Vector3.new(0, 1, 0), workspace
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
	return { Model = Model, Root = Root, Humanoid = Humanoid, Floor = Floor, Parts = Parts, R15 = R15 }
end
local function Collides(One)
	local Torso, Limbs, Other = {}, {}, {}
	for Name, Part in One.Parts do
		local To = if string.find(Name, "Torso") then Torso elseif Name == "Head" or Name == "HumanoidRootPart" then Other else Limbs
		if Name == "Head" then
			continue
		end
		table.insert(To, Part.CanCollide)
	end
	local function Word(List)
		local On = 0
		for _, Collide in List do
			On += if Collide then 1 else 0
		end
		return if On == 0 then "no" elseif On == #List then "yes" else "some"
	end
	return `torso {Word(Torso)} limbs {Word(Limbs)} root {Word(Other)}`
end
local Waiting = 0
local Lines = {}
local function Case(Name, R15, Body)
	Waiting += 1
	local Index = Waiting
	Lines[Index] = ""
	local One = Rig(R15)
	local Out = {}
	task.delay(2, function()
		One.Humanoid.StateChanged:Connect(function(_, New)
			table.insert(Out, New.Name)
		end)
		Body(One, Out)
		Lines[Index] = `{Name}: {if #Out == 0 then "stands" else table.concat(Out, " > ")}`
		One.Model:Destroy()
		One.Floor:Destroy()
		Waiting -= 1
	end)
end
for _, R15 in { false, true } do
	local Kind = if R15 then "R15" else "R6"
	for _, Degrees in { 30, 45.5, 45.6, 60, 90, 180 } do
		for _, Axis in { "pitch", "roll" } do
			local Turn = if Axis == "pitch" then CFrame.Angles(math.rad(Degrees), 0, 0) else CFrame.Angles(0, 0, math.rad(Degrees))
			Case(`{Kind} {Axis} {Degrees}, held`, R15, function(One)
				local Pose = One.Root.CFrame * Turn
				local Hold = RunService.PreAnimation:Connect(function()
					One.Root.CFrame, One.Root.AssemblyLinearVelocity, One.Root.AssemblyAngularVelocity = Pose, Vector3.zero, Vector3.zero
				end)
				task.wait(0.3)
				Hold:Disconnect()
			end)
		end
	end
	for _, Degrees in { 10, 25.75, 25.875, 40 } do
		Case(`{Kind} getting up, held at {Degrees}`, R15, function(One)
			local Pose = One.Root.CFrame * CFrame.Angles(math.rad(Degrees), 0, 0)
			local Hold = RunService.PreAnimation:Connect(function()
				One.Root.CFrame, One.Root.AssemblyLinearVelocity, One.Root.AssemblyAngularVelocity = Pose, Vector3.zero, Vector3.zero
			end)
			RunService.PreAnimation:Wait()
			One.Humanoid:ChangeState(States.GettingUp)
			task.wait(0.3)
			Hold:Disconnect()
		end)
	end
	-- (asked for each while FallingDown is off, so that the tilt is met in it)
	for _, Name in { "Landed", "Climbing" } do
		for _, Degrees in { 45.5, 45.6 } do
			Case(`{Kind} {Name} at {Degrees}, held`, R15, function(One, Out)
				local Pose = One.Root.CFrame * CFrame.Angles(math.rad(Degrees), 0, 0)
				One.Humanoid:SetStateEnabled(States.FallingDown, false)
				local Hold = RunService.PreAnimation:Connect(function()
					One.Root.CFrame, One.Root.AssemblyLinearVelocity, One.Root.AssemblyAngularVelocity = Pose, Vector3.zero, Vector3.zero
				end)
				task.wait(0.1)
				One.Humanoid:ChangeState((States :: any)[Name])
				One.Humanoid:SetStateEnabled(States.FallingDown, true)
				task.wait(0.3)
				Hold:Disconnect()
			end)
		end
	end
	local Turn = CFrame.Angles(math.rad(80), 0, 0)
	for _, Fall in { { "on its front", Turn }, { "on its back", Turn:Inverse() }, { "on its side", CFrame.Angles(0, 0, math.rad(80)) } } do
		local Way, Lying = Fall[1] :: string, Fall[2] :: CFrame
		Case(`{Kind} falls and gets up {Way}`, R15, function(One, Out)
			One.Root.CFrame *= Lying
			task.wait(2.5)
			table.insert(Out, "2.5 s")
			One.Humanoid.StateChanged:Connect(function(_, New)
				if New == States.GettingUp then
					task.wait(0.25)
					table.insert(Out, "0.25 s")
				end
			end)
			task.wait(2)
		end)
	end
	Case(`{Kind} anchored, tilted`, R15, function(One, Out)
		One.Root.Anchored = true
		One.Root.CFrame *= Turn
		task.wait(4.5)
		table.insert(Out, "4.5 s")
		One.Root.CFrame *= Turn:Inverse()
		task.wait(0.3)
	end)
	Case(`{Kind} walking`, R15, function(One)
		One.Humanoid:Move(Vector3.xAxis)
		task.wait(0.1)
		One.Root.CFrame *= Turn
		task.wait(0.3)
	end)
	Case(`{Kind} FallingDown disabled`, R15, function(One)
		One.Humanoid:SetStateEnabled(States.FallingDown, false)
		One.Root.CFrame *= Turn
		task.wait(0.3)
	end)
	Case(`{Kind} in the air`, R15, function(One)
		One.Root.CFrame += Vector3.new(0, 60, 0)
		task.wait(0.3)
		One.Root.CFrame *= Turn
		task.wait(0.2)
	end)
	Case(`{Kind} platform standing`, R15, function(One)
		One.Humanoid.PlatformStand = true
		task.wait(0.1)
		One.Root.CFrame *= Turn
		task.wait(0.3)
	end)
	for _, Name in { "FallingDown", "Ragdoll", "Physics", "Swimming", "Flying", "Jumping", "Freefall", "Seated", "PlatformStanding", "Climbing", "Dead" } do
		Case(`{Kind} asked for {Name}`, R15, function(One, Out)
			One.Humanoid.BreakJointsOnDeath = false
			local Said = {}
			One.Humanoid.StateChanged:Connect(function(_, New)
				if #Said < 2 then
					table.insert(Said, `{New.Name} {Collides(One)}`)
				end
			end)
			One.Humanoid:ChangeState((States :: any)[Name])
			task.wait(0.8)
			table.clear(Out)
			table.move(Said, 1, #Said, 1, Out)
		end)
	end
	-- the flags a script turned over, after a change between two states with the same limbs
	for _, Pair in { { "Physics", "Ragdoll" }, { "Seated", "Landed" } } do
		Case(`{Kind} {Pair[1]}, flags turned over, {Pair[2]}`, R15, function(One, Out)
			if Pair[1] == "Seated" then
				One.Humanoid.Sit = true
			else
				One.Humanoid:ChangeState((States :: any)[Pair[1]])
			end
			task.wait(0.15)
			for _, Part in One.Parts do
				Part.CanCollide = not Part.CanCollide
			end
			task.wait(0.15)
			table.insert(Out, `turned over {Collides(One)} head {One.Parts.Head.CanCollide}`)
			local Told = false
			One.Humanoid.StateChanged:Connect(function()
				if not Told then
					Told = true
					table.insert(Out, `{Collides(One)} head {One.Parts.Head.CanCollide}`)
				end
			end)
			One.Humanoid:ChangeState((States :: any)[Pair[2]])
			task.wait(0.03)
			-- (up to that change: when the next one comes is a matter of frames)
			table.move({}, 1, #Out - 4, 5, Out)
		end)
	end
	-- the root's: a death with BreakJointsOnDeath on, and a torso that is gone
	for _, How in { "dies", "dies, BreakJointsOnDeath off", "goes limp without a torso", "dies without a torso, BreakJointsOnDeath off" } do
		Case(`{Kind} {How}`, R15, function(One, Out)
			One.Humanoid.RequiresNeck = false
			One.Humanoid.BreakJointsOnDeath = How == "dies"
			if string.find(How, "without") then
				One.Parts[if R15 then "LowerTorso" else "Torso"]:Destroy()
				task.wait(0.1)
			end
			One.Humanoid.StateChanged:Connect(function(_, New)
				table.insert(Out, `root {One.Root.CanCollide} in {New.Name}`)
			end)
			One.Humanoid:ChangeState(if string.find(How, "dies") then States.Dead else States.Ragdoll)
			task.wait(0.03)
			table.move({}, 1, #Out - 2, 3, Out)
		end)
	end
end
while Waiting > 0 do
	RunService.Heartbeat:Wait()
end
for _, Line in Lines do
	print(Line)
end
