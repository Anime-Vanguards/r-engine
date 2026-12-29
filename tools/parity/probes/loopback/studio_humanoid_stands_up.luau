-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- How a character below its standing height comes up to it: a player's own on the client and one of the server's, R15 and R6. First
-- after Sit or PlatformStand let it down on the floor, for 0.1, 0.5 and 2 seconds, standing and walking: whether it passes its height.
-- Then put a little lower with a speed up. At gravities 196.2 and 70, from 0.06 and 0.12 studs below, with a speed 5% under and
-- 10% over the one from which it passes its height: that one leaves, after one tick of 1/240 s of the spring's braking, what takes it
-- up there against gravity alone, (sqrt(2 * gravity * depth) - 12.5 * depth) * 24 / 13. The same while a mover holds another part in
-- the air, and beside a wall. At 30 studs/s, how deep it still rises as if thrown, as a share of the standing height, for three
-- HipHeights. Put 0.2 studs over its height at gravity 5: 0.15 s later the spring has pulled it down, where a fall takes 0.28 s. Last 0.8
-- studs lower at gravity 40, where it passes its height by a little. (studio_humanoid_rise reads such rises tick by tick.) (No Animate: its sitting pose moves the legs of an R6.)
-- members: Humanoid.Sit, Humanoid.PlatformStand, Humanoid.HipHeight, BasePart.AssemblyLinearVelocity, Workspace.Gravity
local RunService = game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local V = Vector3.new
local RIGS = { Enum.HumanoidRigType.R15, Enum.HumanoidRigType.R6 }
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- Calls Do and gives how far Root came over Stand in the seconds after
local function Top(Root, Stand, Seconds, Do)
	local Highest = -math.huge
	local Loop = Heartbeat:Connect(function()
		Highest = math.max(Highest, Root.Position.Y - Stand)
	end)
	Do()
	Hold(Seconds)
	Loop:Disconnect()
	return Highest
end
local function Put(Root, Stand, Depth, Speed)
	Root.CFrame += V(0, Stand - Depth - Root.Position.Y, 0)
	Root.AssemblyLinearVelocity = V(0, Speed, 0)
end
local function Gravity(Value, Meet)
	workspace.Gravity = Value
	P.meet(`gravity {Meet}`)
	Hold(0.4)
end
local function Walk(Humanoid, Direction)
	Humanoid:Move(Direction)
