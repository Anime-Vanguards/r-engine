-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- When a touch that is there already sits a Humanoid down (studio_seat_touch has who sits down at all, studio_seat_touch_sides which side
-- decides): a body that changes hands on an anchored seat and on a loose one that one side moves; a seat that goes away and comes back in
-- the callback that first listens to its Touched; a floor that becomes a seat at the same height under a character that spawned there and
-- was never moved, and a seat inside the floor or a hair under it; and CanTouch, CanCollide and the server's Seated of a player who stands
-- on a seat. No animation plays, as a foot that lifts and comes back touches anew. The characters' heads turn unless a line says "still".
-- members: Seat.Occupant, Seat.Disabled, Humanoid.SeatPart, Humanoid:SetStateEnabled, BasePart:SetNetworkOwner, BasePart.Touched, BasePart.CanTouch, BasePart.CanCollide
local RunService = game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local V = Vector3.new
local SEATED = Enum.HumanoidStateType.Seated
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local function New(Class, Values, Parent)
	local Made = Instance.new(Class)
	for Name, Value in Values do
		Made[Name] = Value
	end
	Made.Parent = Parent
	return Made
end
local function Turns(Model)
	local Neck, Turn = Model:WaitForChild("Head"):WaitForChild("Neck"), 0
	RunService.PreSimulation:Connect(function(Step)
		if not workspace:GetAttribute("Still") then
			Turn += Step
			Neck.Transform = CFrame.Angles(0, math.sin(Turn * 8) * 0.6, 0)
		end
	end)
end
-- what is done to a seat in one callback, on the side that moves who touches it
local function Act(Chair, What)
	local At = Chair.CFrame
	for Word in string.gmatch(What, "[^,]+") do
		if string.find(Word, "listener") then
			Chair.Touched:Connect(function() end)
		elseif string.find(Word, "CanTouch") then
			Chair.CanTouch = false
			Chair.CanTouch = true
		else
			Chair.CFrame = At + V(0, tonumber(string.match(Word, "%d+")), 0)
			Chair.CFrame = At
		end
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Ready = New("RemoteEvent", { Name = "Ready" }, game:GetService("ReplicatedStorage"))
-- (characters spawn at the origin, on a floor of its own)
local function Home()
	return New("Part", { Name = "Home", Anchored = true, Size = V(128, 1, 128), Position = V(0, -0.5, 0), Material = Enum.Material.Concrete }, workspace)
end
local Ground = Home()
New("Part", { Name = "Floor", Anchored = true, Size = V(2000, 1, 60), Position = V(1070, -0.5, 0) }, workspace)
P.meet("ready")
local Said
Ready.OnServerEvent:Connect(function(_, What) Said = What end)
local Character, Root, Humanoid
local function Fresh()
	Said = nil
	Player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
	Character = Player.Character
	Root, Humanoid = Character:WaitForChild("HumanoidRootPart"), Character:WaitForChild("Humanoid")
	repeat Heartbeat:Wait() until Said == "still"
	Hold(0.1)
end
local function Do(What)
	workspace:SetAttribute("Do", What)
	Hold(0.15)
	workspace:SetAttribute("Do", nil)
	Hold(0.05)
end

local Dummy = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
Dummy.Name, Dummy.Parent = "Dummy", workspace
Turns(Dummy)
local Lane = 80
-- (a Dummy that sat on an anchored seat, or that a part was joined to, has its owner found automatically again, and a player is near)
local function Keep(Model)
	if Model == Dummy then
		Model.HumanoidRootPart:SetNetworkOwner(nil)
	end
end
local function Stand(Model)
	Lane += 20
	Model.Humanoid.Sit = false
	Keep(Model)
	Model:PivotTo(CFrame.new(Lane, 3.2, 0))
	Model.HumanoidRootPart.AssemblyLinearVelocity = Vector3.zero
	if Model == Dummy then
		Character:PivotTo(CFrame.new(Lane, 3.2, 10))
	end
	Hold(0.3)
end
local function Seat(Where, Values)
	local Given = { Name = "Chair", Anchored = true, CanCollide = false, Size = V(1, 1, 1), CFrame = Where }
	for Name, Value in Values or {} do
		Given[Name] = Value
	end
	return New("Seat", Given, workspace)
end
local function Sits(Chair, Of)
	local On = Chair.Occupant == Of
	return `{if On then "sits" else "no"}{if On ~= (Of.SeatPart == Chair) or On ~= Of.Sit then ", but SeatPart or Sit says otherwise" else ""}`
