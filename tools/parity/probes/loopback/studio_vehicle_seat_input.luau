-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- What of a client's writes to a VehicleSeat its server hears: Throttle, Steer and their floats, by who sits there and who moves it, and the
-- other properties; and what is left of its writes to a seat the server or the client itself has taken out of the Workspace, also when the
-- client has moved its copy before or after that. The player's control scripts are off, as they write the seat's inputs in every frame. A line
-- before each case with a rider or an owner, and before each that takes the seat itself out, has who sits there and who moves the seat right
-- before the client is asked to write. In the cases with a folder nobody ever sits there, and the seat is anchored.
-- members: VehicleSeat.ThrottleFloat, VehicleSeat.SteerFloat, VehicleSeat.MaxSpeed, VehicleSeat.Torque, VehicleSeat.TurnSpeed, VehicleSeat.HeadsUpDisplay, VehicleSeat.Disabled
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local INPUTS = { "Throttle", "ThrottleFloat", "Steer", "SteerFloat" }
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
local function Text(Value)
	return if type(Value) ~= "number" then tostring(Value) elseif Value ~= Value then "nan" else tostring(math.round(Value * 100) / 100 + 0)
end
local function Read(Car)
	return `{Text(Car.ThrottleFloat)} {Text(Car.Throttle)}, {Text(Car.SteerFloat)} {Text(Car.Steer)}`
end
local function Rest(Car)
	return `MaxSpeed {Text(Car.MaxSpeed)}, Torque {Text(Car.Torque)}, TurnSpeed {Text(Car.TurnSpeed)}, HeadsUpDisplay {Car.HeadsUpDisplay}, Disabled {Car.Disabled}`
end
-- the changes of a seat's inputs, in the order they come
local function Hear(Car, Log)
	for _, Name in INPUTS do
		Car:GetPropertyChangedSignal(Name):Connect(function() table.insert(Log, `{Name} {Text(Car[Name])}`) end)
	end
end
local function Heard(Log)
	return if #Log > 0 then table.concat(Log, ", ") else "nothing"
end
--- server
local Players, Storage, Away = game:GetService("Players"), game:GetService("ReplicatedStorage"), game:GetService("ServerStorage")
Players.CharacterAutoLoads = false
local Player = P.player()
New("Part", { Name = "Floor", Anchored = true, Size = V(2000, 1, 60), Position = V(0, -0.5, 0) }, workspace)
New("SpawnLocation", { Anchored = true, CanCollide = false, Size = V(4, 1, 4), Position = V(-900, -0.5, 0) }, workspace)
P.meet("ready")
Player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
local Character = Player.Character
local Humanoid = Character:WaitForChild("Humanoid")
local Dummy = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
Dummy.Name, Dummy.Parent = "Dummy", workspace
P.meet("loaded")
P.meet("still")
Hold(0.5)
local Lane, Asked = -880, 0
local function Ask(What)
	Asked += 1
	workspace:SetAttribute("Do", `{Asked} {What}`)
end
-- who sits there (told by the Humanoid itself, not by its name) and who moves the seat
local function Setup(Car)
	local Rider = Car.Occupant
	local Seated = if not Rider then "nobody" elseif Rider == Humanoid then "the player" elseif Rider == Dummy.Humanoid then "the Dummy" else "somebody else"
	if Rider and Rider.SeatPart ~= Car then
		Seated ..= " (whose SeatPart it isn't)"
	end
	local Mover = "nobody"
	if Car:IsDescendantOf(workspace) and not Car:IsGrounded() then
		Mover = if Car:GetNetworkOwner() == Player then "the player" else "the server"
	end
	return `{Seated} in it, moved by {Mover}`
end
local function Case(Title, Do, Who, Values, Owner, Holder, Then)
	Lane += 14
	local Given = { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }
	for Name, Value in Values or {} do
		Given[Name] = Value
	end
	Character:PivotTo(CFrame.new(Lane, 3.2, 10))
	Dummy:PivotTo(CFrame.new(Lane, 3.2, -10))
	local Car = New("VehicleSeat", Given, Holder or workspace)
	if Owner then
		Car:SetNetworkOwner(if Owner == "player" then Player else nil)
	end
	if Who then
		Car:Sit(Who.Humanoid)
	end
	Hold(0.4)
	local Log = {}
	Hear(Car, Log)
	print(`{Title}: {Setup(Car)}`)
	Ask(Do)
	Hold(0.3)
	if Then then
		Then(Car)
		Hold(0.3)
	end
	print(`{Title}: {Read(Car)}, heard {Heard(Log)}`)
	if Do == "the rest" then
		print(`{Title}: {Rest(Car)}`)
	end
	Ask(`say {Title}`)
	Hold(0.1)
	Humanoid.Sit = false
	Dummy.Humanoid.Sit = false
	Hold(0.2)
	Car:Destroy()