end
local function All(Root, Humanoid, Rig)
	local Stand = Root.Position.Y
	for _, Property in { "Sit", "PlatformStand" } do
		for _, Way in { "standing 0.1", "standing 0.5", "standing 2", "walking 0.5" } do
			local Walks, Seconds = Way:match("^walking") ~= nil, tonumber(Way:match("[%d.]+$"))
			if Walks then
				Walk(Humanoid, V(0, 0, if Property == "Sit" then 1 else -1))
				Hold(0.4)
			end
			Humanoid[Property] = true
			Hold(Seconds)
			local Sank, From = Stand - Root.Position.Y > 1, Root.Position
			local Over = Top(Root, Stand, 0.7, function()
				Humanoid[Property] = false
				if Walks then
					Walk(Humanoid, V(0, 0, if Property == "Sit" then 1 else -1))
				end
			end)
			local Went = ((Root.Position - From) * V(1, 0, 1)).Magnitude > 5
			Walk(Humanoid, Vector3.zero)
			Hold(0.3)
			print(`{Rig}, {Property} for {Seconds} s, {if Walks then "walking" else "standing"}: sank {Sank}, passes its height {Over > 0.02}, stands {math.abs(Root.Position.Y - Stand) < 0.001}, walks on {Went}`)
		end
	end
	local function Edge(Value, Depth, Beside)
		local Speed = (math.sqrt(2 * Value * Depth) - 12.5 * Depth) * 24 / 13
		local Line = {}
		for _, Share in { 0.95, 1.1 } do
			-- (it is over its height for 20 ms only: three tries, for a frame that takes longer)
			local Over = -math.huge
			for _ = 1, 3 do
				Over = math.max(Over, Top(Root, Stand, 0.3, function()
					Put(Root, Stand, Depth, Speed * Share)
				end))
				Put(Root, Stand, 0, 0)
				Hold(0.15)
			end
			table.insert(Line, tostring(Over > 0.002))
		end
		print(`{Rig}, gravity {Value}, {Depth} below{Beside}: passes its height from a speed under the edge {Line[1]}, over it {Line[2]}`)
	end
	for _, Value in { 196.2, 70 } do
		Gravity(Value, `{Rig} {Value}`)
		for _, Depth in { 0.06, 0.12 } do
			Edge(Value, Depth, "")
		end
	end
	local Other, Mover = Instance.new("Part"), Instance.new("BodyVelocity")
	Other.CanCollide, Other.Position = false, Root.Position + V(0, 100, 40)
	Mover.Velocity, Mover.MaxForce, Mover.Parent = V(0, 0.1, 0), Vector3.one * 1e6, Other
	Other.Parent = workspace
	Hold(0.3)
	Edge(70, 0.06, ", a mover elsewhere")
	Other:Destroy()
	local Wall = Instance.new("Part")
	Wall.Anchored, Wall.Size, Wall.CFrame = true, V(4, 12, 2), Root.CFrame * CFrame.new(0, 3, -(Root.Size.Z / 2 + 1.02))
	Wall.Parent = workspace
	Hold(0.3)
	Edge(70, 0.06, ", a wall 0.02 before it")
	Wall:Destroy()
	Gravity(196.2, `{Rig} hips`)
	local Hip = Humanoid.HipHeight
	for _, More in { 0, 1, 3 } do
		Humanoid.HipHeight = Hip + More
		Hold(1.2)
		local Height = Root.Position.Y
		local Low, High = 0.01, 0.1
		for _ = 1, 7 do
			local Share = (Low + High) / 2
			Put(Root, Height, Height * Share, 30)
			local From = Root.Position.Y
			while Root.AssemblyLinearVelocity.Y > 29.99 do
				Heartbeat:Wait()
			end
			-- (thrown, it has at each height the speed gravity leaves it, however many ticks the frame had: 30 squared less 2 * gravity
			-- * rise; a tick of the spring takes over 300 of the 900)
			if Root.AssemblyLinearVelocity.Y ^ 2 > 30 ^ 2 - 2 * 196.2 * (Root.Position.Y - From) - 100 then
				Low = Share
			else
				High = Share
			end
			Put(Root, Height, 0, 0)
			Hold(0.1)
		end
		print(`{Rig}, HipHeight {More} more: rises as if thrown up to {string.format("%.2f", (Low + High) / 2)} of its height below it`)
	end
	Humanoid.HipHeight = Hip
	Hold(1.2)
	Gravity(5, `{Rig} above`)
	Put(Root, Stand, -0.2, 0)
	Hold(0.15)
	print(`{Rig}, gravity 5, 0.2 over its height: down in 0.15 s {Root.Position.Y - Stand < 0.1}`)
	Hold(0.5)
	Gravity(40, `{Rig} low`)
	local Over = Top(Root, Stand, 1, function()
		Put(Root, Stand, 0.8, 0)
	end)
	print(`{Rig}, gravity 40, 0.8 below: passes its height {Over > 0.05}, by over 0.25 {Over > 0.25}`)
	Gravity(196.2, `{Rig} over`)
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Floor = Instance.new("Part")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(1000, 1, 1000), V(0, -0.5, 0), workspace
P.meet("ready")
for _, Rig in RIGS do
	local function Make(Name, X)
		local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Rig)
		local Animate = Model:FindFirstChild("Animate")
		if Animate then
			Animate:Destroy()
		end
		Model.Name = Name
		Model:PivotTo(CFrame.new(X, 3.2, 0))
		Model.Parent = workspace
		return Model
	end
	local Own, Npc = Make("Own", 0), Make("Npc", 300)
	Player.Character = Own
	Own.HumanoidRootPart:SetNetworkOwner(Player)
	Npc.HumanoidRootPart:SetNetworkOwner(nil)
	P.meet("made " .. Rig.Name)
	Hold(1.5)
	All(Npc.HumanoidRootPart, Npc.Humanoid, Rig.Name)
	P.meet("done " .. Rig.Name)
	Player.Character = nil
	Own:Destroy()
	Npc:Destroy()
end
P.meet("end")
--- client
local Player = P.player()
-- (after the player's control scripts, which call Move with nothing each frame)
local Going = Vector3.zero
function Walk(_, Direction)
	Going = Direction
end
RunService:BindToRenderStep("Walk", Enum.RenderPriority.Character.Value + 1, function()
	local Humanoid = Player.Character and Player.Character:FindFirstChild("Humanoid")
	if Humanoid then
		Humanoid:Move(Going)
	end
end)
P.meet("ready")
for _, Rig in RIGS do
	P.meet("made " .. Rig.Name)
	while not (Player.Character and Player.Character:FindFirstChild("HumanoidRootPart") and Player.Character:FindFirstChild("Humanoid")) do
		Heartbeat:Wait()
	end
	Hold(1.5)
	All(Player.Character.HumanoidRootPart, Player.Character.Humanoid, Rig.Name)
	P.meet("done " .. Rig.Name)
end
P.meet("end")
