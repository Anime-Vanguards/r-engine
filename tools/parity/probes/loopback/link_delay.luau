-- parity: loopback place=studio
-- What crosses between a server and its client together, and how long it takes: in one step the server fires a RemoteEvent, writes a
-- value, makes an instance and equips a tool from the player's Backpack; the client answers the event as it comes and fires another
-- as the tool is equipped; the server notes both answers and the client's grip. Then the client drops its tool and equips it from
-- the Workspace beside an event the server echoes. Every step waits for what it measures, ten seconds at most. Frames are
-- Heartbeats of the side that counts them, seconds its os.clock.
local RunService = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
local TRIALS = 8
local Frame = 0
RunService.Heartbeat:Connect(function()
	Frame += 1
end)
local Marks = {}
local function Mark(Name)
	if not Marks[Name] then
		Marks[Name] = { Frame, os.clock() }
	end
end
local function Await(Names)
	local Deadline = os.clock() + 10
	for _, Name in Names do
		while not Marks[Name] and os.clock() < Deadline do
			task.wait()
		end
	end
end
-- the frames and the milliseconds from one mark to another, over the trials
local Found = {}
local function Between(Label, From, To)
	local Entry = Found[Label]
	if not Entry then
		Entry = { Frames = {}, Times = {} }
		Found[Label] = Entry
		table.insert(Found, Label)
	end
	local A, B = Marks[From], Marks[To]
	if A and B then
		table.insert(Entry.Frames, B[1] - A[1])
		table.insert(Entry.Times, math.round((B[2] - A[2]) * 1000))
	end