end
local function Leave(Chair, Of)
	Of.Sit = false
	repeat Heartbeat:Wait() until not Chair.Occupant
	Hold(0.2)
	Chair:Destroy()
end
local function Hang(Model)
	local Body, Offset = Model.HumanoidRootPart, CFrame.new(0, 0, -5)
	local Part = New("Part", { Name = "Extra", Size = V(1, 1, 1), Massless = true, CanCollide = false, CFrame = Body.CFrame * Offset })
	New("Weld", { Part0 = Body, Part1 = Part, C0 = Offset }, Part)
	Part.Parent = Model
	Keep(Model)
	Hold(0.2)
	return Part
end
Fresh()

-- a body changes hands while one part of it is in a seat, an anchored one or a loose one that hangs in the air
local function Handed(Title, Model, From, To, Way, Before)
	Stand(Model)
	local Part = Hang(Model)
	local Body, Of = Model.HumanoidRootPart, Model.Humanoid
	Body:SetNetworkOwner(From)
	Hold(0.4)
	if Before then
		Before()
	end
	local Chair, Count, Mover = Seat(Part.CFrame, { Size = V(0.5, 0.5, 0.5) }), 0, if Way == "a loose seat of the player's" then Player else nil
	if Way ~= "an anchored seat" then
		local At = New("Attachment", {}, Chair)
		if Way == "a loose seat of the server's, held by a force" then
			New("VectorForce", { Attachment0 = At, RelativeTo = Enum.ActuatorRelativeTo.World, ApplyAtCenterOfMass = true, Force = V(0, Chair.Mass * workspace.Gravity, 0) }, Chair)
		else
			New("AlignPosition", { Mode = Enum.PositionAlignmentMode.OneAttachment, Attachment0 = At, Position = Chair.Position, MaxForce = 1e5, Responsiveness = 100 }, Chair)
			New("AlignOrientation", { Mode = Enum.OrientationAlignmentMode.OneAttachment, Attachment0 = At, CFrame = Chair.CFrame.Rotation, MaxTorque = 1e5, Responsiveness = 100 }, Chair)
		end
		Chair.Anchored = false
		Chair:SetNetworkOwner(Mover)
	end
	Chair.Touched:Connect(function(By) if By == Part then Count += 1 end end)
	Hold(0.6)
	local First, Heard = Sits(Chair, Of), Count
	Count = 0
	Body:SetNetworkOwner(To)
	Hold(0.5)
	local As_set = Of.Sit or Body:GetNetworkOwner() == To and (Chair.Anchored or Chair:GetNetworkOwner() == Mover) and (Chair.Position - Part.Position).Magnitude < 0.3
	print(`{Title}, {Way}: {First}, then {Sits(Chair, Of)}. Owners and places as set: {As_set}`)
	print(`{Title}, {Way}, the server hears its Touched: before {Heard > 0}, after {Count > 0}`)
	Leave(Chair, Of)
	Part:Destroy()
end
local WAYS = { "an anchored seat", "a loose seat of the server's", "a loose seat of the player's" }
for _, Way in { "an anchored seat", "a loose seat of the server's", "a loose seat of the server's, held by a force", "a loose seat of the player's" } do
	Handed("the server takes a player's Dummy back", Dummy, Player, nil, Way)
end
for _, Way in WAYS do
	Fresh()
	Handed("the server takes a player over whose client has Seated off", Character, Player, nil, Way, function() Do("Seated off") end)
end
for _, Way in WAYS do
	Fresh()
	Handed("a client gets its player back, Seated is off on the server", Character, nil, Player, Way, function() Humanoid:SetStateEnabled(SEATED, false) end)
end
Fresh()

-- one part is in a seat that is switched on, and then one callback on the side that moves the character
for _, What in { "3 up and back", "500 up and back", "a listener,3 up and back", "a listener,500 up and back", "500 up and back,a listener", "CanTouch off and on", "a listener,CanTouch off and on" } do
	for _, Model in { Dummy, Character } do
		Stand(Model)
		local Part = Hang(Model)
		local Chair = Seat(Part.CFrame, { Size = V(0.5, 0.5, 0.5), Disabled = true })
		Hold(0.4)
		Chair.Disabled = false
		Hold(0.2)
		if Model == Dummy then
			Act(Chair, What)
		else
			Do(What)
		end
		Hold(0.4)
		print(`in a seat, {if Model == Dummy then "a Dummy" else "a player, by its client"}, {What}: {Sits(Chair, Model.Humanoid)}`)
		Leave(Chair, Model.Humanoid)
		Part:Destroy()
	end
end

