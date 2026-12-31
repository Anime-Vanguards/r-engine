-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- Which SeatPart a player's Humanoid has on either side after it got off a seat, and whether it sits down on the next one: it sat while
-- the server had its Seated off, so that the server's Humanoid never was in that state, or the server switches it while it sits. What ends
-- the sitting (Sit written false, the seat or its weld destroyed, Disabled), and what comes next: touches, Sit() on a new seat or on the
-- one it left, the server moving the character, or Sit written true and false. The client has its own Seated on all along.
-- members: Humanoid.SeatPart, Humanoid.Sit, Humanoid:SetStateEnabled, Humanoid:GetState, Seat.Occupant, Seat.Disabled, Seat:Sit, BasePart:SetNetworkOwner
local Heartbeat = game:GetService("RunService").Heartbeat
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
local Ask = New("RemoteFunction", { Name = "Ask" }, game:GetService("ReplicatedStorage"))
New("Part", { Name = "Floor", Anchored = true, Size = Vector3.new(2000, 1, 60), Position = Vector3.new(900, -0.5, 0) }, workspace)
P.meet("ready")
local Character, Root, Humanoid
local Lane = 0
local function Fresh()
	Player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
	Character = Player.Character
	Root, Humanoid = Character:WaitForChild("HumanoidRootPart"), Character:WaitForChild("Humanoid")
	Ask:InvokeClient(Player, "take")
end
local function Switch(On)
	Humanoid:SetStateEnabled(SEATED, On)
	Hold(0.3)
end
-- (a new place each time, so that no seat is touched twice)
local function Seat()
	Lane += 10
	Character:PivotTo(CFrame.new(Lane, 3.2, 0))
	Root.AssemblyLinearVelocity = Vector3.zero
	Hold(0.3)
	return New("Seat", { Name = "Chair", Anchored = true, CanCollide = false, Size = Vector3.one, CFrame = Root.CFrame }, workspace)
end
local function Sits(Chair) return if Chair.Occupant == Humanoid then "sits" else "no" end
local function Both() return `SeatPart: server {Humanoid.SeatPart ~= nil}, client {Ask:InvokeClient(Player, "read")}` end
local function Leave(Chair, How)
	if How == "the seat is destroyed" then
		Chair:Destroy()
	elseif How == "the weld is destroyed" then
		Chair.SeatWeld:Destroy()
	elseif How == "Disabled goes on" then
		Chair.Disabled = true
	else
		Humanoid.Sit = false
	end
	repeat Heartbeat:Wait() until not Chair.Occupant
	Hold(0.4)
end
local function Touch(Title)
	local Chair = Seat()
	Hold(0.5)
	print(`{Title}: {Sits(Chair)}`)
	if Chair.Occupant then
		Leave(Chair)
	end
	Chair:Destroy()
end
-- a new character sits down by touch with the server's Seated off, and gets off
local function Off(Title, How)
	Fresh()
	Switch(false)
	local Chair = Seat()
	Hold(0.5)
	print(`{Title}, Seated off on the server: {Sits(Chair)}, its state there {if Humanoid:GetState() == SEATED then "Seated" else "another"}, {Both()}`)
	Leave(Chair, How)
	print(`{Title}, off the seat: Sit {Humanoid.Sit}, {Both()}`)
	Switch(true)
	return Chair
end
for _, How in { "Sit is written false", "the seat is destroyed", "the weld is destroyed", "Disabled goes on" } do
	Off(How, How):Destroy()
	Touch(`{How}, Seated on again, it touches a seat`)
	Touch(`{How}, it touches one more`)
	print(`{How}, after both: {Both()}`)
end

local Kept = Off("then Sit() on a new seat")
local Chair = Seat()
Hold(0.3)
Chair:Sit(Humanoid)
Hold(0.3)
print(`then Sit() on a new seat: {Sits(Chair)}, {Both()}`)
Leave(Chair)
print(`then Sit() on a new seat, off it: {Both()}`)
Chair:Destroy()
Kept:Destroy()
Touch("then Sit() on a new seat, off it, it touches a seat")

Kept = Off("then Sit() on the seat it left")
Kept:Sit(Humanoid)
Hold(0.3)
print(`then Sit() on the seat it left: {Sits(Kept)}, {Both()}`)
Leave(Kept)
print(`then Sit() on the seat it left, off it: {Both()}`)
Kept:Destroy()
Touch("then Sit() on the seat it left, off it, it touches a seat")

Off("then the server moves it"):Destroy()
Root:SetNetworkOwner(nil)
Hold(0.3)
Touch("then the server moves it, it touches a seat")
print(`then the server moves it, off the seat: {Both()}`)

Off("then Sit is written"):Destroy()
Humanoid.Sit = true
Hold(0.4)
print(`then Sit is written true: {Both()}`)
Humanoid.Sit = false
Hold(0.4)
print(`then Sit is written false: {Both()}`)
Touch("then Sit is written, it touches a seat")

for _, On in { true, false } do
	Fresh()
	Switch(not On)
	Chair = Seat()
	Hold(0.5)
	Switch(On)
	local Title = `the server switches Seated {if On then "on" else "off"} while it sits`
	print(`{Title}: {Sits(Chair)}, {Both()}`)
	Leave(Chair)
	print(`{Title}, off the seat: {Both()}`)
	Chair:Destroy()
	Switch(true)
	Touch(`{Title}, it touches a seat after that`)
end
P.meet("end")
--- client
local Player = P.player()
local Ask = game:GetService("ReplicatedStorage"):WaitForChild("Ask")
local Humanoid
function Ask.OnClientInvoke(What)
	if What == "read" then
		return Humanoid.SeatPart ~= nil
	end
	repeat Heartbeat:Wait() until Player.Character and Player.Character.Parent and Player.Character:FindFirstChildOfClass("Humanoid") ~= Humanoid
	Humanoid = Player.Character:WaitForChild("Humanoid")
	local Animate = Player.Character:WaitForChild("Animate", 1)
	if Animate then
		Animate:Destroy()
	end
	Hold(0.5)
	return true
end
P.meet("ready")
P.meet("end")