end
for _, Do in { "floats", "whole numbers", "past 1", "no number", "0.2, then 0.6 in one frame", "0.6, then 0 in one frame", "the rest" } do
	Case(`the player in it writes {Do}`, Do, Character)
end
Case("the player in a loose one", "floats", Character, { Anchored = false })
Case("nobody in it", "floats")
Case("nobody in a loose one the player moves", "floats", nil, { Anchored = false }, "player")
Case("nobody in a loose one the server moves", "floats", nil, { Anchored = false }, "server")
Case("a Dummy in it", "floats", Dummy)
Case("Disabled", "floats", nil, { Disabled = true })
Case("in ReplicatedStorage", "floats", nil, nil, nil, Storage)
Case("the server writes later", "floats", Character, nil, nil, nil, function(Car) Car.ThrottleFloat = -0.5 end)
Case("the server alone writes", "nothing", Character, nil, nil, nil, function(Car)
	Car.ThrottleFloat = -0.5
	Car.Steer = 1
end)
Case("the server writes no number", "nothing", nil, nil, nil, nil, function(Car) Car.ThrottleFloat = 0 / 0 end)
-- a seat out of the Workspace while the client writes to its copy, and the same seat back in it
local function Gone(Title, Leave, Return, Written)
	Lane += 14
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, workspace)
	Hold(0.3)
	local Log = {}
	Hear(Car, Log)
	Ask("find it")
	Hold(0.2)
	if Written then
		Car.ThrottleFloat, Car.MaxSpeed = Written, 40
		Hold(0.2)
	end
	Leave(Car)
	Hold(0.3)
	print(`{Title}: {Setup(Car)}, in {Car.Parent.Name}`)
	Ask("the one it found")
	Hold(0.3)
	print(`{Title}: away {Read(Car)}, MaxSpeed {Text(Car.MaxSpeed)}, heard {Heard(Log)}`)
	Ask(`say {Title}, away`)
	Hold(0.2)
	Return(Car)
	Hold(0.3)
	print(`{Title}: back {Read(Car)}, MaxSpeed {Text(Car.MaxSpeed)}, heard {Heard(Log)}`)
	Ask(`say {Title}, back`)
	Hold(0.2)
	Ask("one more")
	Hold(0.3)
	print(`{Title}: written again {Read(Car)}, heard {Heard(Log)}`)
	Ask(`say {Title}, written again`)
	Hold(0.2)
	Car:Destroy()
end
local function ToStorage(Car) Car.Parent = Away end
local function ToWorkspace(Car) Car.Parent = workspace end
Gone("the server took it out", ToStorage, ToWorkspace)
Gone("the server wrote it and took it out", ToStorage, ToWorkspace, -0.5)
Gone("the client took it out", function() Ask("take it out") end, function() Ask("put it back") end)
Gone("the server wrote it, the client took it out", function() Ask("take it out") end, function() Ask("put it back") end, -0.5)
-- a seat whose folder the server takes out, and what the client does with its copy of the seat before it hears of that, in that moment
-- (`Before`) or later (`After`); `Return`: what the server does to bring them back, all in one frame
local function Folder(Title, Asks, Beside)
	Lane += 14
	local Top = New("Folder", { Name = "Top" }, workspace)
	local Mid = if Asks.Mid then New("Folder", { Name = "Mid" }, Top) else Top
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, if Beside then workspace else Mid)
	Hold(0.3)
	local Log = {}
	Hear(Car, Log)
	Ask("find it")
	Hold(0.2)
	if Asks.Before then
		Ask(Asks.Before)
		Hold(0.2)
	end
	local function Say(When)
		print(`{Title}, {When}: {Read(Car)}, heard {Heard(Log)}`)
		Ask(`say {Title}, {When}`)
		Hold(0.2)
	end
	Top.Parent = Away
	Hold(0.3)
	if Asks.After then
		Ask(Asks.After)
		Hold(0.2)
	end
	Ask("its inputs")
	Hold(0.3)
	Say("away")
	Top.Parent = workspace
	if Asks.Return then
		Asks.Return(Top, Mid, Car)
	end
	Hold(0.3)
	Say("back")
	Ask("one more")
	Hold(0.3)
	Say("written again")
	if Asks.Again then
		Car.Parent = Away
		Hold(0.3)
		Ask("its inputs")
		Hold(0.3)
		Say("away once more")
		Car.Parent = workspace
		Hold(0.3)
		Say("back once more")
		Ask("and more")
		Hold(0.3)
		Say("written after that")
	end
	if Asks.Moved then
		local Made = Asks.Moved(Car, Top)
		Hold(0.3)
		Say("the server moved it in its Workspace")
		Ask("and more")
		Hold(0.3)
		Say("written after that")
		for _, Other in Made do
			Other:Destroy()
		end
	end
	Car:Destroy()
	Mid:Destroy()
	Top:Destroy()
