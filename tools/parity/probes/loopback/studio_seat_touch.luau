-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- Who sits down by touching a Seat or a VehicleSeat. The seats let everything through unless a line says otherwise, so a Humanoid that
-- stands in one has touched it without standing on it. Which part of the character touches it, what is off on the seat, the character or
-- a server's own Humanoid, what a script changes on a seat the player stands on already, how soon the player who left a seat can sit
-- down on it again, by touch and by Sit(), what only the client's copy of a seat says, and anchored characters. The character's animations are stopped, as a foot that lifts and comes back touches anew, and
-- its head turns, as a body that sleeps touches nothing.
-- members: Seat.Occupant, Seat:Sit, Seat.Disabled, Humanoid.SeatPart, Humanoid:SetStateEnabled, BasePart.CanTouch
local Heartbeat = game:GetService("RunService").Heartbeat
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
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
New("Part", { Name = "Floor", Anchored = true, Size = V(2000, 1, 60), Position = V(0, -0.5, 0) }, workspace)
New("SpawnLocation", { Anchored = true, CanCollide = false, Size = V(4, 1, 4), Position = V(-900, -0.5, 0) }, workspace)
P.meet("ready")
Player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
local Character = Player.Character
local Root, Humanoid = Character:WaitForChild("HumanoidRootPart"), Character:WaitForChild("Humanoid")
P.meet("loaded")
P.meet("still")
Hold(0.5)

local Lane = -880
local function Stand(Model, Height)
	Lane += 20
	Model.Humanoid.Sit = false
	Model:PivotTo(CFrame.new(Lane, Height or 3.2, 0))
	Model.HumanoidRootPart.AssemblyLinearVelocity = Vector3.zero
	Hold(0.5)
end
local function Seat(Where, Values, Class)
	local Given = { Name = "Chair", Anchored = true, CanCollide = false, Size = V(1, 1, 1), CFrame = Where }
	for Name, Value in Values or {} do
		Given[Name] = Value
	end
	return New(Class or "Seat", Given, workspace)
end
local function Says(Title, Chair, Of)
	local Sits = Chair.Occupant == Of
	print(`{Title}: {if Sits then "sits" else "no"}{if Sits ~= (Of.SeatPart == Chair) or Sits ~= Of.Sit then ", but SeatPart or Sit says otherwise" else ""}`)
end
local function Leave(Chair, Of)
	Of.Sit = false
	Hold(0.2)
	Chair:Destroy()
end
local function Try(Title, Where, Values, Class)
	local Chair = Seat(Where, Values, Class)
	Hold(0.5)
	Says(Title, Chair, Humanoid)
	Leave(Chair, Humanoid)
end

for _, Class in { "Seat", "VehicleSeat" } do
	Stand(Character)
	Try(`{Class} at the root`, Root.CFrame, nil, Class)
	Stand(Character)
	Try(`{Class} at the head, on its side`, Character.Head.CFrame * CFrame.Angles(0, 0, 1.5), nil, Class)
	Stand(Character)
	Try(`{Class} with CanTouch off`, Root.CFrame, { CanTouch = false }, Class)
	Stand(Character)
	Try(`{Class} with Disabled on`, Root.CFrame, { Disabled = true }, Class)
end
Stand(Character)
Try("a seat with CanQuery off", Root.CFrame, { CanQuery = false })
Stand(Character)
do
	local Chair = Seat(CFrame.new(Lane, 60, 0))
	Hold(0.3)
	Chair.CFrame = Root.CFrame
	Hold(0.5)
	Says("a seat moved to the root", Chair, Humanoid)
	Leave(Chair, Humanoid)
end
Stand(Character)
do
	local Chair = Seat(CFrame.new(Lane + 8, 4, 0), { Size = V(2, 8, 20), CanCollide = true })
	Hold(0.2)
	workspace:SetAttribute("Do", "walk")
	Hold(1.2)
	workspace:SetAttribute("Do", nil)
	Says("a seat 8 high, walked against", Chair, Humanoid)
	Leave(Chair, Humanoid)
end

local function Hung(Name, Offset, Parent)
	local Part = New("Part", { Name = Name, Size = V(1, 1, 1), Massless = true, CanCollide = false, CFrame = Root.CFrame * Offset })
	New("Weld", { Part0 = Root, Part1 = Part, C0 = Offset }, Part)
	Part.Parent = Parent
	return Part
end
for _, Case in { { "a part in the character", 5, "Character" }, { "a part in a Folder in the character", 7, "Folder" }, { "a part outside, welded to the character", 9, "Workspace" } } do
	Stand(Character)
	local Holder = if Case[3] == "Character" then Character elseif Case[3] == "Folder" then New("Folder", {}, Character) else workspace
	local Part = Hung("Extra", CFrame.new(0, 0, -Case[2]), Holder)
	Hold(0.3)
	Try(`touched by {Case[1]}`, Part.CFrame, { Size = V(0.5, 0.5, 0.5) })
	Part:Destroy()
end

