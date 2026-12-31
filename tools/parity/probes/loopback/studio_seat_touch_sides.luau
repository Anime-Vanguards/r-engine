-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- Which side sits a Humanoid down on a seat it touches (studio_seat_touch has who sits down at all). A touch that goes on as another side
-- takes the body over, a seat that leaves the Workspace and comes back in the callback that first listens to its Touched, a Humanoid whose
-- EvaluateStateMachine is off, a seat 300 studs from its client's copy, a part in a Tool, an Accessory or a Model in the character, what
-- the seat's Touched and the PostSimulation after it read, and a loose seat that comes to a player, anchored or not, moved by the server or
-- by the player's client, with something switched off on one side alone. The seats let everything through. The characters' heads turn, as a
-- body that sleeps touches nothing, and the player's animations are stopped, as a foot that lifts and comes back touches anew.
-- members: Seat.Occupant, Seat.Disabled, Humanoid.SeatPart, Humanoid.EvaluateStateMachine, Humanoid:SetStateEnabled, Humanoid:GetState, BasePart:SetNetworkOwner, BasePart.Touched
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
		Turn += Step
		Neck.Transform = CFrame.Angles(0, math.sin(Turn * 8) * 0.6, 0)
	end)
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Ready = New("RemoteEvent", { Name = "Ready" }, game:GetService("ReplicatedStorage"))
New("Part", { Name = "Floor", Anchored = true, Size = V(2000, 1, 60), Position = V(0, -0.5, 0) }, workspace)
New("SpawnLocation", { Anchored = true, CanCollide = false, Size = V(4, 1, 4), Position = V(-900, -0.5, 0) }, workspace)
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

-- (a Dummy that sat on an anchored seat, or that a part was joined to, has its owner found automatically again, and a player is near)
local function Keep(Model)
	if Model.Name == "Dummy" then
		Model.HumanoidRootPart:SetNetworkOwner(nil)
	end
end
local function Whose(Model)
	return if Model.Name == "Dummy" then `, the server's: {Model.HumanoidRootPart:GetNetworkOwner() == nil}` else ""
end

local Lane = -880
local function Stand(Model)
	Lane += 20
	Model.Humanoid.Sit = false
	Keep(Model)
	Model:PivotTo(CFrame.new(Lane, 3.2, 0))
	Model.HumanoidRootPart.AssemblyLinearVelocity = Vector3.zero
	Hold(0.3)
end
local function Seat(Where, Values)
	local Given = { Name = "Chair", Anchored = true, CanCollide = false, Size = V(1, 1, 1), CFrame = Where }
	for Name, Value in Values or {} do
		Given[Name] = Value
	end
	return New("Seat", Given, workspace)
end
local function Says(Title, Chair, Of, More)
	local Sits = Chair.Occupant == Of
	print(`{Title}: {if Sits then "sits" else "no"}{if Sits ~= (Of.SeatPart == Chair) or Sits ~= Of.Sit then ", but SeatPart or Sit says otherwise" else ""}{More or ""}`)
end
local function Leave(Chair, Of)
	Of.Sit = false
	repeat Heartbeat:Wait() until not Chair.Occupant
	Hold(0.2)
	Chair:Destroy()
end

local Dummy = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
Dummy.Name, Dummy.Parent = "Dummy", workspace
Turns(Dummy)
Fresh()

-- a touch that goes on as another side takes the body over
local function Lend(Model, Owner)
	Model.HumanoidRootPart:SetNetworkOwner(Owner)
	Hold(0.4)
end
local function Near(Model)
	if Model == Dummy then
		Character:PivotTo(CFrame.new(Lane, 3.2, 10))
	end
