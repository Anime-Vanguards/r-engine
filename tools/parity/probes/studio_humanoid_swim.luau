-- A character in Terrain water: how fast it swims and how it lies, where it floats, how it rests on a floor, what Jump does under water
-- and at the surface, and how it gets in and out. Every number is one the rig has settled at, or is the same whatever the frame rate.
-- parity: physics=on
-- members: Humanoid.Swimming
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Terrain = workspace.Terrain
local V = Vector3.new
local TOP = 240
Terrain:FillBlock(CFrame.new(0, TOP / 2, 0), V(1200, TOP, 480), Enum.Material.Water)
local Kinds = { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 }
type Swimmer = { Model: Model, Humanoid: Humanoid, Root: BasePart, States: { string }, Speeds: { number } }

local function Num(Value: number, Digits: number): string
	local Text = string.format(`%.{Digits}f`, Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Vec(Value: Vector3): string
	return `{Num(Value.X, 1)} {Num(Value.Y, 1)} {Num(Value.Z, 1)}`
end
local function Rig(Kind: Enum.HumanoidRigType, Place: Vector3, Density: number?): Swimmer
	local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Kind)
	local Humanoid = Model:FindFirstChildOfClass("Humanoid") :: Humanoid
	Humanoid.BreakJointsOnDeath = false
	if Density then
		for _, Part in Model:GetChildren() do
			if Part:IsA("BasePart") then
				Part.CustomPhysicalProperties = PhysicalProperties.new(Density, 0.3, 0.5)
			end
		end
	end
	Model:PivotTo(CFrame.new(Place))
	Model.Parent = workspace
	local States, Speeds = {}, {}
	Humanoid.StateChanged:Connect(function(_, New)
		table.insert(States, New.Name)
	end)
	Humanoid.Swimming:Connect(function(Speed)
		table.insert(Speeds, Speed)
	end)
	return { Model = Model, Humanoid = Humanoid, Root = Model:FindFirstChild("HumanoidRootPart") :: BasePart, States = States, Speeds = Speeds }
end
local function Floor(Place: Vector3)
	local Part = Instance.new("Part")
	Part.Anchored, Part.Size, Part.Position = true, V(16, 1, 16), Place - V(0, 0.5, 0)
	Part.Parent = workspace
end
-- The arms and legs that collide
local function Limbs(Its: Swimmer): string
	local Count, All = 0, 0
	for _, Part in Its.Model:GetChildren() do
		if Part:IsA("BasePart") and Part.Name ~= "Head" and Part.Name ~= "HumanoidRootPart" and not Part.Name:find("Torso") then
			All += 1
			Count += if Part.CanCollide then 1 else 0
		end
	end
	return if Count == 0 then "limbs off" elseif Count == All then "limbs collide" else `{Count} of {All} limbs collide`
end
-- Each case runs on its own thread, so that all of them take as long as the longest one
local Order, Results = 0, {}
local function Case(Label: string, Work: () -> string)
	Order += 1
	local At = Order
	Results[At] = Label .. ": did not end"
	task.spawn(function()
		local Good, Text = pcall(Work)
		Results[At] = Label .. ": " .. (if Good then Text else "error " .. P.err(Text))
	end)
end