-- the player stands on a Disabled seat that is switched on, and then one thing happens
local function On(Title, Act)
	Lane += 20
	local Chair = Seat(CFrame.new(Lane, 0.5, 0), { Size = V(6, 1, 6), CanCollide = true, Disabled = true })
	Character:PivotTo(CFrame.new(Lane, 4.3, 0))
	Root.AssemblyLinearVelocity = Vector3.zero
	Hold(0.8)
	Chair.Disabled = false
	Hold(0.3)
	Act(Chair)
	Hold(0.5)
	Says(`on a seat, {Title}`, Chair, Humanoid)
	Leave(Chair, Humanoid)
end
On("Disabled goes off", function() end)
On("the server listens to its Touched", function(Chair) Chair.Touched:Connect(function() end) end)
On("the seat goes into a Folder", function(Chair) Chair.Parent = New("Folder", {}, workspace) end)
On("the seat leaves the Workspace and is back", function(Chair) Chair.Parent = nil Hold(0.3) Chair.Parent = workspace end)
On("CanCollide goes off", function(Chair) Chair.CanCollide = false end)
On("Sit()", function(Chair) Chair:Sit(Humanoid) end)

-- a seat the player left: stays on it, comes back to it, and Sit()
do
	Stand(Character)
	local Chair = Seat(Root.CFrame)
	Hold(0.5)
	Says("a first time", Chair, Humanoid)
	Humanoid.Sit = false
	Hold(4)
	Says("stays where it is for 4 seconds", Chair, Humanoid)
	local Spot = Root.CFrame
	local function Up()
		Humanoid.Sit = false
		repeat Heartbeat:Wait() until not Chair.Occupant
		Hold(0.1)
	end
	local function Back(Title, Away)
		Character:PivotTo(Spot * CFrame.new(0, 0, 12))
		Root.AssemblyLinearVelocity = Vector3.zero
		Hold(Away)
		Character:PivotTo(Spot)
		Root.AssemblyLinearVelocity = Vector3.zero
		Hold(0.5)
		Says(Title, Chair, Humanoid)
	end
	Back("goes and comes back", 0.5)
	Up()
	Back("comes back 1 second after it left", 1)
	Chair:Sit(Humanoid)
	Says("Sit() soon after it left", Chair, Humanoid)
	Hold(0.3)
	Humanoid.Sit = false
	Hold(0.1)
	Chair:Sit(Humanoid)
	Says("Sit() 0.1 seconds after it left", Chair, Humanoid)
	Hold(0.3)
	Up()
	Back("comes back 4 seconds after it left", 4)
	Leave(Chair, Humanoid)
end

-- a seat level with the floor
local function Level(Title, Model, Walk)
	Lane += 40
	local Of, Slabs = Model.Humanoid, {}
	for _, Side in { -8, 8 } do
		table.insert(Slabs, New("Part", { Anchored = true, Size = V(12, 2, 12), Position = V(Lane + Side, 9, 0) }, workspace))
	end
	local Chair = Seat(CFrame.new(Lane, 9, 0), { Size = V(4, 2, 12), CanCollide = true })
	Of.Sit = false
	Model:PivotTo(CFrame.new(Lane - 8, 13.2, 0))
	Model.HumanoidRootPart.AssemblyLinearVelocity = Vector3.zero
	Hold(0.5)
	Walk()
	Hold(1.2)
	workspace:SetAttribute("Do", nil)
	Says(`{Title} walks from a floor onto a seat level with it`, Chair, Of)
	Leave(Chair, Of)
	for _, Slab in Slabs do
		Slab:Destroy()
	end
end
Level("a player", Character, function() workspace:SetAttribute("Do", "walk") end)

-- what the client alone changes on its copy
local function Copy(Title, What, Values)
	Stand(Character)
	local Chair = Seat(CFrame.new(Lane, 5, 60), Values)
	Hold(0.3)
	workspace:SetAttribute("Do", What)
	Hold(0.3)
	if What ~= "bring" then
		Chair.CFrame = Root.CFrame
	end
	Hold(0.6)
	workspace:SetAttribute("Do", nil)
	Says(Title, Chair, Humanoid)
	if What == "bring" then
		print(`its player is where the server has the seat: {(Root.Position - Chair.Position).Magnitude < 4}`)
	end
	Leave(Chair, Humanoid)
end
Copy("a seat 60 away that only the client moves to its player", "bring")
Copy("CanTouch off, on for the client", "CanTouch on", { CanTouch = false })
Copy("CanTouch on, off for the client", "CanTouch off")
Copy("Disabled on, off for the client", "Disabled off", { Disabled = true })
Copy("Disabled off, on for the client", "Disabled on")

-- an anchored character, and who moves the seat that comes to it
local function Pushed(Title, Model, Owner)
	Stand(Model)
	local Body = Model.HumanoidRootPart
	Body.Anchored = true
	Hold(0.2)
	local Chair = Seat(Body.CFrame * CFrame.new(0, 0, 7))
	New("BodyVelocity", { Velocity = V(0, 0, -10), MaxForce = V(1e6, 1e6, 1e6) }, Chair)
	Chair.Anchored = false
	Chair:SetNetworkOwner(Owner)
	Hold(1)
	Says(Title, Chair, Model.Humanoid)
	Body.Anchored = false
	Leave(Chair, Model.Humanoid)
