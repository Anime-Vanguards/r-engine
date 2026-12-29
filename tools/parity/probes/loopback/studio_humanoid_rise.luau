-- parity: loopback physics=on project=stepping-fixed
-- parity-page: physics group="Humanoids"
-- How a character of the server's comes up to its standing height, tick by tick: R15 and R6. A script puts it below that height (or over
-- it) with a speed up, at a Heartbeat, and reads both at the Heartbeats after it. The place has Workspace.PhysicsSteppingMethod Fixed,
-- where every body steps at 240 Hz, and a part that flies sideways at 60 studs/s counts the ticks between two Heartbeats: a quarter of
-- a stud each. How many a frame has varies, so each case runs until every fourth tick was read once, and a reading that disagrees with
-- an earlier one of the same tick is printed beside it. Of one that passes its height the ticks end where the spring may begin to pull
-- it back down: the tick it does that in depends on how many the frames have. (The first of the tall ones is followed over its highest
-- point, which goes by those frames too: its line says only whether that was more than 0.3 and less than 0.36 studs over its height.)
-- Below its height by 0.06 and 0.12 studs at three gravities, at speeds 3% under and 3% over the one from which it coasts in the
-- first tick: that one leaves, after a tick of the spring's braking, what gets it up there against gravity alone, (sqrt(2 * gravity *
-- depth) - 12.5 * depth) * 24 / 13. At 20 studs/s from 4.9% and 5.1% of its height below it, for three HipHeights. From farther
-- down, without gravity, and over its height. Last a player's character that spawns without gravity. (No Animate: its sitting pose moves the legs of an R6.)
-- members: Humanoid.HipHeight, BasePart.AssemblyLinearVelocity, Workspace.Gravity
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Floor = Instance.new("Part")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(2000, 1, 2000), V(0, -0.5, 0), workspace
P.meet("ready")

-- { gravity, HipHeight more, studs below, speed up, ticks, also print its highest point }
local CASES = {}
local function Case(...)
	table.insert(CASES, { ... })
end
for _, Gravity in { 24, 70, 196.2 } do
	for _, Depth in { 0.06, 0.12 } do
		local Speed = (math.sqrt(2 * Gravity * Depth) - 12.5 * Depth) * 24 / 13
		Case(Gravity, 0, Depth, Speed * 0.97, 20)
		Case(Gravity, 0, Depth, Speed * 1.03, if Gravity == 24 or Gravity == 70 and Depth == 0.12 then 20 else 8)
	end
end
for _, More in { 0, 1, 3 } do
	Case(196.2, More, 0.049, 20, 12)
	Case(196.2, More, 0.051, 20, 8)
end
Case(196.2, 7, 3, 0, 28, true)
Case(196.2, 7, 8, 0, 36)
Case(196.2, 0, -0.05, 0, 20)
Case(40, 0, 0.8, 0, 28)
Case(40, 0, 1, 30, 28)
Case(5, 0, -0.2, 0, 32)
Case(0, 0, 0.8, 0, 24)
Case(0, 0, 0.12, 6, 12)

local Meter = Instance.new("Part")
Meter.Size, Meter.CanCollide, Meter.Position, Meter.Parent = Vector3.one, false, V(0, 200, 500), workspace
Meter:SetNetworkOwner(nil)

local Runs = {}
for Row, Rig in { Enum.HumanoidRigType.R15, Enum.HumanoidRigType.R6 } do
	local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Rig)
	local Animate = Model:FindFirstChild("Animate")
	if Animate then
		Animate:Destroy()
	end
	for Index, Case in CASES do
		local Copy = Model:Clone()
		local Root, Humanoid = Copy.HumanoidRootPart, Copy.Humanoid
		-- (the floor's top is at 0; an R6 stands on its legs. HipHeight once it is in the Workspace: scaling sets an R15's there)
		Copy.Parent = workspace
		Humanoid.HipHeight += Case[2]
		local Stand = Humanoid.HipHeight + Root.Size.Y / 2 + (if Rig == Enum.HumanoidRigType.R6 then Copy["Left Leg"].Size.Y else 0)
		-- (0.049 and 0.051 are shares of the height)
		local Depth = if Case[4] == 20 then Case[3] * Stand else Case[3]
		local At = CFrame.new(Index * 20 - 300, Stand, Row * 40)
		Copy:PivotTo(At)
		Root:SetNetworkOwner(nil)
		table.insert(Runs, { Rig = Rig.Name, Gravity = Case[1], Stand = Stand, Depth = Depth, Speed = Case[4], Ticks = Case[5], Root = Root, At = At, Read = {}, Left = Case[5] / 4, Highest = if Case[6] then -math.huge else nil })
	end