end
do
	Stand(Dummy)
	Near(Dummy)
	Lend(Dummy, Player)
	local Body, Of = Dummy.HumanoidRootPart, Dummy.Humanoid
	local Chair, Count = Seat(Body.CFrame), 0
	Chair.Touched:Connect(function() Count += 1 end)
	Hold(0.5)
	Says("a Dummy touches a seat under a player", Chair, Of, `, Touched heard: {Count > 0}`)
	Count = 0
	Lend(Dummy, nil)
	Says("the server takes it over", Chair, Of, `, Touched heard: {Count > 0}`)
	Of.Sit = false
	Hold(3.3)
	Says("it got up and stays there", Chair, Of)
	local Spot = Body.CFrame
	Dummy:PivotTo(Spot * CFrame.new(0, 0, 12))
	Hold(0.3)
	Dummy:PivotTo(Spot)
	Hold(0.4)
	Says("it goes and comes back", Chair, Of)
	Leave(Chair, Of)
end
do
	Stand(Dummy)
	Near(Dummy)
	local Of = Dummy.Humanoid
	Of:SetStateEnabled(SEATED, false)
	local Chair = Seat(Dummy.HumanoidRootPart.CFrame)
	Hold(0.4)
	Of:SetStateEnabled(SEATED, true)
	Hold(0.3)
	Says("a Dummy, Seated comes on after it touched", Chair, Of)
	Lend(Dummy, Player)
	Says("a player takes it over", Chair, Of)
	Lend(Dummy, nil)
	Says("the server takes it back", Chair, Of)
	Leave(Chair, Of)
end
do
	Stand(Character)
	Do("Seated off")
	local Chair = Seat(Root.CFrame)
	Hold(0.4)
	Says("a player whose client switched Seated off", Chair, Humanoid)
	Lend(Character, nil)
	Says("the server takes the player over", Chair, Humanoid)
	Leave(Chair, Humanoid)
	Fresh()
	Lend(Character, nil)
	Stand(Character)
	Humanoid:SetStateEnabled(SEATED, false)
	Chair = Seat(Root.CFrame)
	Hold(0.4)
	Says("a player the server moves, Seated off there", Chair, Humanoid)
	Lend(Character, Player)
	Says("its client takes it back", Chair, Humanoid)
	Leave(Chair, Humanoid)
	Fresh()
end

-- one part is in a seat that is switched on, and then a first listener and the way out of the Workspace and back in one go
local ACTS = {
	["a listener"] = function(Chair) Chair.Touched:Connect(function() end) end,
	["out and back"] = function(Chair) Chair.Parent = nil Chair.Parent = workspace end,
	["a listener, out and back"] = function(Chair) Chair.Touched:Connect(function() end) Chair.Parent = nil Chair.Parent = workspace end,
	["out and back, a listener"] = function(Chair) Chair.Parent = nil Chair.Parent = workspace Chair.Touched:Connect(function() end) end,
	["a listener, into a Folder"] = function(Chair) Chair.Touched:Connect(function() end) Chair.Parent = New("Folder", {}, workspace) end,
}
local function Part_of(Model, Offset, Holder)
	local Body = Model.HumanoidRootPart
	local Part = New("Part", { Name = "Extra", Size = V(1, 1, 1), Massless = true, CanCollide = false, CFrame = Body.CFrame * Offset })
	New("Weld", { Part0 = Body, Part1 = Part, C0 = Offset }, Part)
	Part.Parent = Holder or Model
	return Part
end
local function One(Model, Title, Act, Client)
	Stand(Model)
	Near(Model)
	local Part = Part_of(Model, CFrame.new(0, 0, -5))
	Keep(Model)
	Hold(0.2)
	local Chair = Seat(Part.CFrame, { Size = V(0.5, 0.5, 0.5), Disabled = true })
	Hold(0.4)
	local Owner = Whose(Model)
	Chair.Disabled = false
	if Client then
		Hold(0.2)
		Do(Act)
	else
		ACTS[Act](Chair)
	end
	Hold(0.4)
	Says(`{Title}: {Act}`, Chair, Model.Humanoid, Owner)
	Leave(Chair, Model.Humanoid)
	Part:Destroy()
end
for _, Act in { "a listener", "out and back", "a listener, out and back", "out and back, a listener", "a listener, into a Folder" } do
	One(Dummy, "in a seat, a Dummy", Act)