end
Pushed("an anchored player, the server's seat comes", Character, nil)
Pushed("an anchored player, the player's seat comes", Character, Player)

-- (what keeps a player from sitting down, and the same player on a new seat once that is off again. The server's switch comes last of the
-- player's: one who sat down while it was off wasn't seated by the two touches tried after, studio_seat_touch_again.luau)
Stand(Character)
workspace:SetAttribute("Do", "off")
Hold(0.4)
Try("a player whose client switched Seated off", Root.CFrame)
workspace:SetAttribute("Do", "on")
Hold(0.3)
Stand(Character)
Try("the same player, its client switched Seated on again", Root.CFrame)
Stand(Character)
Humanoid.PlatformStand = true
Hold(0.4)
Try("a player in PlatformStand", Root.CFrame)
Humanoid.PlatformStand = false
Hold(0.3)
Stand(Character)
Try("the same player, PlatformStand off again", Root.CFrame)
Stand(Character)
Humanoid:SetStateEnabled(SEATED, false)
Hold(0.4)
Try("a player whose server switched Seated off", Root.CFrame)
Humanoid:SetStateEnabled(SEATED, true)

-- a Humanoid no player has
local Dummy = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
Dummy.Name, Dummy.Parent = "Dummy", workspace
local function Other(Title, Owner, Set, Undo)
	Stand(Dummy)
	Character:PivotTo(CFrame.new(Lane, 3.2, 10))
	Dummy.HumanoidRootPart:SetNetworkOwner(Owner)
	Hold(0.3)
	if Set then
		Set(Dummy.Humanoid)
		Hold(0.2)
	end
	local Chair = Seat(Dummy.HumanoidRootPart.CFrame)
	Hold(0.5)
	Says(`a Dummy, {Title}`, Chair, Dummy.Humanoid)
	Leave(Chair, Dummy.Humanoid)
	if Undo then
		Undo(Dummy.Humanoid)
	end
end
Other("the server's", nil)
Other("a player's", Player)
Other("Seated switched off", nil, function(Of) Of:SetStateEnabled(SEATED, false) end, function(Of) Of:SetStateEnabled(SEATED, true) end)
Pushed("an anchored Dummy, the server's seat comes", Dummy, nil)
Pushed("an anchored Dummy, a player's seat comes", Dummy, Player)
Dummy.HumanoidRootPart:SetNetworkOwner(nil)
Level("a Dummy", Dummy, function() Dummy.Humanoid:MoveTo(V(Lane + 8, 12, 0)) end)
do
	Stand(Dummy)
	local Body = Dummy.HumanoidRootPart
	local Chair = Seat(CFrame.new(Lane, 60, 0), { Disabled = true })
	Hold(0.3)
	Body.Touched:Once(function() Chair.Disabled = false end)
	Chair.CFrame = Body.CFrame
	Hold(0.5)
	Says(`a Dummy, Disabled goes {if Chair.Disabled then "nowhere" else "off"} as its touch is heard`, Chair, Dummy.Humanoid)
	Leave(Chair, Dummy.Humanoid)
end
Other("in PlatformStand", nil, function(Of) Of.PlatformStand = true end, function(Of) Of.PlatformStand = false end)
Other("dead", nil, function(Of) Of.BreakJointsOnDeath = false Of.Health = 0 end)
workspace:SetAttribute("Do", "end")
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
P.meet("loaded")
local Character = Player.Character or Player.CharacterAdded:Wait()
local Humanoid = Character:WaitForChild("Humanoid")
local Animate = Character:FindFirstChild("Animate")
if Animate then
	Animate:Destroy()
end
Hold(0.3)
local Animator = Humanoid:FindFirstChildOfClass("Animator")
for _, Track in if Animator then Animator:GetPlayingAnimationTracks() else {} do
	Track:Stop(0)
end
local Neck, Turn = Character:WaitForChild("Head"):WaitForChild("Neck"), 0
game:GetService("RunService").PreSimulation:Connect(function(Step)
	Turn += Step
	Neck.Transform = CFrame.Angles(0, math.sin(Turn * 4) * 0.3, 0)
end)
workspace:GetAttributeChangedSignal("Do"):Connect(function()
	local What = workspace:GetAttribute("Do")
	if What == "walk" then
		Humanoid:MoveTo(Character.HumanoidRootPart.Position + V(20, 0, 0))
	elseif What == nil then
		Humanoid:MoveTo(Character.HumanoidRootPart.Position)
	elseif What == "bring" then
		workspace.Chair.CFrame = Character.HumanoidRootPart.CFrame
	elseif string.find(What, " ") then
		local Name, Value = string.match(What, "^(%a+) (%a+)$")
		workspace.Chair[Name] = Value == "on"
	elseif What ~= "end" then
		Humanoid:SetStateEnabled(SEATED, What == "on")
	end
end)
P.meet("still")
-- (a meeting waits no longer than some other probes last)
while workspace:GetAttribute("Do") ~= "end" do
	task.wait(0.1)
end
P.meet("end")