end

local function Put(Run, Depth, Speed)
	Run.Root.CFrame = Run.At - V(0, Depth, 0)
	Run.Root.AssemblyLinearVelocity = V(0, Speed, 0)
	Run.Root.AssemblyAngularVelocity = Vector3.zero
end
local function Note(Run, Tick)
	if Run.Highest then
		Run.Highest = math.max(Run.Highest, Run.Root.Position.Y - Run.Stand)
	end
	if Tick % 4 ~= 0 or Tick == 0 or Tick > Run.Ticks then
		return
	end
	local Text = string.format("%.3f/%.2f", Run.Root.Position.Y - Run.Stand, Run.Root.AssemblyLinearVelocity.Y):gsub("%-(0%.0+)$", "%1"):gsub("%-(0%.0+)/", "%1/")
	local Old = Run.Read[Tick]
	if not Old then
		Run.Read[Tick] = Text
		Run.Left -= 1
	elseif not string.find(Old, Text, 1, true) then
		Run.Read[Tick] = Old .. " or " .. Text
	end
end
for _, Gravity in { 196.2, 70, 40, 24, 5, 0 } do
	workspace.Gravity = Gravity
	Hold(1)
	for _ = 1, 60 do
		local Group, Most = {}, 0
		for _, Run in Runs do
			if Run.Gravity == Gravity and Run.Left > 0 then
				table.insert(Group, Run)
				Most = math.max(Most, Run.Ticks + (if Run.Highest then 16 else 0))
			end
		end
		if #Group == 0 then
			break
		end
		for _, Run in Group do
			Put(Run, Run.Depth, Run.Speed)
		end
		Meter.CFrame, Meter.AssemblyLinearVelocity = CFrame.new(0, 200, 500), V(60, 0, 0)
		local Tick = 0
		while Tick < Most do
			Heartbeat:Wait()
			Tick = math.round(Meter.Position.X * 4)
			for _, Run in Group do
				Note(Run, Tick)
			end
		end
		for _, Run in Group do
			Put(Run, 0, 0)
		end
		Hold(0.15)
	end
end
for _, Run in Runs do
	local Line = {}
	for Tick = 4, Run.Ticks, 4 do
		table.insert(Line, `{Tick} {Run.Read[Tick] or "-"}`)
	end
	if Run.Highest then
		table.insert(Line, `at its highest 0.3 to 0.36 over it {Run.Highest > 0.3 and Run.Highest < 0.36}`)
	end
	print(`{Run.Rig}, gravity {Run.Gravity}, height {string.format("%.4f", Run.Stand)}, {string.format("%.5f", math.abs(Run.Depth))} {if Run.Depth < 0 then "over" else "below"}, {string.format("%.4f", Run.Speed)} up: {table.concat(Line, ", ")}`)
end

-- (still without gravity)
local Spawn = Instance.new("SpawnLocation")
Spawn.Anchored, Spawn.CanCollide, Spawn.CanQuery, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, false, V(4, 1, 4), V(0, -0.5, -100), workspace
Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
local Root = Player.Character:WaitForChild("HumanoidRootPart")
Hold(2)
print(string.format("spawned without gravity: 2 s later %.2f over the floor, speed %.1f", Root.Position.Y, Root.AssemblyLinearVelocity.Magnitude))
P.meet("end")
--- client
P.meet("ready")
P.meet("end")