end
Folder("its folder went", {})
Folder("its folder went, the client writes and takes it out", { Before = "as it leaves, write and take it out" })
Folder("its folder went, the client takes it out and writes", { Before = "as it leaves, take it out and write" })
Folder("its folder went, the client writes and puts it in its Workspace", { Before = "as it leaves, write and put it back" })
Folder("the client had taken it out of the folder", { Before = "take it out" })
Folder("the client had put it in its Workspace", { Before = "put it back" })
Folder("the client had put it in the folder", {
	Before = "into the folder",
	Moved = function(Car)
		local Other = New("Folder", { Name = "Other" }, workspace)
		Hold(0.2)
		Car.Parent = Other
		return { Other }
	end,
}, true)
-- (a new model that enters with the seat already in it, and one that comes back so: the seat itself never leaves the server's Workspace)
Folder("the client had put it in the folder, a new model takes it", {
	Before = "into the folder",
	Moved = function(Car)
		local Map = New("Folder", { Name = "Map" })
		local Inner = New("Model", { Name = "Inner" }, Map)
		Map.Parent = workspace
		Car.Parent = Inner
		Inner.Parent = workspace
		return { Map, Inner }
	end,
}, true)
Folder("the client had put it in the folder, a model that comes back takes it", {
	Before = "into the folder",
	Moved = function(Car, Top)
		local Rig = New("Model", { Name = "Rig" }, Top)
		Hold(0.2)
		Top.Parent = Away
		Hold(0.3)
		Top.Parent, Car.Parent = workspace, Rig
		Rig.Parent = workspace
		return { Rig }
	end,
}, true)
Folder("the client puts it in the folder later", { After = "into the folder" }, true)
Folder("moved out of its folder as that comes back", { Again = true, Return = function(_, _, Car) Car.Parent = workspace end })
Folder("moved out with the folder it is in as the one around that comes back", { Mid = true, Return = function(_, Mid) Mid.Parent = workspace end })
Folder("moved out of its folder and in again as that comes back", {
	Return = function(Top, _, Car)
		Car.Parent = workspace
		Car.Parent = Top
	end,
})
Folder("its folder comes back, goes and comes back in one frame", {
	Return = function(Top)
		Top.Parent = Away
		Top.Parent = workspace
	end,
})
-- the server moves a seat within its Workspace, into a folder the client has destroyed its copy of
do
	local Title = "into a folder the client has destroyed"
	Lane += 14
	local Top = New("Folder", { Name = "Top" }, workspace)
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, workspace)
	Hold(0.3)
	local Log = {}
	Hear(Car, Log)
	Ask("find it")
	Hold(0.2)
	Ask("destroy the folder")
	Hold(0.2)
	local function Say(When)
		print(`{Title}, {When}: {Read(Car)}, heard {Heard(Log)}`)
		Ask(`say {Title}, {When}`)
		Hold(0.2)
	end
	Car.Parent = Top
	Hold(0.3)
	Ask("its inputs")
	Hold(0.3)
	Say("there")
	Car.Parent = workspace
	Hold(0.3)
	Say("back")
	Ask("one more")
	Hold(0.3)
	Say("written again")
	Car:Destroy()
	Top:Destroy()
