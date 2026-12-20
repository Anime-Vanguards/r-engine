-- parity: loopback place=studio
-- Tools' grips (src/services/tools.rs "Who makes it", "Its removal"): who makes a tool's RightGrip and when each side has it, by
-- where the tool comes from (the player's Backpack, the Workspace, ReplicatedStorage, ServerStorage, a new instance made in the
-- Backpack or with no parent, one with no handle), on the probe's R6 rig and the default R15; Equipped of a tool that arrives at
-- the client as a new instance, heard by a handler connected in ChildAdded or k frames on; a tool equipped for one frame (the
-- client's grip reaches the server after it left). Frames are Heartbeats, the server's from its call, a client's from the first
-- event of the step it notes; 2 and more read "later". How long a client's grip takes to reach the server is the link's: the client
-- fires an event as it hears the tool equipped (from ChildAdded where its listener comes later), and the server's line says whether
-- the grip came in the call's frame or with, before or after that event. Each case waits for both, five seconds at most.
local RunService = game:GetService("RunService")
local Frame = 0
local Order = {}
local function NoteAt(Text)
	table.insert(Order, { Text, Frame })
end
local Base
-- the frame the client's event came in (the server's)
local AnswerAt
local function Flush(Label)
	local Parts = {}
	local First = Base or (Order[1] and Order[1][2]) or Frame
	for _, Entry in Order do
		local At = Entry[2] - First
		if Entry[1] == "the client's event" then
			table.insert(Parts, Entry[1])
		elseif P.side == "server" and string.sub(Entry[1], 1, 10) == "grip added" then
			table.insert(Parts, Entry[1] .. (if Entry[2] == AnswerAt then " with the client's event" elseif At == 0 then " in the call's frame" elseif AnswerAt == nil then " and no client's event" elseif Entry[2] < AnswerAt then " before the client's event" else " after the client's event"))
		else
			table.insert(Parts, Entry[1] .. "@" .. (if At >= 2 then "later" else tostring(At)))
		end
	end
	print(Label .. ": " .. table.concat(Parts, ", "))
	table.clear(Order)
end
local function Where(X)
	return if X.Parent then X.Parent.ClassName else "nil"
end
local function Zero(Value)
	if Value == 0 then
		return if 1 / Value < 0 then "-0" else "+0"
	end
	return P.num(Value)
end
local function Holds(C, T)
	for _, X in C:GetDescendants() do
		if X.Name == "RightGrip" and X.Part1 and X.Part1.Parent == T then
			return true
		end
	end
	return false
end
local function FullGrip(C)
	local Lines = {}
	for _, X in C:GetDescendants() do
		if X.Name == "RightGrip" then
			table.insert(Lines, X.ClassName .. " in " .. X.Parent.Name .. " " .. tostring(X.Part0) .. ">" .. tostring(X.Part1 and X.Part1.Parent) .. " C0 " .. P.nums(X.C0:GetComponents()) .. " C1 " .. P.nums(X.C1:GetComponents()))
		end
	end
	return if #Lines == 0 then "no grip" else table.concat(Lines, "; ")
end
-- the client's event to the server, for the case it is in
local Answer
local Case = ""
local function Tell()
	if P.side == "client" then
		Answer:FireServer(Case)
	end
end
local Watched = {}
local function WatchTool(T, Delay)
	if Watched[T] then
		return
	end
	Watched[T] = true
	local function Listen()
		T.Equipped:Connect(function(Mouse)
			NoteAt(T.Name .. " Equipped " .. typeof(Mouse) .. " in " .. Where(T))
			if Delay == nil or Delay < 0 then
				Tell()
			end
		end)
	end
	if Delay == nil or Delay < 0 then
		Listen()
	else
		task.spawn(function()
			for _ = 1, Delay do
				RunService.Heartbeat:Wait()
			end
			NoteAt(T.Name .. " listens")
			Listen()
		end)
	end
	T.Unequipped:Connect(function()
		NoteAt(T.Name .. " Unequipped in " .. Where(T))
	end)
	T.AncestryChanged:Connect(function(Child)
		if Child == T then
			NoteAt(T.Name .. " AncestryChanged " .. Where(T))
		end
	end)
end
-- the tool that came into the character last
local Taken
local Delay = -1
RunService.Heartbeat:Connect(function()
	Frame += 1
end)
local function Watch(C)
	C.ChildAdded:Connect(function(X)
		if X:IsA("Tool") then
			Taken = X
			NoteAt("character ChildAdded " .. X.Name)
			WatchTool(X, Delay)
			if Delay >= 0 then
				Tell()
			end
		end
	end)
	C.ChildRemoved:Connect(function(X)
		if X:IsA("Tool") then
			NoteAt("character ChildRemoved " .. X.Name)
		end
	end)
	C.DescendantAdded:Connect(function(X)
		if X.Name == "RightGrip" then
			NoteAt("grip added " .. Zero(select(12, X.C0:GetComponents())) .. " to " .. tostring(X.Part1 and X.Part1.Parent))
		end
	end)
	C.DescendantRemoving:Connect(function(X)
		if X.Name == "RightGrip" then
			NoteAt("grip removing")
		end
	end)
