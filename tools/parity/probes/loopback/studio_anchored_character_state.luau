-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- The state of a Humanoid whose root part is Anchored, on both sides: a player's character, beside the same loose, and an NPC the player had
-- got by being near it. What each side's StateChanged names, one after the other, and what GetState reads half a second after the server or
-- the player's client did something. Of a loose one it is the first state alone, as one that gets up from the floor tips over now and then.
-- Each list of steps has a new character; "let go" is the server's Anchored = false. What kills comes with the Health and how often Died fired;
-- what the client's Sit does is in two lines, the states and the last one.
-- members: Humanoid:GetState, Humanoid.StateChanged, Humanoid.PlatformStand, Humanoid.Sit, Humanoid.Jump, Humanoid:ChangeState, Humanoid.Health, Humanoid.Died, Seat:Sit
local RunService = game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local ACTS = {
	["PlatformStand on"] = function(Humanoid) Humanoid.PlatformStand = true end,
	["PlatformStand off"] = function(Humanoid) Humanoid.PlatformStand = false end,
	["Sit on"] = function(Humanoid) Humanoid.Sit = true end,
	["Sit off"] = function(Humanoid) Humanoid.Sit = false end,
	["Jump"] = function(Humanoid) Humanoid.Jump = true end,
	["Jump and PlatformStand on"] = function(Humanoid) Humanoid.Jump, Humanoid.PlatformStand = true, true end,
	["ChangeState Physics"] = function(Humanoid) Humanoid:ChangeState(Enum.HumanoidStateType.Physics) end,
	["ChangeState GettingUp"] = function(Humanoid) Humanoid:ChangeState(Enum.HumanoidStateType.GettingUp) end,
	["ChangeState Dead"] = function(Humanoid) Humanoid:ChangeState(Enum.HumanoidStateType.Dead) end,
	["Neck destroyed"] = function(Humanoid)
		for _, Joint in Humanoid.Parent.Head:GetJoints() do Joint:Destroy() end
	end,
	["Head destroyed"] = function(Humanoid) Humanoid.Parent.Head:Destroy() end,
	["Anchored"] = function(Humanoid) Humanoid.RootPart.Anchored = true end,
	["Jump, Anchored at Jumping"] = function(Humanoid)
		Humanoid.StateChanged:Connect(function(_, New) if New.Name == "Jumping" then Humanoid.RootPart.Anchored = true end end)
		Humanoid.Jump = true
	end,
	["PlatformStand on and Anchored for a frame"] = function(Humanoid)
		RunService.PreAnimation:Wait()
		Humanoid.RootPart.Anchored, Humanoid.PlatformStand = true, true
		RunService.PreAnimation:Wait()
		Humanoid.RootPart.Anchored = false
	end,
	["Seat:Sit"] = function(Humanoid) workspace.Chair:Sit(Humanoid) end,
	["let go"] = function(Humanoid) Humanoid.RootPart.Anchored = false end,
}
-- (from when this is called, the states a Humanoid goes to; the function it returns prints them and the one it is in, and Jump where that was set)
local function Listen(Humanoid, Title)
	local Names, Died = {}, 0
	local Death = Humanoid.Died:Connect(function() Died += 1 end)
	local Link = Humanoid.StateChanged:Connect(function(_, New) table.insert(Names, New.Name) end)
	return function()
		Link:Disconnect()
		Death:Disconnect()
		if string.find(Title, "^loose") then
			print(`{Title}: {Names[1] or "none"} first`)
			return
		end
		local States, Reads = if #Names > 0 then table.concat(Names, ", ") else "none", `reads {Humanoid:GetState().Name}`
		if string.find(Title, "client") and string.find(Title, "Sit") then
			print(`{Title}: {States}`)
			print(`{Title}: {Reads}`)
			return
		end
		local Jump = if string.find(Title, "Jump") then `, Jump {Humanoid.Jump}` else ""
		local Life = if string.find(Title, "destroyed") or string.find(Title, "Dead") then `, Health {Humanoid.Health}, Died {Died}` else ""
		print(`{Title}: {States}; {Reads}{Jump}{Life}`)
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local Ready = Instance.new("RemoteEvent")
Ready.Name, Ready.Parent = "Ready", game:GetService("ReplicatedStorage")
local Floor = Instance.new("Part")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(400, 1, 400), V(0, -0.5, 0), workspace
local Chair = Instance.new("Seat")
Chair.Name, Chair.Anchored, Chair.Position, Chair.Parent = "Chair", true, V(0, 0.5, 30), workspace
P.meet("ready")
local Said = false
Ready.OnServerEvent:Connect(function() Said = true end)
local function Fresh()
	Said = false
	Player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
	repeat Heartbeat:Wait() until Said
	Player.Character:PivotTo(CFrame.new(0, 3.2, 0))
	Hold(0.4)
	return Player.Character.Humanoid