end
One(Character, "in a seat, a player, by the server", "a listener, out and back")
for _, Act in { "a listener", "out and back", "a listener, out and back" } do
	One(Character, "in a seat, a player, by its client", Act, true)
end

-- EvaluateStateMachine off: the body falls through the seat, as one that lies still would sleep
for _, Model in { Dummy, Character } do
	Stand(Model)
	Near(Model)
	local Of, Name = Model.Humanoid, if Model == Dummy then "a Dummy" else "a player"
	Of.EvaluateStateMachine = false
	Hold(0.2)
	local Chair = Seat(CFrame.new(Lane, 14, 0), { Size = V(4, 1, 4) })
	Hold(0.2)
	Model:PivotTo(CFrame.new(Lane, 24, 0))
	Hold(1)
	Says(`{Name} with EvaluateStateMachine off`, Chair, Of, `, {Of:GetState().Name}, a weld: {Chair:FindFirstChildOfClass("Weld") ~= nil}`)
	Of.EvaluateStateMachine = true
	Hold(0.3)
	Says(`{Name}, EvaluateStateMachine back on`, Chair, Of, `, {Of:GetState().Name}`)
	Leave(Chair, Of)
end

-- how far away
do
	Stand(Character)
	local Chair = Seat(CFrame.new(Lane, 5, 300))
	Hold(0.2)
	Do("bring")
	Hold(0.4)
	Says("a seat 300 away that only the client moves to its player", Chair, Humanoid, `, there: {(Root.Position - Chair.Position).Magnitude < 4}`)
	Leave(Chair, Humanoid)
end

-- what is in the character, but not directly
for _, Kind in { "Tool", "Accessory", "Model" } do
	for _, Model in { Dummy, Character } do
		Stand(Model)
		Near(Model)
		local Handle
		local Holder = New(Kind, {})
		if Kind == "Model" then
			Holder.Parent = Model
			Handle = Part_of(Model, CFrame.new(0, 0, -7), Holder)
		else
			Handle = New("Part", { Name = "Handle", Size = V(1, 1, 1), Massless = true, CanCollide = false }, Holder)
			if Kind == "Tool" then
				Holder.Grip = CFrame.new(0, 0, 7)
				Holder.Parent = Model
			else
				New("Attachment", { Name = "BodyBackAttachment", Position = V(0, 0, 7) }, Handle)
				Model.Humanoid:AddAccessory(Holder)
			end
		end
		Keep(Model)
		Hold(0.3)
		local Owner = Whose(Model)
		local Chair = Seat(Handle.CFrame, { Size = V(0.5, 0.5, 0.5) })
		local Heard = false
		Chair.Touched:Connect(function(Part) Heard = Heard or Part == Handle end)
		Hold(0.4)
		Says(`{if Model == Dummy then "a Dummy" else "a player"}, touched by a part in its {Kind}`, Chair, Model.Humanoid, `, Touched heard: {Heard}, it is in there and off the body: {Handle.Parent == Holder and Holder.Parent == Model and (Handle.Position - Model.HumanoidRootPart.Position).Magnitude > 4}{Owner}`)
		Leave(Chair, Model.Humanoid)
		Holder:Destroy()
	end
end