end
local function Report()
	for _, Label in Found do
		if type(Label) == "string" then
			local Entry = Found[Label]
			table.sort(Entry.Frames)
			table.sort(Entry.Times)
			print(Label .. ": " .. #Entry.Frames .. " of " .. TRIALS)
			print("raw " .. Label .. ": frames " .. table.concat(Entry.Frames, " ") .. "; ms " .. table.concat(Entry.Times, " "))
		end
	end
end
-- whether one thing came in the same frame as another, or within a frame of it, in every trial
local function Together(Label, Text)
	local Entry = Found[Label]
	local Same, Near = #Entry.Frames > 0, #Entry.Frames > 0
	for _, Count in Entry.Frames do
		Same = Same and Count == 0
		Near = Near and math.abs(Count) <= 1
	end
	print(Text .. ": the same frame " .. tostring(Same) .. ", within a frame " .. tostring(Near))
end
local function Lag()
	local Ok, Value = pcall(function()
		return settings().Network.IncomingReplicationLag
	end)
	return if Ok then tostring(Value) else "error " .. P.err(Value)
end
--- server
local V = Vector3.new
local Me = P.player()
local Deadline = os.clock() + 30
while (Me.Character == nil or not Me:HasAppearanceLoaded()) and os.clock() < Deadline do
	task.wait()
end
local Floor = Instance.new("Part")
Floor.Name = "Floor"
Floor.Anchored = true
Floor.Size = V(512, 2, 512)
Floor.Position = V(0, -1, 0)
Floor.Parent = workspace
local Starter = Instance.new("Model")
Starter.Name = "StarterCharacter"
local Parts = {}
for _, Entry in { { "HumanoidRootPart", V(2, 2, 1), V(0, 3, 0) }, { "Torso", V(2, 2, 1), V(0, 3, 0) }, { "Right Arm", V(1, 2, 1), V(1.5, 3, 0) } } do
	local Q = Instance.new("Part")
	Q.Name = Entry[1]
	Q.Size = Entry[2]
	Q.Position = Entry[3]
	Q.Parent = Starter
	Parts[Entry[1]] = Q
end
for _, Joint in { { "RootJoint", "HumanoidRootPart", "Torso" }, { "Right Shoulder", "Torso", "Right Arm" } } do
	local W = Instance.new("Motor6D")
	W.Name = Joint[1]
	W.Part0 = Parts[Joint[2]]
	W.Part1 = Parts[Joint[3]]
	W.C0 = Parts[Joint[2]].CFrame:ToObjectSpace(Parts[Joint[3]].CFrame)
	W.Parent = Parts[Joint[2]]
end
Instance.new("Humanoid").Parent = Starter
Starter.PrimaryPart = Parts.HumanoidRootPart
Starter.Parent = game:GetService("StarterPlayer")
Me.CanLoadCharacterAppearance = false
Me:LoadCharacter()
local C = Me.Character
local Humanoid = C:FindFirstChildOfClass("Humanoid")
local Pack = Me:FindFirstChildOfClass("Backpack")
local T = Instance.new("Tool")
T.Name = "T"
local Handle = Instance.new("Part")
Handle.Name = "Handle"
Handle.Size = V(1, 1, 4)
Handle.Position = V(10, 5, 10)
Handle.Parent = T
T.Parent = Pack
local Event = Instance.new("RemoteEvent")
Event.Name = "Event"
Event.Parent = Storage
local Number = Instance.new("NumberValue")
Number.Name = "Number"
Number.Parent = Storage
local Box = Instance.new("Folder")
Box.Name = "Box"
Box.Parent = Storage
Event.OnServerEvent:Connect(function(_, Name)
	Mark(Name)
	if Name == "drop" or Name == "pick" then
		Event:FireClient(Me, Name .. " echo")
	end
end)
C.DescendantAdded:Connect(function(X)
	if X.Name == "RightGrip" then
		Mark("grip")
	end
end)
P.meet("ready")
task.wait(0.5)
for Trial = 1, TRIALS do
	P.meet("trial " .. Trial)
	table.clear(Marks)
	Mark("call")
	Event:FireClient(Me, "go")
	Number.Value = Trial
	local New = Instance.new("Folder")
	New.Name = "New" .. Trial
	New.Parent = Box
	Humanoid:EquipTool(T)
	Await({ "go back", "equipped", "grip" })
	Between("the event's answer after the call", "call", "go back")
	Between("the equipped tool's event after the call", "call", "equipped")
	Between("the grip after the call", "call", "grip")
	Between("the grip after the equipped tool's event", "equipped", "grip")
	P.meet("held " .. Trial)
	-- (the client drops the tool, then picks it up; the server puts it back in the Backpack)
	P.meet("dropped " .. Trial)
	P.meet("picked " .. Trial)
	Humanoid:UnequipTools()
	P.meet("back " .. Trial)
	for _, X in C:GetDescendants() do
		if X.Name == "RightGrip" then
			X:Destroy()
		end
	end
	task.wait(0.3)
end
print("lag " .. Lag())
print("raw ping " .. math.round(Me:GetNetworkPing() * 1000) .. " ms")
Report()
Together("the grip after the equipped tool's event", "the grip and the event fired as the tool is equipped")
P.meet("end")
--- client
local Me = P.player()
P.meet("ready")
local Character = Me.Character
local Deadline = os.clock() + 10
while not (Character and Character:FindFirstChild("Right Arm") and Character:FindFirstChildOfClass("Humanoid")) and os.clock() < Deadline do
	task.wait()
	Character = Me.Character
end
local C = Character
local Humanoid = C:FindFirstChildOfClass("Humanoid")
local T = Me:FindFirstChildOfClass("Backpack"):WaitForChild("T", 10)
local Event = Storage:WaitForChild("Event", 10)
local Number = Storage:WaitForChild("Number", 10)
local Box = Storage:WaitForChild("Box", 10)
local Stage = ""
Event.OnClientEvent:Connect(function(Name)
	Mark(Name)
	if Name == "go" then
		Event:FireServer("go back")
	end
end)
Number.Changed:Connect(function()
	Mark("value")
end)
Box.ChildAdded:Connect(function()
	Mark("child")
end)
T.Equipped:Connect(function()
	Mark("equipped")
	if Stage == "server" then
		Event:FireServer("equipped")
	end
end)
C.ChildAdded:Connect(function(X)
	if X == T then
		Mark("tool in")
	end
end)
C.DescendantRemoving:Connect(function(X)
	if X.Name == "RightGrip" then
		Mark("grip gone")
	end
end)
for Trial = 1, TRIALS do
	table.clear(Marks)
	Stage = "server"
	P.meet("trial " .. Trial)
	Await({ "go", "value", "child", "tool in", "equipped" })
	Between("the value after the event", "go", "value")
	Between("the instance after the event", "go", "child")
	Between("the tool's move after the event", "go", "tool in")
	Between("Equipped after the event", "go", "equipped")
	P.meet("held " .. Trial)
	Stage = "client"
	table.clear(Marks)
	Mark("call")
	Event:FireServer("drop")
	T.Parent = workspace
	Await({ "drop echo", "grip gone" })
	Between("the dropping event's echo after the call", "call", "drop echo")
	Between("the dropped tool's grip gone after the echo", "drop echo", "grip gone")
	P.meet("dropped " .. Trial)
	table.clear(Marks)
	Mark("call")
	Event:FireServer("pick")
	Humanoid:EquipTool(T)
	Await({ "pick echo", "tool in" })
	Between("the picking event's echo after the call", "call", "pick echo")
	Between("the picked tool's move after the echo", "pick echo", "tool in")
	P.meet("picked " .. Trial)
	P.meet("back " .. Trial)
end
print("lag " .. Lag())
print("raw ping " .. math.round(Me:GetNetworkPing() * 1000) .. " ms")
Report()
Together("the value after the event", "a value written beside an event")
Together("the instance after the event", "an instance made beside an event")
Together("the tool's move after the event", "a tool moved beside an event")
Together("the dropped tool's grip gone after the echo", "a dropped tool's grip and the echo of an event fired before the drop")
Together("the picked tool's move after the echo", "a picked up tool's move and the echo of an event fired before the call")
P.meet("end")