end
-- the client writes in a call the server makes right before it takes the folder out, and again as it hears that the folder left
do
	Lane += 14
	local Top = New("Folder", { Name = "Top" }, workspace)
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, Top)
	local Call = New("RemoteFunction", { Name = "Call" }, workspace)
	Hold(0.3)
	local Log = {}
	Hear(Car, Log)
	Ask("find it")
	Hold(0.2)
	Ask("wait for the call")
	Hold(0.2)
	local Answer
	task.spawn(function() Answer = Call:InvokeClient(Player) end)
	Top.Parent = Away
	Hold(0.3)
	print(`written in a call right before its folder went: {Answer}; away {Read(Car)}, heard {Heard(Log)}`)
	Top.Parent = workspace
	Hold(0.3)
	print(`written in a call right before its folder went: back {Read(Car)}, heard {Heard(Log)}`)
	Ask("say written in a call right before its folder went, back")
	Hold(0.2)
	Call:Destroy()
	Top:Destroy()
end
-- the client writes in a call of the frame its folder comes back in, after which the model it is in by then moves on, or goes and comes back
for _, Case in { { "the model it is in moves on" }, { "the model it is in goes and comes back", Away } } do
	local Title = `written in a call of the frame its folder comes back in, {Case[1]}`
	Lane += 14
	local Top = New("Folder", { Name = "Top" }, workspace)
	local Rig = New("Model", { Name = "Rig" }, Top)
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, Top)
	local Call = New("RemoteFunction", { Name = "Call" }, workspace)
	Hold(0.3)
	local Log = {}
	Hear(Car, Log)
	Ask("find it")
	Hold(0.2)
	Ask("wait for the call")
	Hold(0.2)
	Top.Parent = Away
	Hold(0.3)
	Top.Parent, Car.Parent = workspace, Rig
	task.spawn(function() Call:InvokeClient(Player) end)
	if Case[2] then
		Rig.Parent = Case[2]
	end
	Rig.Parent = workspace
	Hold(0.3)
	print(`{Title}: {Read(Car)}, heard {Heard(Log)}`)
	Ask(`say {Title}`)
	Hold(0.2)
	Ask("one more")
	Hold(0.3)
	print(`{Title}: written again {Read(Car)}, heard {Heard(Log)}`)
	Call:Destroy()
	Top:Destroy()
	Rig:Destroy()
end
-- the server writes in the frame the folder comes back in: right after that, or after a call it makes then, in which the client writes too
for _, Case in { { "0.7", 0.7 }, { "no number", 0 / 0 }, { "0.7 after a call", 0.7, true }, { "no number after a call", 0 / 0, true } } do
	local Title = `the server writes {Case[1]} in the frame the folder comes back in`
	Lane += 14
	local Top = New("Folder", { Name = "Top" }, workspace)
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, Top)
	local Call = New("RemoteFunction", { Name = "Call" }, workspace)
	Hold(0.3)
	local Log = {}
	Hear(Car, Log)
	Ask("find it")
	Hold(0.2)
	Ask("wait for the call")
	Hold(0.2)
	Top.Parent = Away
	Hold(0.3)
	local Answer
	Top.Parent = workspace
	if Case[3] then
		task.spawn(function() Answer = Call:InvokeClient(Player) end)
	end
	Car.ThrottleFloat = Case[2]
	Hold(0.3)
	print(`{Title}: {Read(Car)}, heard {Heard(Log)}`)
	if Case[3] then
		print(`{Title}: {Answer}`)
	end
	Ask(`say {Title}`)
	Hold(0.2)
	Ask("one more")
	Hold(0.3)
	print(`{Title}: written again {Read(Car)}, heard {Heard(Log)}`)
	Call:Destroy()
	Top:Destroy()
end
-- a write on its way as the folder leaves: the client writes in every frame until it hears of that
do
	Lane += 14
	local Top = New("Folder", { Name = "Top" }, workspace)
	local Car = New("VehicleSeat", { Name = "Car", Anchored = true, Size = V(4, 1, 4), Position = V(Lane, 2, 0) }, Top)
	Hold(0.3)
	Ask("find it")
	Hold(0.2)
	Ask("in every frame")
	Hold(0.3)
	local Had, Later = Car.ThrottleFloat, 0
	Car:GetPropertyChangedSignal("ThrottleFloat"):Connect(function() Later += 1 end)
	Top.Parent = Away
	Hold(0.3)
	print(`written in every frame: the server had heard some {Had > 0}`)
	print(`written in every frame: the server heard more once its folder had left {Later > 0}`)
	Top.Parent = workspace
	Hold(0.3)
	workspace:SetAttribute("Had", Car.ThrottleFloat)
	Ask("compare")
	Hold(0.2)
	Top:Destroy()