end
local function Npc()
	Fresh()
	local Model = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	Model.Name = "Npc"
	Model:PivotTo(CFrame.new(6, 3.2, 0))
	Model.Parent = workspace
	Hold(2.5)
	return Model.Humanoid
end
local function Run(How, Side, Steps)
	local Humanoid = if How == "an NPC" then Npc() else Fresh()
	if Humanoid.RootPart:GetNetworkOwner() ~= Player then
		print(`{How}: it isn't the player's`)
	end
	if How == "falling" then
		Humanoid.Parent:PivotTo(CFrame.new(0, 90, 0))
	elseif How == "walking" then
		workspace:SetAttribute("Walk", true)
	else
		Humanoid.RootPart.Anchored = How ~= "loose" and How ~= "standing"
	end
	Hold(0.3)
	for Index, What in Steps do
		local Title = `{How}, {if What == "let go" then `let go after the {Side}'s {Steps[Index - 1]}` else `{What} by the {Side}`}`
		local Read = Listen(Humanoid, Title)
		workspace:SetAttribute("Title", Title)
		if Side == "server" or What == "let go" then
			ACTS[What](Humanoid)
		else
			workspace:SetAttribute("Do", What)
		end
		Hold(if How == "standing" and What == "let go" then 1.5 else 0.5)
		Read()
		workspace:SetAttribute("Do", nil)
		workspace:SetAttribute("Title", nil)
		Hold(0.1)
	end
	workspace:SetAttribute("Walk", nil)
	if How == "an NPC" then
		Humanoid.Parent:Destroy()
	end
end
for _, Side in { "server", "client" } do
	for _, Steps in { { "PlatformStand on", "PlatformStand off" }, { "Sit on", "Sit off" }, { "ChangeState Physics", "ChangeState GettingUp" } } do
		Run("loose", Side, Steps)
	end
	for _, Steps in { { "PlatformStand on", "PlatformStand off", "let go" }, { "Sit on", "Sit off", "let go" }, { "ChangeState Physics", "let go" }, { "ChangeState GettingUp" } } do
		Run("anchored", Side, Steps)
	end
end
Run("loose", "server", { "Jump" })
Run("anchored", "server", { "Jump", "let go" })
Run("anchored", "server", { "Jump and PlatformStand on", "let go" })
Run("loose", "server", { "Seat:Sit" })
Run("anchored", "server", { "Seat:Sit" })
for _, Steps in { { "PlatformStand on", "PlatformStand off", "let go" }, { "Sit on", "Sit off", "let go" }, { "ChangeState Physics" } } do
	Run("an NPC", "server", Steps)
end
for _, How in { "anchored", "an NPC" } do
	for _, What in { "Neck destroyed", "Head destroyed", "ChangeState Dead" } do
		Run(How, "server", { What, "let go" })
	end
end
for _, What in { "Neck destroyed", "ChangeState Dead" } do
	Run("anchored", "client", { What, "let go" })
end
Run("falling", "server", { "Anchored", "PlatformStand on", "PlatformStand off", "let go" })
Run("standing", "server", { "Jump, Anchored at Jumping", "let go" })
Run("anchored and seated", "server", { "Sit on", "Jump", "let go" })
Run("anchored on a Seat", "server", { "Seat:Sit", "Jump", "let go" })
Run("walking", "server", { "PlatformStand on and Anchored for a frame" })
workspace:SetAttribute("Title", "end")
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
local Ready = game:GetService("ReplicatedStorage"):WaitForChild("Ready")
local Humanoid, Read, Title
local function Take(Character)
	Humanoid = Character:WaitForChild("Humanoid")
	Character:WaitForChild("HumanoidRootPart")
	Hold(0.2)
	Ready:FireServer()
end
Player.CharacterAdded:Connect(Take)
if Player.Character then
	task.spawn(Take, Player.Character)
end
workspace:GetAttributeChangedSignal("Title"):Connect(function()
	if Read then
		Read()
		Read = nil
	end
	Title = workspace:GetAttribute("Title")
	if Title and Title ~= "end" then
		Read = Listen(if string.find(Title, "^an NPC") then workspace.Npc.Humanoid else Humanoid, Title)
	end
end)
workspace:GetAttributeChangedSignal("Do"):Connect(function()
	local What = workspace:GetAttribute("Do")
	if What then
		ACTS[What](Humanoid)
	end
end)
RunService.PreSimulation:Connect(function()
	if workspace:GetAttribute("Walk") then Player:Move(Vector3.xAxis) end
end)
while workspace:GetAttribute("Title") ~= "end" do
	task.wait(0.1)
end
P.meet("end")