for Row, Kind in Kinds do
	local Name = Kind.Name
	local Z = Row * 60 + 60
	-- how it moves under water
	for Index, Way in {
		{ "still", V(0, 0, 0), 16 },
		{ "forward", V(0, 0, -1), 16 },
		{ "sideways", V(1, 0, 0), 16 },
		{ "up", V(0, 1, 0), 16 },
		{ "down", V(0, -1, 0), 16 },
		{ "up and across", V(1, 1, 0), 16 },
		{ "half forward", V(0, 0, -0.5), 16 },
		{ "forward at WalkSpeed 32", V(0, 0, -1), 32 },
		{ "forward at WalkSpeed 100", V(0, 0, -1), 100 },
		{ "forward at WalkSpeed 8", V(0, 0, -1), 8 },
		{ "forward at WalkSpeed 0", V(0, 0, -1), 0 },
	} do
		Case(`{Name} {Way[1]}`, function()
			-- (within 240 studs of the middle: a client's water farther out has gaps that carry nobody, the same ones in five sessions)
			local Its = Rig(Kind, V(Index * 40 - 260, if Way[2].Y > 0 then 40 elseif Way[2].Y < 0 then 200 else 120, Z))
			Its.Humanoid.WalkSpeed = Way[3]
			Its.Humanoid:Move(Way[2])
			task.wait(3)
			local Speed, Fired = Its.Root.AssemblyLinearVelocity, Its.Speeds[#Its.Speeds]
			return `{Its.Humanoid:GetState().Name} at {Vec(Speed)}, its top to {Vec(Its.Root.CFrame.UpVector)}, Swimming fired first with {Num(Its.Speeds[1], 1)}, last within 6% {math.abs(Fired - Speed.Magnitude) <= 0.06 * Speed.Magnitude}, floor {Its.Humanoid.FloorMaterial.Name}, {Limbs(Its)}`
		end)
	end
	-- where it floats
	Case(`{Name} floats`, function()
		local Its = Rig(Kind, V(0, TOP - 6, Z))
		task.wait(9)
		return `{Its.Humanoid:GetState().Name}, its root {Num(Its.Root.Position.Y - TOP, 1)} over the surface`
	end)
	-- on a floor
	for Index, Depth in { 2, 2.5, 3, 3.5 } do
		Case(`{Name} on a floor {Depth} under the surface`, function()
			local Place = V(Index * 40, TOP - Depth, Z)
			Floor(Place)
			local Its = Rig(Kind, Place + V(0, 3.3, 0))
			task.wait(4)
			return `{Its.Humanoid:GetState().Name}, its root {Num(Its.Root.Position.Y - Place.Y, 1)} over it, floor {Its.Humanoid.FloorMaterial.Name}, {Limbs(Its)}`
		end)
	end
	-- one Jump under water: how much faster upwards a heavy rig goes a frame later than one that doesn't jump
	Case(`{Name} Jump under water`, function()
		local Its, Other = Rig(Kind, V(240, 200, Z), 20), Rig(Kind, V(280, 200, Z), 20)
		task.wait(1)
		RunService.PreSimulation:Wait()
		Its.Humanoid.Jump = true
		RunService.PostSimulation:Wait()
		local Text = `{Num(Its.Root.AssemblyLinearVelocity.Y - Other.Root.AssemblyLinearVelocity.Y, 1)} faster, Jump reads {Its.Humanoid.Jump}`
		task.wait(0.2)
		return `{Text}, {table.concat(Its.States, " ")}`
	end)
	-- a Jump as it rests on a floor, its torso at the surface or far under it
	for Index, Try in {
		{ "its torso at the surface", 4 },
		{ "its floor 6.7 under the surface", 6.7 },
		{ "its floor 7.5 under the surface", 7.5 },
		{ "its torso at the surface, Jumping off", 4, function(H: Humanoid) H:SetStateEnabled(Enum.HumanoidStateType.Jumping, false) end },
		{ "its torso at the surface, JumpPower 0", 4, function(H: Humanoid) H.UseJumpPower, H.JumpPower = true, 0 end },
	} :: { { any } } do
		Case(`{Name} Jump, {Try[1]}`, function()
			local Place = V(280 + Index * 40, TOP - Try[2], Z)
			Floor(Place)
			local Its = Rig(Kind, Place + V(0, 3.3, 0), 3)
			if Try[3] then
				Try[3](Its.Humanoid)
			end
			task.wait(3)
			table.clear(Its.States)
			Its.Humanoid.Jump = true
			local Limb = ""
			for _ = 1, 30 do
				RunService.PostSimulation:Wait()
				if Its.States[2] and Limb == "" then
					Limb = Limbs(Its)
				end
			end
			-- (what it does next depends on the frame it left the water in)
			return if Its.States[1] then `{Its.States[1]} {Its.States[2]}, {Limb}` else `swims on, {Limbs(Its)}`
		end)
	end
	-- in and out
	Case(`{Name} dropped in`, function()
		local Its = Rig(Kind, V(-40, TOP + 20, Z))
		task.wait(3)
		return table.concat(Its.States, " ")
	end)
	Case(`{Name} with Swimming off`, function()
		local Its = Rig(Kind, V(-80, TOP - 20, Z))
		Its.Humanoid:SetStateEnabled(Enum.HumanoidStateType.Swimming, false)
		task.wait(1)
		return `swims {Its.Humanoid:GetState() == Enum.HumanoidStateType.Swimming}, falls {Its.Root.AssemblyLinearVelocity.Y < -5}`
	end)
	Case(`{Name} ChangeState(Swimming) on land`, function()
		local Place = V(-120, TOP + 20, Z)
		Floor(Place)
		local Its = Rig(Kind, Place + V(0, 3.3, 0))
		task.wait(1)
		table.clear(Its.States)
		Its.Humanoid:ChangeState(Enum.HumanoidStateType.Swimming)
		task.wait(2)
		return `{table.concat(Its.States, " ")}, {Limbs(Its)}`
	end)
end
task.wait(10)
for _, Text in Results do
	print(Text)
end
-- the water goes: what a swimmer does next
local Left = {}
for Row, Kind in Kinds do
	Left[Row] = Rig(Kind, V(0, 120, Row * 60 + 60))
end
task.wait(1)
for _, Its in Left do
	table.clear(Its.States)
end
Terrain:Clear()
task.wait(0.5)
for Row, Its in Left do
	print(`{Kinds[Row].Name} without its water: {table.concat(Its.States, " ")}, {Limbs(Its)}`)
end