end
-- { label, the client's Equipped listener k frames after the arrival (none: in ChildAdded) }
local Cases = {
	{ "backpack" },
	{ "workspace" },
	{ "new in backpack" },
	{ "new, no parent" },
	{ "from ReplicatedStorage" },
	{ "from ServerStorage" },
	{ "new, no handle" },
	{ "new in backpack, heard at once", 0 },
	{ "new in backpack, heard 1 frame on", 1 },
	{ "new in backpack, heard 3 frames on", 3 },
	{ "new in backpack, heard 10 frames on", 10 },
	{ "new, no handle, heard 3 frames on", 3 },
	{ "equipped for a frame" },
	{ "backpack by Parent" },
}
local R15Cases = { { "R15 backpack" }, { "R15 workspace" }, { "R15 new in backpack" } }
--- server
local Players = game:GetService("Players")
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
local function Rig(Name, Spec)
	local M = Instance.new("Model")
	M.Name = Name
	local Parts = {}
	for _, Entry in Spec.parts do
		local Q = Instance.new("Part")
		Q.Name = Entry[1]
		Q.Size = Entry[2]
		Q.Position = Entry[3]
		Q.Parent = M
		Parts[Entry[1]] = Q
	end
	for _, Joint in Spec.joints do
		local W = Instance.new("Motor6D")
		W.Name = Joint[1]
		W.Part0 = Parts[Joint[2]]
		W.Part1 = Parts[Joint[3]]
		W.C0 = Parts[Joint[2]].CFrame:ToObjectSpace(Parts[Joint[3]].CFrame)
		W.Parent = Parts[Joint[2]]
	end
	local G = Instance.new("Attachment")
	G.Name = "RightGripAttachment"
	G.CFrame = CFrame.new(0.1, -0.9, 0.2)
	G.Parent = Parts["Right Arm"]
	local H = Instance.new("Humanoid")
	H.Parent = M
	M.PrimaryPart = Parts.HumanoidRootPart
	return M
end
local Starter = Rig("StarterCharacter", {
	parts = { { "HumanoidRootPart", V(2, 2, 1), V(0, 3, 0) }, { "Torso", V(2, 2, 1), V(0, 3, 0) }, { "Right Arm", V(1, 2, 1), V(1.5, 3, 0) } },
	joints = { { "RootJoint", "HumanoidRootPart", "Torso" }, { "Right Shoulder", "Torso", "Right Arm" } },
})
Starter.Parent = game:GetService("StarterPlayer")
Me.CanLoadCharacterAppearance = false
Me:LoadCharacter()
local C = Me.Character
Watch(C)
local Pack = Me:FindFirstChildOfClass("Backpack")
Answer = Instance.new("RemoteEvent")
Answer.Name = "Answer"
Answer.OnServerEvent:Connect(function(_, Label)
	if Label == Case and not AnswerAt then
		AnswerAt = Frame
		NoteAt("the client's event")
	end
end)
Answer.Parent = game:GetService("ReplicatedStorage")
local function Tool(Name, Parent, Handle)
	local T = Instance.new("Tool")
	T.Name = Name
	T.RequiresHandle = Handle ~= false
	if Handle ~= false then
		local H = Instance.new("Part")
		H.Name = "Handle"
		H.Size = V(1, 1, 4)
		H.Position = V(10, 5, 10)
		H.Parent = T
	end
	T.Grip = CFrame.new(0, 0, -1.5)
	WatchTool(T)
	T.Parent = Parent
	return T
end
local T1 = Tool("T1", Pack)
local TW = Tool("TW", nil)
local TR = Tool("TR", game:GetService("ReplicatedStorage"))
local TS = Tool("TS", game:GetService("ServerStorage"))
local function Humanoid()
	return C:FindFirstChildOfClass("Humanoid")
end
local Count = 0
local function New(Handle, Parent)
	Count += 1
	return Tool("N" .. Count, Parent, Handle)
end
local Actions = {
	["backpack"] = function() Humanoid():EquipTool(T1) end,
	["workspace"] = function() Humanoid():EquipTool(TW) end,
	["new in backpack"] = function() Humanoid():EquipTool(New(true, Pack)) end,
	["new, no parent"] = function() Humanoid():EquipTool(New(true, nil)) end,
	["from ReplicatedStorage"] = function() Humanoid():EquipTool(TR) end,
	["from ServerStorage"] = function() Humanoid():EquipTool(TS) end,
	["new, no handle"] = function() Humanoid():EquipTool(New(false, nil)) end,
	["new in backpack, heard at once"] = function() Humanoid():EquipTool(New(true, Pack)) end,
	["new in backpack, heard 1 frame on"] = function() Humanoid():EquipTool(New(true, Pack)) end,
	["new in backpack, heard 3 frames on"] = function() Humanoid():EquipTool(New(true, Pack)) end,
	["new in backpack, heard 10 frames on"] = function() Humanoid():EquipTool(New(true, Pack)) end,
	["new, no handle, heard 3 frames on"] = function() Humanoid():EquipTool(New(false, nil)) end,
	["equipped for a frame"] = function()
		Humanoid():EquipTool(T1)
		RunService.Heartbeat:Wait()
		Humanoid():UnequipTools()
	end,
	["backpack by Parent"] = function() T1.Parent = C end,
	["R15 backpack"] = function() Humanoid():EquipTool(T1) end,
	["R15 workspace"] = function() Humanoid():EquipTool(TW) end,
	["R15 new in backpack"] = function() Humanoid():EquipTool(New(true, Pack)) end,
}
-- (a tool put in the Workspace away from the player, its handle the server's: a handle the client owned as it fell reached the
-- client's grip a frame or more late in one take of two)
local function Place(T)
	T.Handle.Position = V(200, 5, 200)
	T.Parent = workspace
	T.Handle:SetNetworkOwner(nil)
end
local Prepare = {
	["workspace"] = function() Place(TW) end,
	["R15 workspace"] = function() Place(TW) end,
}
local function Run(List)
	for _, Entry in List do
		local Label = Entry[1]
		if Prepare[Label] then
			Prepare[Label]()
		end
		P.meet(Label .. " made")
		P.meet(Label)
		table.clear(Order)
		Base, AnswerAt, Taken = Frame, nil, nil
		Case = Label
		Actions[Label]()
		NoteAt("called")
		local Limit = os.clock() + 5
		while not (AnswerAt and Taken and (not Taken.RequiresHandle or Holds(C, Taken))) and os.clock() < Limit do
			RunService.Heartbeat:Wait()
		end
		-- (and what comes without being waited for: a listener ten frames on, a grip no case expects)
		task.wait(0.3)
		Flush(Label .. " in")
		print(Label .. " grip: " .. FullGrip(C))
		P.meet(Label .. " held")
		P.meet(Label .. " out")
		Base = Frame
		Humanoid():UnequipTools()
		NoteAt("called")
		for _ = 1, 10 do
			RunService.Heartbeat:Wait()
		end
		Flush(Label .. " out")
		print(Label .. " out grip: " .. FullGrip(C))
		P.meet(Label .. " done")
	end
end
P.meet("loaded")
Run(Cases)
P.meet("R6 end")
-- the default R15 rig
Starter:Destroy()
Me:LoadCharacter()
C = Me.Character
Watch(C)
Pack = Me:FindFirstChildOfClass("Backpack")
T1 = Tool("T1", Pack)
TW = Tool("TW", nil)
P.meet("R15 loaded")
Run(R15Cases)
P.meet("end")
--- client
local Me = P.player()
P.meet("loaded")
local function Character(Arm)
	local Deadline = os.clock() + 10
	while not (Me.Character and Me.Character:FindFirstChild(Arm)) and os.clock() < Deadline do
		task.wait()
	end
	return Me.Character
end
Answer = game:GetService("ReplicatedStorage"):WaitForChild("Answer", 10)
local function Run(List, C)
	for _, Entry in List do
		local Label = Entry[1]
		P.meet(Label .. " made")
		Case = Label
		for _, Holder in { C, Me:FindFirstChildOfClass("Backpack"), workspace, game:GetService("ReplicatedStorage") } do
			for _, T in Holder:GetChildren() do
				if T:IsA("Tool") then
					WatchTool(T)
				end
			end
		end
		Delay = Entry[2] or -1
		table.clear(Order)
		Base = nil
		P.meet(Label)
		P.meet(Label .. " held")
		Flush(Label .. " in")
		print(Label .. " grip: " .. FullGrip(C))
		P.meet(Label .. " out")
		P.meet(Label .. " done")
		Flush(Label .. " out")
		print(Label .. " out grip: " .. FullGrip(C))
	end
end
local C = Character("Right Arm")
Watch(C)
Run(Cases, C)
P.meet("R6 end")
P.meet("R15 loaded")
C = Character("RightHand")
Watch(C)
Run(R15Cases, C)
P.meet("end")