end
workspace:SetAttribute("Do", "end")
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
P.meet("loaded")
local Module = Player:WaitForChild("PlayerScripts"):FindFirstChild("PlayerModule")
if Module then
	require(Module):GetControls():Disable()
end
local Car, Log, Found, Top
workspace:GetAttributeChangedSignal("Do"):Connect(function()
	local What = string.match(workspace:GetAttribute("Do"), "^%d+ (.*)$")
	if not What then
		return
	end
	local Say = string.match(What, "^say (.*)$")
	if Say then
		print(`{Say}: the client reads {Read(Car)}, heard {Heard(Log)}`)
		if Found then
			print(`{Say}: the client's copy is in {Car.Parent and Car.Parent.Name}, MaxSpeed {Text(Car.MaxSpeed)}`)
		end
		return
	end
	if What == "find it" then
		Car, Log = workspace:FindFirstChild("Car", true), {}
		Found, Top = Car, workspace:FindFirstChild("Top")
		Hear(Car, Log)
		return
	elseif What == "compare" then
		print(`written in every frame: once it is back, the client reads what the server has {Car.ThrottleFloat == workspace:GetAttribute("Had")}`)
		return
	elseif What == "its inputs" then
		Car.ThrottleFloat, Car.SteerFloat = 0.75, -1
		return
	elseif What == "into the folder" then
		Car.Parent = Top
		return
	elseif What == "destroy the folder" then
		Top:Destroy()
		return
	elseif What == "wait for the call" then
		local Copy, From = Car, Top
		workspace.Call.OnClientInvoke = function()
			local Had = Text(Copy.ThrottleFloat)
			Copy.ThrottleFloat = 0.4
			return `the client's folder was in its Workspace {From.Parent == workspace}, its seat read {Had}`
		end
		From.AncestryChanged:Once(function() Copy.ThrottleFloat = 0.9 end)
		return
	elseif string.find(What, "^as it leaves") then
		local Copy, From = Car, Top
		local Leaves
		Leaves = From.AncestryChanged:Connect(function()
			Leaves:Disconnect()
			if What == "as it leaves, take it out and write" then
				Copy.Parent = nil
			end
			Copy.ThrottleFloat, Copy.SteerFloat = 0.5, -0.5
			if What == "as it leaves, write and take it out" then
				Copy.Parent = nil
			elseif What == "as it leaves, write and put it back" then
				Copy.Parent = workspace
			end
		end)
		return
	elseif What == "in every frame" then
		local Copy, From, Count = Car, Top, 0
		while From:IsDescendantOf(workspace) do
			Count += 1
			Copy.ThrottleFloat = Count / 1000
			Heartbeat:Wait()
		end
		return
	elseif What == "the one it found" then
		Car.ThrottleFloat, Car.SteerFloat, Car.MaxSpeed = 0.75, -1, 77
		return
	elseif What == "one more" then
		Car.ThrottleFloat, Car.SteerFloat = 0.25, 0.5
		return
	elseif What == "and more" then
		Car.ThrottleFloat, Car.SteerFloat = -0.25, 1
		return
	elseif What == "take it out" or What == "put it back" then
		Car.Parent = if What == "put it back" then workspace else nil
		return
	end
	Car, Log = workspace:FindFirstChild("Car") or game:GetService("ReplicatedStorage"):FindFirstChild("Car"), {}
	Hear(Car, Log)
	if What == "floats" then
		Car.ThrottleFloat, Car.SteerFloat = 0.6, -0.3
	elseif What == "whole numbers" then
		Car.Throttle, Car.Steer = 1, -1
	elseif What == "past 1" then
		Car.ThrottleFloat, Car.SteerFloat = 3, -4
	elseif What == "no number" then
		Car.ThrottleFloat = 0 / 0
	elseif What == "0.2, then 0.6 in one frame" then
		Car.ThrottleFloat = 0.2
		Car.ThrottleFloat = 0.6
	elseif What == "0.6, then 0 in one frame" then
		Car.ThrottleFloat = 0.6
		Car.ThrottleFloat = 0
	elseif What == "the rest" then
		Car.MaxSpeed, Car.Torque, Car.TurnSpeed, Car.HeadsUpDisplay, Car.Disabled = 77, 33, 5, false, true
	end
end)
P.meet("still")
-- (a meeting waits no longer than some other probes last)
while workspace:GetAttribute("Do") ~= "end" do
	task.wait(0.1)
end
P.meet("end")