-- the floor under a new character that was never moved becomes a seat
for Index = 1, 4 do
	workspace:SetAttribute("Still", if Index > 2 then true else nil)
	Fresh()
	Hold(1.5)
	local Chair = Seat(CFrame.new(Root.Position.X, -0.5, Root.Position.Z), { Size = V(8, 1, 8), CanCollide = true })
	Ground:Destroy()
	Hold(0.5)
	print(`a floor becomes a seat at the same height under a player{if Index > 2 then " who is still" else ""}, try {Index}: {Sits(Chair, Humanoid)}`)
	Humanoid.Sit = false
	Chair:Destroy()
	Ground = Home()
end
workspace:SetAttribute("Still", nil)
Fresh()
for _, Gap in { 0, 0.0002, 0.001 } do
	Stand(Dummy)
	Hold(0.5)
	local Chair = Seat(CFrame.new(Lane, -0.5 - Gap, 0), { Size = V(8, 1, 8), CanCollide = true })
	Hold(0.5)
	print(`a seat comes into the floor under a Dummy, its top {Gap} under the floor's: {Sits(Chair, Dummy.Humanoid)}`)
	Leave(Chair, Dummy.Humanoid)
end

-- a player stands on a Disabled seat that is switched on
local function On(Title, Change)
	Lane += 20
	local Chair = Seat(CFrame.new(Lane, 0.5, 0), { Size = V(6, 1, 6), CanCollide = true, Disabled = true })
	Character:PivotTo(CFrame.new(Lane, 4.3, 0))
	Root.AssemblyLinearVelocity = Vector3.zero
	Hold(0.8)
	Chair.Disabled = false
	Hold(0.5)
	local First = Sits(Chair, Humanoid)
	Change(Chair)
	Hold(0.5)
	print(`on a seat, {Title}: {First}, then {Sits(Chair, Humanoid)}`)
	Leave(Chair, Humanoid)
end
local function Uncollide(Chair) Chair.CanCollide = false end
local function Switch(On) Humanoid:SetStateEnabled(SEATED, On) Hold(0.4) end
On("CanTouch goes off for 0.3 seconds", function(Chair) Chair.CanTouch = false Hold(0.3) Chair.CanTouch = true end)
On("the server turns CanTouch off and on in one callback", function(Chair) Act(Chair, "CanTouch") end)
On("its client turns CanTouch off and on in one callback", function() Do("CanTouch") end)
On("CanCollide goes off", Uncollide)
Switch(false)
Switch(true)
On("CanCollide goes off, the server had Seated off before", Uncollide)
Switch(false)
Stand(Character)
do
	local Chair = Seat(Root.CFrame)
	Hold(0.5)
	print(`a player sits down while the server has Seated off: {Sits(Chair, Humanoid)}`)
	Leave(Chair, Humanoid)
end
Switch(true)
-- (two touches and a Sit() after that; when a touch seats this player again isn't read)
On("CanCollide goes off, it sat while the server had Seated off", Uncollide)
Stand(Character)
do
	local Chair = Seat(Root.CFrame)
	Hold(0.5)
	print(`it touches a new seat after that: {Sits(Chair, Humanoid)}`)
	Chair:Sit(Humanoid)
	Hold(0.2)
	print(`Sit() after that: {Sits(Chair, Humanoid)}`)
	Leave(Chair, Humanoid)
end
workspace:SetAttribute("Do", "end")
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
local Ready = game:GetService("ReplicatedStorage"):WaitForChild("Ready")
local Humanoid
local function Take(Model)
	Humanoid = Model:WaitForChild("Humanoid")
	Model:WaitForChild("HumanoidRootPart")
	local Animate = Model:WaitForChild("Animate", 1)
	if Animate then
		Animate:Destroy()
	end
	Hold(0.2)
	local Animator = Humanoid:FindFirstChildOfClass("Animator")
	for _, Track in if Animator then Animator:GetPlayingAnimationTracks() else {} do
		Track:Stop(0)
	end
	Turns(Model)
	Ready:FireServer("still")
end
Player.CharacterAdded:Connect(Take)
if Player.Character then
	task.spawn(Take, Player.Character)
end
task.spawn(function() Turns(workspace:WaitForChild("Dummy")) end)
workspace:GetAttributeChangedSignal("Do"):Connect(function()
	local What = workspace:GetAttribute("Do")
	if What == "Seated off" then
		Humanoid:SetStateEnabled(SEATED, false)
	elseif What and What ~= "end" then
		Act(workspace:WaitForChild("Chair"), What)
	end
end)
while workspace:GetAttribute("Do") ~= "end" do
	task.wait(0.1)
end
P.meet("end")