-- when: what a listener on the seat's Touched reads, and the PostSimulation after it
for Index = 1, 3 do
	Stand(Dummy)
	local Chair, Order = Seat(CFrame.new(Lane, 60, 0)), {}
	Hold(0.2)
	Chair.Touched:Once(function() table.insert(Order, `at its Touched {Chair.Occupant ~= nil}`) end)
	local Link = RunService.PostSimulation:Connect(function() if #Order < 2 and (Order[1] or Chair.Occupant) then table.insert(Order, `at PostSimulation {Chair.Occupant ~= nil}`) end end)
	Chair.CFrame = Dummy.HumanoidRootPart.CFrame
	Hold(0.4)
	Link:Disconnect()
	print(`a Dummy sits, try {Index}: {table.concat(Order, ", ")}`)
	Leave(Chair, Dummy.Humanoid)
end
for Index = 1, 3 do
	Stand(Character)
	local Chair = Seat(CFrame.new(Lane, 60, 0))
	Hold(0.2)
	Said = nil
	Do("time")
	Hold(0.4)
	print(`a player sits, read by its client, try {Index}: {Said}, on the server soon after: {Chair.Occupant == Humanoid}`)
	Leave(Chair, Humanoid)
end

-- a loose seat that one side moves comes to a player, anchored or not, and what one side alone says
local function Pushed(Title, Owner, Free, Set, Values)
	Fresh()
	Stand(Character)
	if Set then Set() end
	Root.Anchored = not Free
	Hold(0.2)
	local Chair = Seat(Root.CFrame * CFrame.new(0, 0, 5), Values)
	New("BodyVelocity", { Velocity = V(0, 0, -10), MaxForce = V(1e6, 1e6, 1e6) }, Chair)
	if Values then Hold(0.1) Do(if Values.Disabled then "Disabled off" else "Disabled on") end
	Chair.Anchored = false
	Chair:SetNetworkOwner(Owner)
	Hold(0.7)
	Says(`{if Free then "a player" else "an anchored player"}, {if Owner then "its own" else "the server's"} seat comes, {Title}`, Chair, Humanoid)
	Root.Anchored = false
	Leave(Chair, Humanoid)
end
local function Off_server() Humanoid:SetStateEnabled(SEATED, false) end
local function Off_client() Do("Seated off") end
for _, Own in { false, true } do
	local Owner = if Own then Player else nil
	Pushed("Seated off on the server", Owner, false, Off_server)
	Pushed("Seated off on its client", Owner, false, Off_client)
	Pushed("PlatformStand", Owner, false, function() Humanoid.PlatformStand = true end)
	Pushed("Disabled on its client", Owner, false, nil, { Disabled = false })
	Pushed("Disabled on the server", Owner, false, nil, { Disabled = true })
	Pushed("Seated off on the server", Owner, true, Off_server)
	Pushed("Seated off on its client", Owner, true, Off_client)
end
-- both anchored
for _, Client in { false, true } do
	Fresh()
	Stand(Character)
	Root.Anchored = true
	Hold(0.2)
	local Chair = Seat(CFrame.new(Lane, 30, 0))
	Hold(0.2)
	if Client then Do("bring") else Chair.CFrame = Root.CFrame end
	Hold(0.4)
	Says(`an anchored player, an anchored seat is put there by {if Client then "its client" else "the server"}`, Chair, Humanoid)
	Root.Anchored = false
	Leave(Chair, Humanoid)
end
workspace:SetAttribute("Do", "end")
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
local Ready = game:GetService("ReplicatedStorage"):WaitForChild("Ready")
local Character, Humanoid
local function Take(Model)
	Character, Humanoid = Model, Model:WaitForChild("Humanoid")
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
	local Chair = workspace:FindFirstChild("Chair")
	if What == nil or What == "end" then
		return
	elseif What == "bring" then
		Chair.CFrame = Character.HumanoidRootPart.CFrame
	elseif What == "Seated on" or What == "Seated off" then
		Humanoid:SetStateEnabled(SEATED, What == "Seated on")
	elseif What == "Disabled on" or What == "Disabled off" then
		Chair.Disabled = What == "Disabled on"
	elseif What == "time" then
		local Order = {}
		local Link = RunService.PostSimulation:Connect(function() if #Order < 2 and Order[1] then table.insert(Order, `at PostSimulation {Humanoid.SeatPart ~= nil}`) end end)
		Chair.Touched:Once(function() table.insert(Order, `at its Touched {Humanoid.SeatPart ~= nil}`) end)
		Chair.CFrame = Character.HumanoidRootPart.CFrame
		Hold(0.4)
		Link:Disconnect()
		Ready:FireServer(table.concat(Order, ", "))
	else
		if string.find(What, "listener") then
			Chair.Touched:Connect(function() end)
		end
		if string.find(What, "out") then
			Chair.Parent = nil
			Chair.Parent = workspace
		end
	end
end)
while workspace:GetAttribute("Do") ~= "end" do
	task.wait(0.1)
end
P.meet("end")
